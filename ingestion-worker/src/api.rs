use crate::*;

/// Grace added to the sync window before health calls the data stale; matches the
/// dashboard's own freshness allowance.
pub(crate) const HEALTH_SYNC_GRACE_SECONDS: i64 = 90;

/// Health verdict (issue #87). Pure. A snapshot existing is not enough to be "ok":
/// the most recent cycle must have succeeded and the data must be inside the sync
/// window plus grace.
pub(crate) fn health_status(has_snapshot: bool, lag_seconds: i64, sync_window_seconds: i64, last_cycle_failed: bool) -> &'static str {
    if last_cycle_failed {
        "degraded"
    } else if !has_snapshot {
        "starting"
    } else if lag_seconds > sync_window_seconds + HEALTH_SYNC_GRACE_SECONDS {
        "degraded"
    } else {
        "ok"
    }
}

// ============================================================
// Handlers
// ============================================================

pub(crate) async fn health_handler(Extension(state): Extension<Arc<AppState>>) -> impl IntoResponse {
    let latest = state.latest_snapshot.lock().await;
    let latest = &*latest;
    let last_error: Option<(DateTime<Utc>, String)> =
        state.last_ingest_error.lock().ok().and_then(|slot| slot.clone());
    let last_sync: Option<DateTime<Utc>> = latest.as_ref().map(|s| s.meta.generated_at);
    let ingestion_lag_seconds: i64 = last_sync
        .map(|ts| {
            Utc::now().signed_duration_since(ts).num_seconds().max(0)
        })
        .unwrap_or(0);

    let sync_duration_ms = state.last_sync_duration_ms.load(std::sync::atomic::Ordering::Relaxed);

    // The age the snapshot is judged against: how old it may get while the cheap
    // evidence says nothing moved (quiet.rs), shorter while a viewer is present.
    let now = std::time::Instant::now();
    let window_seconds = state.health_window_seconds(now);
    let status = health_status(
        latest.is_some(),
        ingestion_lag_seconds,
        window_seconds as i64,
        last_error.is_some(),
    );
    Json(json!({
        "status": status,
        "last_error": last_error.as_ref().map(|(_, e)| e.clone()),
        "last_error_at": last_error.as_ref().map(|(t, _)| t.to_rfc3339()),
        "last_sync": last_sync.map(|dt| dt.to_rfc3339()),
        "ingestion_lag_seconds": ingestion_lag_seconds,
        "sync_duration_ms": sync_duration_ms,
        "sync_window_seconds": window_seconds,
        "active_sync_window_seconds": state.config.sync_window_seconds,
        "idle_sync_window_seconds": state.idle_window_seconds(),
        "viewer_present": state.presence.viewer_present(now),
        // When the cheap evidence last showed nothing had moved since `last_sync`.
        "last_quiet_check_at": state.presence.last_quiet_check().map(|dt| dt.to_rfc3339()),
        "quiet_full_read_seconds": state.config.quiet_full_read_seconds,
    }))
}

pub(crate) async fn get_latest_snapshot_handler(
    Extension(state): Extension<Arc<AppState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut latest = state.latest_snapshot.lock().await;
    load_latest_snapshot_if_empty(&mut latest, &state.db).await;

    if let Some(envelope) = &*latest {
        // Check If-None-Match for 304
        if let Some(if_none_match) = headers.get("if-none-match") {
            if if_none_match == envelope.meta.state_hash.as_str() {
                return (StatusCode::NOT_MODIFIED, HeaderMap::new(), Json(serde_json::Value::Null));
            }
        }

        let mut headers = HeaderMap::new();
        if let Ok(value) = envelope.meta.state_hash.parse() {
            headers.insert("etag", value);
        }
        if let Ok(value) = envelope.meta.generated_at.to_rfc3339().parse() {
            headers.insert("last-modified", value);
        }
        let cache_control = "no-cache, must-revalidate";
        if let Ok(value) = cache_control.parse() {
            headers.insert("cache-control", value);
        }

        let mut body = serde_json::to_value(envelope).unwrap_or_else(|_| json!({}));
        body["data_provenance"] = data_provenance(&state.db).await;
        (StatusCode::OK, headers, Json(body))
    } else {
        let last_error = state.last_ingest_error.lock().ok().and_then(|slot| slot.clone());
        (
            StatusCode::SERVICE_UNAVAILABLE,
            HeaderMap::new(),
            Json(no_snapshot_body(last_error.as_ref().map(|(_, e)| e.as_str()))),
        )
    }
}

/// Fill the in-memory latest snapshot from the database when it is empty (a worker that
/// restarted and has not finished a cycle). The one load /v1/snapshot/latest and
/// /v1/simulate/ladder (#166) share; the MCP tools read memory only, as before.
pub(crate) async fn load_latest_snapshot_if_empty(latest: &mut Option<SnapshotEnvelope>, db: &PgPool) {
    if latest.is_none() {
        use sqlx::Row;
        if let Ok(Some(r)) = sqlx::query(
            "SELECT snapshot_id, generated_at, state_hash, version, data FROM snapshots ORDER BY generated_at DESC LIMIT 1"
        ).fetch_optional(db).await {
            if let (Ok(sid), Ok(gen), Ok(sh), Ok(ver), Ok(dv)) = (
                r.try_get::<uuid::Uuid, _>("snapshot_id"),
                r.try_get::<DateTime<Utc>, _>("generated_at"),
                r.try_get::<String, _>("state_hash"),
                r.try_get::<String, _>("version"),
                r.try_get::<serde_json::Value, _>("data"),
            ) {
                if let Ok(mut data) = serde_json::from_value::<SnapshotData>(dv) {
                    // Stored quotes are not current ones (issue #115).
                    forget_stored_route_quotes(&mut data);
                    *latest = Some(SnapshotEnvelope {
                        meta: SnapshotMeta {
                            generated_at: gen,
                            state_hash: sh,
                            version: ver,
                            snapshot_id: sid,
                        },
                        data,
                    });
                }
            }
        }
    }
}

/// 503 NO_SNAPSHOT body. Pure. On a first run the real cause (a placeholder key, a
/// missing price source, an NFT the wallet does not own) is only in the last ingestion
/// error, so it travels as `detail`; the dashboard and MCP show it instead of a bare
/// "No snapshot available yet".
pub(crate) fn no_snapshot_body(last_error: Option<&str>) -> serde_json::Value {
    let mut body = json!({
        "error": "NO_SNAPSHOT",
        "message": "No snapshot available yet"
    });
    if let Some(e) = last_error.filter(|e| !e.trim().is_empty()) {
        body["detail"] = json!(e);
    }
    body
}

pub(crate) async fn trigger_ingest_handler(
    Extension(state): Extension<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    // A cycle costs RPC compute units: only a signed-in viewer may ask for one.
    if !request_has_session(&state, &headers) {
        return sign_in_required();
    }
    // The cycle runs in its own task (issue #134): a client that disconnects, or nginx
    // giving up after 60 seconds, drops this handler but never a cycle half-way
    // between storing the snapshot and sending its notification.
    let cycle = tokio::spawn(async move { run_requested_cycle(&state).await });
    let outcome = match cycle.await {
        Ok(r) => r,
        Err(e) => Err(anyhow::anyhow!("the ingestion task stopped: {e}")),
    };
    match outcome {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({
                "status": "triggered",
                "message": "Ingestion cycle completed successfully"
            })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "status": "error",
                "message": format!("Ingestion failed: {}", e)
            })),
        )
            .into_response(),
    }
}

pub(crate) async fn get_historical_snapshots_handler(
    Extension(state): Extension<Arc<AppState>>,
    axum::extract::Query(params): axum::extract::Query<HashMap<String, String>>,
) -> Response {
    // `interval` was declared in api.yaml but never implemented (now removed from the
    // spec); reject it explicitly instead of silently ignoring declared parameters.
    if params.contains_key("interval") {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "INVALID_PARAMETER",
                "message": "interval is not supported; use before/after RFC3339 cursors with limit"
            })),
        )
            .into_response();
    }

    let limit = params
        .get("limit")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(100)
        .clamp(1, 1000);

    let parse_cursor = |key: &str| -> Option<DateTime<Utc>> {
        params
            .get(key)
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc))
    };
    let before = parse_cursor("before");
    let after = parse_cursor("after");

    let base =
        "SELECT snapshot_id, generated_at, state_hash, version, data FROM snapshots".to_string();
    let rows = if let Some(before) = before {
        sqlx::query(&format!(
            "{base} WHERE generated_at < $1 ORDER BY generated_at DESC LIMIT $2"
        ))
        .bind(before)
        .bind(limit)
        .fetch_all(&state.db)
        .await
        .unwrap_or_default()
    } else if let Some(after) = after {
        sqlx::query(&format!(
            "{base} WHERE generated_at > $1 ORDER BY generated_at DESC LIMIT $2"
        ))
        .bind(after)
        .bind(limit)
        .fetch_all(&state.db)
        .await
        .unwrap_or_default()
    } else {
        sqlx::query(&format!("{base} ORDER BY generated_at DESC LIMIT $1"))
            .bind(limit)
            .fetch_all(&state.db)
            .await
            .unwrap_or_default()
    };

    let snapshots: Vec<SnapshotEnvelope> = rows
        .into_iter()
        .filter_map(|r| {
            let data: SnapshotData = serde_json::from_value(r.try_get("data").ok()?).ok()?;
            let envelope = SnapshotEnvelope {
                meta: SnapshotMeta {
                    generated_at: r.try_get("generated_at").ok()?,
                    state_hash: r.try_get("state_hash").ok()?,
                    version: r.try_get("version").ok()?,
                    snapshot_id: r.try_get("snapshot_id").ok()?,
                },
                data,
            };
            Some(envelope)
        })
        .map(|mut envelope| {
            slim_historical_payload(&mut envelope.data);
            envelope
        })
        .collect();

    let returned = snapshots.len();
    Json(json!({
        "snapshots": snapshots,
        "pagination": {
            "limit": limit,
            "returned": returned,
            "has_more": returned == limit as usize,
        }
    }))
    .into_response()
}

/// Bound the historical response payload: charts only read each stored snapshot's
/// scalar / current-point values (the `[0]` element of embedded series), never its
/// multi-point series. Truncating the embedded counterfactual to its current point and
/// dropping the structural channels' lines and closes keeps a 288-row response ~1 MB instead of
/// ~5 MB. `/snapshot/latest` still serves the full embedded series (MCP consumers and
/// the cold-start chart fallback rely on it; snapshot.yaml declares these fields).
pub(crate) fn slim_historical_payload(data: &mut SnapshotData) {
    let dm = &mut data.derived_metrics;
    dm.strategy_counterfactual.time_points.truncate(1);
    dm.strategy_counterfactual.active_portfolio_series.truncate(1);
    dm.strategy_counterfactual.passive_baseline_series.truncate(1);
    // Channels are measured again by the worker each cycle from the stored prices;
    // historical rows never need to carry them. The row keeps the block's status, rule
    // and window (and `window.closes_published`, the count the cycle measured).
    dm.structural_channels.channels.clear();
    dm.structural_channels.closes.clear();
    // The cost-basis statements (#98) are fixed prose repeated in every row; history
    // keeps the figures and drops the prose. `/snapshot/latest` still carries it.
    if let Some(cb) = dm.cost_basis.as_mut() {
        cb.plan_buys.includes.clear();
        cb.plan_buys.excludes.clear();
        cb.whole_stack.includes.clear();
        cb.whole_stack.excludes.clear();
    }
    // A stale copy of every venue, hop and tried route, and the offer lists, in every
    // row a due tranche stores (issue #136). Nothing reads them from history; the
    // latest snapshot carries them. Detection's status and check times stay.
    if let Some(plan) = dm.accumulation_plan.as_mut() {
        plan.route_quotes = None;
        if let Some(fd) = plan.fill_detection.as_mut() {
            fd.offers.clear();
            fd.dismissed.clear();
        }
    }
}

pub(crate) async fn get_snapshot_metadata_handler(
    Extension(state): Extension<Arc<AppState>>,
) -> impl IntoResponse {
    let rows = sqlx::query!(
        r#"
        SELECT snapshot_id, generated_at, state_hash
        FROM snapshots
        ORDER BY generated_at DESC
        LIMIT 20
        "#
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let snapshots: Vec<_> = rows
        .into_iter()
        .map(|r| {
            let generated_at = r.generated_at;
            let age_seconds = Utc::now().signed_duration_since(generated_at).num_seconds().max(0)
                as u64;

            json!({
                "snapshot_id": r.snapshot_id,
                "generated_at": r.generated_at.to_rfc3339(),
                "state_hash": r.state_hash,
                "age_seconds": age_seconds
            })
        })
        .collect();

    Json(json!({ "snapshots": snapshots }))
}

/// Rebuild an envelope from a stored `snapshots` row. Pure. The `data` column holds
/// only the `SnapshotData` payload (see `store_snapshot`); meta comes from the row.
pub(crate) fn envelope_from_stored(
    snapshot_id: Uuid,
    generated_at: DateTime<Utc>,
    state_hash: String,
    version: String,
    data: serde_json::Value,
) -> Result<SnapshotEnvelope, serde_json::Error> {
    Ok(SnapshotEnvelope {
        meta: SnapshotMeta { generated_at, state_hash, version, snapshot_id },
        data: serde_json::from_value::<SnapshotData>(data)?,
    })
}

pub(crate) async fn get_snapshot_by_id_handler(
    Extension(state): Extension<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> impl IntoResponse {
    let snapshot_id = match Uuid::parse_str(&id) {
        Ok(u) => u,
        Err(_) => return (StatusCode::BAD_REQUEST, HeaderMap::new(), Json(json!({"error": "INVALID_UUID"}))),
    };
    let row = sqlx::query!(
        r#"
        SELECT snapshot_id, generated_at, state_hash, version, data
        FROM snapshots
        WHERE snapshot_id = $1
        "#,
        snapshot_id
    )
    .fetch_optional(&state.db)
    .await
    .unwrap_or_else(|_| None);

    if let Some(row) = row {
        // store_snapshot writes only the SnapshotData payload into `data`; the envelope
        // meta lives in the row's own columns.
        if let Ok(envelope) =
            envelope_from_stored(row.snapshot_id, row.generated_at, row.state_hash, row.version, row.data)
        {
            (
                StatusCode::OK,
                HeaderMap::new(),
                Json(json!(envelope))
            )
        } else {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                HeaderMap::new(),
                Json(json!({
                    "error": "CORRUPTED_DATA",
                    "message": "Failed to parse snapshot data"
                })),
            )
        }
    } else {
        (
            StatusCode::NOT_FOUND,
            HeaderMap::new(),
            Json(json!({
                "error": "NOT_FOUND",
                "message": "Snapshot not found"
            })),
        )
    }
}

/// The worker's HTTP API: every route, the cross-site guard and the state (issue #133).
pub(crate) fn api_router(state: Arc<AppState>) -> axum::Router {
    axum::Router::new()
        .route("/health", axum::routing::get(health_handler))
        .route("/v1/health", axum::routing::get(health_handler))
        .route(
            "/v1/snapshot/latest",
            axum::routing::get(get_latest_snapshot_handler),
        )
        .route(
            "/v1/snapshot",
            axum::routing::get(get_latest_snapshot_handler),
        )
        .route(
            "/snapshot",
            axum::routing::get(get_latest_snapshot_handler),
        )
        .route(
            "/v1/snapshot/historical",
            axum::routing::get(get_historical_snapshots_handler),
        )
        .route(
            "/v1/snapshot/metadata",
            axum::routing::get(get_snapshot_metadata_handler),
        )
        .route(
            "/v1/snapshot/:id",
            axum::routing::get(get_snapshot_by_id_handler),
        )
        .route(
            "/v1/ingest",
            axum::routing::post(trigger_ingest_handler),
        )
        // Wallet sign-in and the viewer's heartbeat (presence.rs).
        .route("/v1/session/challenge", axum::routing::post(session_challenge_handler))
        .route("/v1/session/verify", axum::routing::post(session_verify_handler))
        .route("/v1/session/end", axum::routing::post(session_end_handler))
        .route("/v1/presence", axum::routing::post(presence_handler))
        .route(
            "/v1/mcp",
            axum::routing::post(mcp_http_handler),
        )
        .route(
            "/mcp",
            axum::routing::post(mcp_http_handler),
        )
        .route(
            "/v1/execute/claim-fees/payload",
            axum::routing::get(get_claim_fees_payload_handler),
        )
        .route(
            "/v1/execute/record-harvest",
            axum::routing::post(record_harvest_handler),
        )
        .route(
            "/v1/execute/record-accumulation",
            axum::routing::post(record_accumulation_handler),
        )
        .route(
            "/v1/accumulation/events",
            axum::routing::get(accumulation_events_handler),
        )
        .route(
            "/v1/accumulation/candidates",
            axum::routing::get(accumulation_candidates_handler),
        )
        .route(
            "/v1/accumulation/candidates/dismiss",
            axum::routing::post(dismiss_candidate_handler),
        )
        .route(
            "/v1/accumulation/candidates/restore",
            axum::routing::post(restore_candidate_handler),
        )
        // The exit preview's quotes (exit_quotes.rs): held in memory, read only when a
        // signed-in viewer asks, never by a cycle. Neither path is an operator write.
        .route(
            "/v1/exit/quotes/latest",
            axum::routing::get(latest_exit_quotes_handler),
        )
        .route(
            "/v1/exit/quotes/refresh",
            axum::routing::post(refresh_exit_quotes_handler),
        )
        // The transaction inventory (history_read.rs): the POST reads the chain for a
        // signed-in viewer; the GETs read the database only.
        .route("/v1/history/backfill", axum::routing::post(history_backfill_handler))
        .route("/v1/history/status", axum::routing::get(history_status_handler))
        .route("/v1/history/transactions", axum::routing::get(history_transactions_handler))
        .route(
            "/v1/accumulation/quotes/latest",
            axum::routing::get(latest_route_quotes_handler),
        )
        .route(
            "/v1/accumulation/quotes/refresh",
            axum::routing::post(refresh_route_quotes_handler),
        )
        .route(
            "/v1/tax/export",
            axum::routing::get(tax_export_handler),
        )
        .route(
            "/v1/notifications/status",
            axum::routing::get(notification_status_handler),
        )
        .route(
            "/v1/notifications/test",
            axum::routing::post(notification_test_handler),
        )
        .route(
            "/v1/cost-basis/series",
            axum::routing::get(cost_basis_series_handler),
        )
        // Read-only what-if over the stored snapshot (#166): a GET, so the cross-site
        // guard lets it through, and the route has no write method to refuse.
        .route(
            "/v1/simulate/ladder",
            axum::routing::get(simulate_ladder_handler),
        )
        // Positions found on-chain (v0.9.0, #145). The four writes take a JSON body and
        // sit behind the cross-site guard below like every other write.
        .route(
            "/v1/positions/found",
            axum::routing::get(found_positions_handler),
        )
        .route(
            "/v1/positions/track",
            axum::routing::post(track_position_handler),
        )
        .route(
            "/v1/positions/untrack",
            axum::routing::post(untrack_position_handler),
        )
        .route(
            "/v1/positions/untrack-many",
            axum::routing::post(untrack_many_handler),
        )
        .route(
            "/v1/positions/dismiss",
            axum::routing::post(dismiss_position_handler),
        )
        .route(
            "/v1/positions/restore",
            axum::routing::post(restore_position_handler),
        )
        .layer(axum::middleware::from_fn(operator_writes_end_the_quiet))
        .layer(axum::middleware::from_fn(refuse_cross_site_writes))
        .layer(Extension(state))
}

/// True for a write that changes what the next snapshot must say without changing the
/// chain: a position tracked or dismissed, a buy or a harvest recorded. Pure.
pub(crate) fn is_operator_write(method: &axum::http::Method, path: &str) -> bool {
    *method == axum::http::Method::POST
        && ["/v1/execute/", "/v1/accumulation/candidates/", "/v1/positions/"].iter().any(|prefix| path.starts_with(prefix))
}

/// After an operator's write succeeds, the cheap evidence (quiet.rs) no longer speaks for
/// the snapshot: the chain did not move, but what the snapshot must say did. The
/// baseline is dropped, so the next scheduled tick runs a full cycle.
pub(crate) async fn operator_writes_end_the_quiet(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let watched = is_operator_write(req.method(), req.uri().path());
    let state = req.extensions().get::<Arc<AppState>>().cloned();
    let response = next.run(req).await;
    if watched && response.status().is_success() {
        if let Some(state) = state {
            state.presence.set_baseline(None);
        }
    }
    response
}

/// Why a state-changing request is refused as cross-site, or None to let it through
/// (issue #133). Pure.
///
/// A web page on any origin can send a body-less POST (a form, or `fetch` with
/// `mode: 'no-cors'`) to this LAN API without a preflight. Browsers mark such a request:
/// `Sec-Fetch-Site: cross-site`, and an `Origin` naming the page. So a POST, PUT, PATCH
/// or DELETE is refused when `Sec-Fetch-Site` is `cross-site`, or when `Origin` is
/// present and its host is not the host the request was sent to (`Host`).
///
/// Hosts are compared without the port, because the dashboard's own requests reach the
/// worker through proxies that do not keep it: nginx on :3000 forwards `Host: $host`
/// (the name without the port) while the page's Origin is `http://chudmax:3000`, or
/// `https://chudmax:3443` behind the TLS proxy. A page on another port of the same host
/// is the operator's own host and passes. Requests without `Origin` and without
/// `Sec-Fetch-Site` (curl, scripts, MCP clients) pass: they are not a browser acting for
/// some page. GET and HEAD are never refused; nothing they do changes state.
///
/// Not covered: DNS rebinding (the browser then sends the rebound name as Host as well,
/// so Origin and Host agree) and a page served on another port of the same host. Closing
/// those needs a Host allow-list, which is not part of this guard.
pub(crate) fn cross_site_refusal(
    method: &axum::http::Method,
    sec_fetch_site: Option<&str>,
    origin: Option<&str>,
    host: Option<&str>,
) -> Option<String> {
    use axum::http::Method;
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return None;
    }
    if sec_fetch_site.map(|s| s.trim().eq_ignore_ascii_case("cross-site")).unwrap_or(false) {
        return Some("a cross-site request may not change anything here (Sec-Fetch-Site: cross-site)".to_string());
    }
    let Some(origin) = origin.map(str::trim) else {
        return None;
    };
    let origin_host = origin
        .split_once("://")
        .map(|(_, rest)| rest.split('/').next().unwrap_or(""))
        .map(host_without_port);
    let request_host = host.map(host_without_port);
    match (origin_host, request_host) {
        (Some(o), Some(h)) if !o.is_empty() && o.eq_ignore_ascii_case(&h) => None,
        _ => Some(format!("a request from {origin} may not change anything on this host")),
    }
}

/// "chudmax:3000" -> "chudmax", "[::1]:8081" -> "[::1]". Pure.
fn host_without_port(authority: &str) -> String {
    let a = authority.trim().rsplit('@').next().unwrap_or("");
    if a.starts_with('[') {
        return a.split(']').next().map(|h| format!("{h}]")).unwrap_or_default();
    }
    a.split(':').next().unwrap_or("").to_string()
}

/// The middleware for `cross_site_refusal`: 403 CROSS_SITE_REFUSED before the handler
/// runs.
pub(crate) async fn refuse_cross_site_writes(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let refusal = {
        let header = |name: &str| req.headers().get(name).and_then(|v| v.to_str().ok());
        cross_site_refusal(req.method(), header("sec-fetch-site"), header("origin"), header("host"))
    };
    if let Some(detail) = refusal {
        return (StatusCode::FORBIDDEN, Json(json!({ "error": "CROSS_SITE_REFUSED", "detail": detail }))).into_response();
    }
    next.run(req).await
}
