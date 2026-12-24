use crate::*;

/// The high-water mark's date (issue #94, N2): the time of the earliest stored row at the
/// peak, unless the current total sets a new mark, in which case it is now. `prev` is
/// the peak row (value, generated_at) or None on an empty table. Pure.
pub(crate) fn resolve_high_water_mark_date(prev: Option<(f64, DateTime<Utc>)>, current_total_usd: f64, now: &str) -> String {
    match prev {
        Some((v, at)) if v >= current_total_usd => at.to_rfc3339(),
        _ => now.to_string(),
    }
}

/// One ingestion cycle at a time (issue #134). The scheduled loop and POST /v1/ingest
/// both run cycles; a cycle reads the plan, then makes network calls (fill detection,
/// route quotes, cost basis) before it reads the previous directive and stores. Two
/// interleaved cycles could push a stale directive or announce a transition twice, so
/// the whole cycle runs under one lock.
///
/// `run` waits for the cycle in flight and then runs its own. `run_or_join` serves a
/// request: it needs a cycle that started after the request arrived (it must see what
/// the request just recorded), so it waits for the cycle in flight and then either
/// reuses the result of a cycle that another waiter started meanwhile, or runs one.
/// However many requests pile up behind one cycle, at most one more cycle runs for them.
/// What a request joined to a cycle that never returned (it panicked) is told.
pub(crate) const CYCLE_DID_NOT_FINISH: &str = "the ingestion cycle did not finish";

#[derive(Default)]
pub(crate) struct CycleGate {
    /// Cycles started, counted while the lock is held.
    started: std::sync::atomic::AtomicU64,
    /// The last cycle's outcome, as text for an error. Held for the whole cycle.
    last: Mutex<Option<std::result::Result<(), String>>>,
}

impl CycleGate {
    /// Run `cycle` once no other cycle is running.
    pub(crate) async fn run<F, Fut>(&self, cycle: F) -> Result<()>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        let mut last = self.last.lock().await;
        self.started.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        // Until this cycle returns, its outcome is that it did not finish: a cycle that
        // panics leaves this, never the previous cycle's outcome, for a waiting request.
        *last = Some(Err(CYCLE_DID_NOT_FINISH.to_string()));
        let result = cycle().await;
        *last = Some(result.as_ref().map(|_| ()).map_err(|e| e.to_string()));
        result
    }

    /// Like `run`, but a cycle that started after this call (while it waited) answers
    /// for it instead of a new one.
    pub(crate) async fn run_or_join<F, Fut>(&self, cycle: F) -> Result<()>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        let seen = self.started.load(std::sync::atomic::Ordering::SeqCst);
        let mut last = self.last.lock().await;
        // Every cycle counted after `seen` was started after this call and has finished
        // (the lock is held): its reads are at least as new as this request.
        if self.started.load(std::sync::atomic::Ordering::SeqCst) > seen {
            if let Some(outcome) = last.clone() {
                return outcome.map_err(|e| anyhow::anyhow!(e));
            }
        }
        self.started.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        // Until this cycle returns, its outcome is that it did not finish: a cycle that
        // panics leaves this, never the previous cycle's outcome, for a waiting request.
        *last = Some(Err(CYCLE_DID_NOT_FINISH.to_string()));
        let result = cycle().await;
        *last = Some(result.as_ref().map(|_| ()).map_err(|e| e.to_string()));
        result
    }
}

/// Run one ingestion cycle and remember whether it failed, for /health. Serialised by
/// the state's `CycleGate`: it waits for a cycle in flight (issue #134).
pub(crate) async fn run_cycle_tracked(state: &Arc<AppState>) -> Result<()> {
    state.cycle_gate.run(|| run_cycle_recorded(state)).await
}

/// The cycle a POST /v1/ingest asks for: a cycle that started after the request,
/// shared with every other request that waited for the same one (issue #134).
pub(crate) async fn run_requested_cycle(state: &Arc<AppState>) -> Result<()> {
    state.cycle_gate.run_or_join(|| run_cycle_recorded(state)).await
}

async fn run_cycle_recorded(state: &Arc<AppState>) -> Result<()> {
    // The schedule counts from here, so a requested cycle postpones the next scheduled one.
    state.presence.note_cycle_started(std::time::Instant::now());
    // What later quiet checks compare the chain against (quiet.rs): read before the
    // cycle's own reads, kept only if the cycle succeeds.
    let baseline = baseline_for_cycle(state).await;
    let result = run_ingestion_cycle(state).await;
    state.presence.set_baseline(if result.is_ok() { baseline } else { None });
    if let Ok(mut slot) = state.last_ingest_error.lock() {
        *slot = result.as_ref().err().map(|e| (Utc::now(), e.to_string()));
    }
    result
}

// ============================================================
// Ingestion Logic
// ============================================================

pub(crate) async fn run_ingestion_cycle(state: &Arc<AppState>) -> Result<()> {
    let start_time = std::time::Instant::now();
    let now = Utc::now().to_rfc3339();
    tracing::info!("Starting ingestion cycle at {now}");

    // Heal price-history gaps first (fail-open) so the daily RSI below sees
    // backfilled candles for any period the worker was offline.
    ensure_price_history(state).await;

    // Positions found on-chain (v0.9.0, #145): looked for before the position reads, so a
    // deposit that landed before this cycle is counted in it. It never fails the cycle;
    // when it cannot check, the snapshot says why and how far it had read.
    let detection = detect_positions_for_cycle(state).await;
    // WETH/NOCK bets (#181): the bet pool and the wallet's stakes in its gauge, read before
    // the position reads so a bet deposited before this cycle is counted in it. Never fails
    // the cycle; it does nothing while operator_profile.nock_bets is not set.
    let bet_detection = detect_bets_for_cycle(state).await;

    // Fetch raw data from Alchemy (parallelized on-chain calls)
    let raw_data = fetch_raw_data(state).await?;
    // What detection found, valued at this cycle's prices, with what became of each
    // database row in this cycle's reads.
    let position_detection = position_detection_block(&detection, &raw_data);
    // What each database-tracked ladder stands for after this cycle's reads (its mint's
    // liquidity, the most it was read holding), so a rung withdrawn, burned or sent away
    // later keeps standing for it. Never fails the cycle.
    record_tracked_liquidity(&PositionStore::of(state), state.config.tracked_wallets.first().map(String::as_str), &raw_data).await;

    // Persistent high-water mark: the peak stored total and the earliest row that reached
    // it (issue #94, N2). An empty table (a fresh start) has no mark yet. A database error
    // fails the cycle: it must never silently reset the mark to the current value.
    let hwm_row = sqlx::query(
        r#"SELECT generated_at, (data->'derived_metrics'->'global_status'->>'total_portfolio_usd')::float8 AS v
           FROM snapshots
           WHERE (data->'derived_metrics'->'global_status'->>'total_portfolio_usd') IS NOT NULL
           ORDER BY v DESC, generated_at ASC
           LIMIT 1"#,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| anyhow::anyhow!("High-water mark query failed: {e}"))?;
    let prev_peak: Option<(f64, DateTime<Utc>)> = match hwm_row {
        None => None,
        Some(r) => Some((
            r.try_get::<f64, _>("v").map_err(|e| anyhow::anyhow!("High-water mark value unreadable: {e}"))?,
            r.try_get::<DateTime<Utc>, _>("generated_at")
                .map_err(|e| anyhow::anyhow!("High-water mark date unreadable: {e}"))?,
        )),
    };
    let prev_hwm: f64 = prev_peak.map(|(v, _)| v).unwrap_or(0.0);

    // The stored price history, read at most once per UTC hour and carried forward: one
    // bounded query serves the structural channels (#200) and the below-bottom signals
    // (#198). It never fails the cycle; a reader says when it could not be read.
    let profile = state.config.profile();
    let price_history = price_history_for_cycle(&state.db, Utc::now(), price_history_hours(&profile)).await;
    // The structural channels on NOCK's hourly closes (#200), with the operator's break
    // rule when both its settings are set. Left out of the state hash; a measurement that
    // changes no directive, event or push.
    let structural_channels = channels_for_cycle(price_history.as_ref(), &profile);

    // Sovereign ledger aggregate: receipt-verified harvests feed the virtual 60/40 sub-ledger
    let ledger_agg = match sqlx::query(
        "SELECT COALESCE(SUM(usd_value::numeric)::float8, 0) AS total_usd, \
                COUNT(DISTINCT tx_hash) AS harvests, \
                MAX(recorded_at) AS last_at, \
                COUNT(*) FILTER (WHERE usd_value IS NULL) AS unpriced \
         FROM harvest_events",
    )
    .fetch_one(&state.db)
    .await
    {
        Ok(r) => LedgerAggregate {
            total_usd: r.try_get::<f64, _>("total_usd").unwrap_or(0.0),
            harvest_count: r.try_get::<i64, _>("harvests").unwrap_or(0),
            last_at: r.try_get::<Option<DateTime<Utc>>, _>("last_at").ok().flatten(),
            unpriced_count: r.try_get::<i64, _>("unpriced").unwrap_or(0),
        },
        Err(e) => {
            tracing::warn!("Harvest ledger aggregate query failed: {e}");
            LedgerAggregate::default()
        }
    };

    // Fetch counterfactual historical data: the MOST RECENT 100 snapshots, collected as
    // paired (timestamp, portfolio, native) tuples so the two series stay index-aligned,
    // oldest first, carrying real snapshot timestamps (no fabricated spacing).
    let counterfactual_rows = sqlx::query(
        r#"
        SELECT generated_at,
               (data->'derived_metrics'->'global_status'->>'total_portfolio_usd')::float8 as portfolio_usd,
               (data->'derived_metrics'->'global_status'->>'total_native_usd')::float8 as native_usd
        FROM (
            SELECT generated_at, data FROM snapshots ORDER BY generated_at DESC LIMIT 100
        ) recent
        ORDER BY generated_at ASC
        "#
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let mut counterfactual_history: Vec<(DateTime<Utc>, f64, f64)> = Vec::new();
    for row in counterfactual_rows {
        if let (Ok(ts), Ok(Some(p)), Ok(Some(n))) = (
            row.try_get::<DateTime<Utc>, _>("generated_at"),
            row.try_get::<Option<f64>, _>("portfolio_usd"),
            row.try_get::<Option<f64>, _>("native_usd"),
        ) {
            counterfactual_history.push((ts, p, n));
        }
    }

    // Compute derived metrics
    // Market regime — two RSI(14) series per industry convention (the period is
    // 14 bars of the underlying timeframe, not 14 days):
    //   • Micro: RSI(14) over the 5-minute snapshot series (short-term momentum pulse).
    //   • Macro: daily RSI(14) over one close per UTC day spanning the multi-day
    //     lookback, backfilled from third-party OHLCV where snapshots are missing.
    //     The Overextension Cooldown keys on the daily series so a 4-hour bounce
    //     cannot fake a multi-day top (issue #29).
    // Historical micro closes: the NOCK spot stored in each past snapshot
    // (total_value_vs_baseline.token_price_series[0] — every row since v0.1.0 carries
    // it, so the series stays continuous across the v2.0.0 pool-shape change).
    let regime_rows = sqlx::query(
        r#"SELECT (data->'derived_metrics'->'total_value_vs_baseline'->'token_price_series'->>0)::float8 AS spot
           FROM snapshots ORDER BY generated_at DESC LIMIT 50"#,
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();
    let mut micro_closes: Vec<f64> = regime_rows
        .iter()
        .rev()
        .filter_map(|r| {
            let spot: f64 = r.try_get("spot").ok()?;
            if spot > 0.0 { Some(spot) } else { None }
        })
        .collect();
    // Live NOCK/USD spot: computed upstream from the price-source position pool.
    let live_spot = raw_data.spot_price_nock_usd;
    if live_spot > 0.0 {
        micro_closes.push(live_spot);
        // Contemporaneous price record: the RPC-observed spot is stored before any
        // snapshot dedup so the daily series always includes the freshest close.
        if let Err(e) =
            insert_price_point(&state.db, Utc::now(), live_spot, PRICE_SOURCE_RPC, false).await
        {
            tracing::warn!("Contemporaneous price insert failed (non-fatal): {e}");
        }
    }
    let rsi_5m = compute_rsi_series(&micro_closes, RSI_PERIOD)
        .iter()
        .rev()
        .find_map(|x| *x);

    // Macro (daily) series: one close per UTC day from market_price_history —
    // daily candle closes where backfilled, else the day's last spot.
    let macro_points: Vec<(DateTime<Utc>, Option<f64>, f64)> = sqlx::query(
        "SELECT timestamp, close_usd, price_usd FROM market_price_history \
         WHERE timestamp >= NOW() - make_interval(days => $1) ORDER BY timestamp ASC",
    )
    .bind(state.config.market_data.daily_lookback as i32)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default()
    .iter()
    .filter_map(|r| {
        let ts: DateTime<Utc> = r.try_get("timestamp").ok()?;
        let close_usd: Option<f64> = r.try_get("close_usd").ok()?;
        let price_usd: f64 = r.try_get("price_usd").ok()?;
        Some((ts, close_usd, price_usd))
    })
    .collect();
    let mut macro_closes = daily_closes_from_points(&macro_points);
    if live_spot > 0.0 {
        macro_closes.push(live_spot); // the live spot closes today's partial day
    }
    let rsi_1d = compute_rsi_series(&macro_closes, RSI_PERIOD)
        .iter()
        .rev()
        .find_map(|x| *x);
    let regime = MarketRegime {
        rsi_5m,
        rsi_1d,
        overextended: rsi_1d.map_or(false, |r| r >= RSI_OVERBOUGHT),
    };

    let plan_ctx = load_plan_context(state).await;
    // Fill detection (issue #118): look for plan buys on-chain and offer them. It never
    // fails the cycle; when it cannot run, the plan status says so.
    let fill_detection = detect_fills(state, &plan_ctx).await;
    let mut derived_metrics = compute_derived_metrics_with_fills(&raw_data, prev_hwm, &profile, structural_channels,
        &counterfactual_history, &ledger_agg, &regime, &plan_ctx, fill_detection.as_ref());
    derived_metrics.position_detection = Some(position_detection);
    {
        let gs = &mut derived_metrics.global_status;
        let current_total: f64 = gs.total_portfolio_usd.parse().unwrap_or(f64::INFINITY);
        gs.high_water_mark_date = resolve_high_water_mark_date(prev_peak, current_total, &gs.high_water_mark_date);
    }
    // Route quotes (issue #115): only when the plan's own status says a tranche is due,
    // and only for that tranche's amount. Read-only quoter calls; they never fail the
    // cycle, and a venue that cannot be quoted says why.
    if let Some(ps) = derived_metrics.accumulation_plan.as_mut() {
        ps.route_quotes = quote_due_tranche(state, ps, Some(raw_data.spot_price_nock_usd)).await;
        let gs = &mut derived_metrics.global_status;
        gs.shot_advice_details =
            with_route_quote_pointer(&gs.shot_advice_action, std::mem::take(&mut gs.shot_advice_details), ps.route_quotes.as_ref());
    }
    // Cost basis (issue #98): plan buys from the accumulation ledger, and the whole stack
    // only when the operator configured an opening basis. A failed ledger read is stated
    // in the block (`unavailable`); it does not fail the cycle. The NOCK held is this
    // snapshot's own total, which is a whole number of NOCK, and is reported as one.
    let held_nock = derived_metrics.global_status.total_nock_amount.trim().parse::<f64>().ok();
    // Verified ladder buys (#167) enter the whole-stack basis like plan buys.
    let ladder_reads = ladder_readings(&raw_data);
    derived_metrics.cost_basis =
        Some(cost_basis_for_cycle(state, raw_data.spot_price_nock_usd, held_nock, &ladder_reads).await);
    // Capture directive strings before the metrics move into the snapshot envelope
    let next_directive_action = derived_metrics.global_status.shot_advice_action.clone();
    let next_directive_details = derived_metrics.global_status.shot_advice_details.clone();
    let next_plan_status = derived_metrics.accumulation_plan.clone();
    let next_range_top = range_top_reading(&raw_data);

    // Build snapshot data (cycle_snapshot_data). What the previous snapshot held
    // decides a closed position's first-seen time and whether its closing is pushed.
    let (mut snapshot_data, mut closed_notes) = {
        let prev = state.latest_snapshot.lock().await;
        cycle_snapshot_data(raw_data, derived_metrics, prev.as_ref().map(|s| &s.data), &Utc::now().to_rfc3339())
    };
    // Fees measured on our own ranges (2.10.0): at most one history query an hour, carried
    // forward between and priced at this cycle's pool price. Left out of the state hash.
    snapshot_data.derived_metrics.fee_yield = Some(fee_yield_for_cycle(&state.db, &snapshot_data, Utc::now()).await);
    // The operator's configured ladder shape, sized to the shared reserve gate (2.10.0):
    // from this snapshot alone, for a card with no inputs. Left out of the state hash.
    snapshot_data.derived_metrics.ladder_shape = ladder_shape_block(&snapshot_data, Utc::now());
    // The ladder suggestion (#168), measured on the assembled snapshot after the
    // directive strings were captured: it never changes the directive or a push. It reads
    // this cycle's position detection, attached above.
    attach_ladder_suggestion(&mut snapshot_data, &profile, Utc::now());
    // An emptied ladder offered again (#187): kept quiet from cycle to cycle, and its emptied
    // rungs tracked from the chain set aside by the cycle that first offers it, each checked
    // empty in this snapshot. Never fails the cycle; a config.yaml rung is never touched.
    {
        let prev = state.latest_snapshot.lock().await;
        carry_reoffer(prev.as_ref().and_then(|p| p.data.derived_metrics.ladder_suggestion.as_ref()), &mut snapshot_data);
    }
    let fresh_reoffer = snapshot_data.derived_metrics.ladder_suggestion.as_ref().and_then(|l| l.get("reoffer")).is_some_and(|r| r.get("carried") == Some(&serde_json::json!(false)));
    if let (true, Some(wallet)) = (fresh_reoffer, state.config.tracked_wallets.first()) {
        let set_aside = set_aside_emptied_rungs(&PositionStore::of(state), wallet, &snapshot_data).await;
        record_set_aside(&mut snapshot_data, &set_aside);
    }
    // The bet card (#181), on the assembled snapshot, like the ladder card: it never changes
    // the directive or a push. Left out of the state hash.
    attach_bet_suggestion(&mut snapshot_data, &profile, &bet_detection);
    // The exit preview (2.16.0): where the NOCK is, from the snapshot assembled above. It
    // takes no HTTP client and reads nothing; the exit quotes are read only on a signed-in
    // viewer's tap, never here. It never changes the directive or a push. Left out of the
    // state hash.
    attach_exit_preview(&mut snapshot_data);
    // Below the ladder bottom (#198): the descriptive signals on hourly closes of stored
    // snapshots (the hourly read above, at most one query an hour, carried forward) and the
    // buy's venue from the plan's route quotes. Left out of the state hash; they change no
    // amount.
    if let Some(sig) = signals_from_history(&profile, price_history.as_ref()) {
        if let Some(bb) = snapshot_data.derived_metrics.below_bottom.as_mut() {
            bb.signals = Some(sig);
        }
    }
    attach_buy_venue(&mut snapshot_data);
    // Ladder maintenance and the calls to action as events (#169), after everything they
    // read is attached. Their clocks come from the previous snapshot (in memory; the
    // latest stored one after a restart); a gap past the /health window restarts them.
    // Measurements only: the directive strings and the pushes were decided above.
    {
        let prev = state.latest_snapshot.lock().await;
        // The longest gap the schedule itself leaves: a quiet chain with nobody looking.
        let gap_limit = max_snapshot_age_seconds(false, state.idle_window_seconds(), state.config.quiet_full_read_seconds) as i64 + HEALTH_SYNC_GRACE_SECONDS;
        attach_maintenance_and_events(&mut snapshot_data, &profile, prev.as_ref(), gap_limit, Utc::now());
        // A crossing below the ladder bottom (#198) is a fact of its own, pushed once like a
        // position closing: decided against the previous stored snapshot's alert (its
        // episode), so a restart neither swallows nor repeats it. Never a directive change.
        closed_notes.extend(below_bottom_push(
            prev.as_ref().and_then(|p| p.data.derived_metrics.below_bottom.as_ref()),
            snapshot_data.derived_metrics.below_bottom.as_ref(),
        ));
    }

    // A crossing of one of the bet field's heavy-side levels (#196) is a fact of its own,
    // pushed once like a position closing: it is decided against the previous snapshot, so
    // the next cycle, compared against this one, finds no crossing and pushes nothing.
    closed_notes.extend(bet_field_push(&snapshot_data));

    // Compute deterministic state hash
    let state_hash = compute_state_hash(&snapshot_data);

    // Build envelope
    let now = Utc::now();
    // Notifications (issues #28, #89): decided here against the previous snapshot, sent
    // only after this one is stored. A directive change notifies, and so do a plan
    // completing, the price-source range being exited and a tracked position closing
    // (#144). A first cycle with no previous snapshot stays silent.
    let stored_prev = match state.latest_snapshot.lock().await.as_ref() {
        Some(s) => (
            Some(s.data.derived_metrics.global_status.shot_advice_action.clone()),
            s.data.derived_metrics.accumulation_plan.clone(),
        ),
        None => (None, None),
    };
    // A cycle that could not read the plan ledger is never the news, nor the baseline
    // the next good cycle is compared against (issue #130).
    let (prev_directive, prev_plan_status) =
        notification_baseline(stored_prev, last_ledger_read_cycle(), &next_directive_action, next_plan_status.as_ref());
    let range_exit = range_exit_note(last_range_top_reading().as_ref(), next_range_top.as_ref());
    let notification = cycle_notification_with_closed(
        prev_directive.as_deref(),
        &next_directive_action,
        &next_directive_details,
        prev_plan_status.as_ref(),
        next_plan_status.as_ref(),
        range_exit.as_deref(),
        &closed_notes,
        state.config.notifications.cockpit_url.as_deref(),
    );

    let envelope = SnapshotEnvelope {
        meta: SnapshotMeta {
            generated_at: now,
            state_hash: state_hash.clone(),
            version: SNAPSHOT_SPEC_VERSION.to_string(),
            snapshot_id: Uuid::new_v4(),
        },
        data: snapshot_data,
    };

    // Extract values for logging before moving
    let snapshot_id = envelope.meta.snapshot_id;
    let state_hash = envelope.meta.state_hash.clone();

    // Store in database with deduplication
    store_snapshot(&state.db, &envelope).await?;

    // Update in-memory cache
    *state.latest_snapshot.lock().await = Some(envelope);
    remember_range_top_reading(next_range_top);
    remember_ledger_read_cycle(&next_directive_action, next_plan_status.as_ref());

    // Sent after the store: a cycle whose store fails leaves the previous snapshot in
    // place, so the same transition is decided again next cycle and is pushed once, when
    // it is on record, instead of once per failed attempt. Delivery failures are logged,
    // never fatal.
    if let Some(text) = notification {
        dispatch_notifications(state, &text).await;
    }

    let duration_ms = start_time.elapsed().as_millis() as u64;
    state.last_sync_duration_ms.store(duration_ms, std::sync::atomic::Ordering::Relaxed);

    tracing::info!(
        "Ingestion complete in {duration_ms}ms: snapshot_id={}, hash={}",
        snapshot_id,
        &state_hash[..16]
    );

    Ok(())
}

/// The snapshot payload of one cycle, from its reads and metrics. Pure.
///
/// The positions carry every stamp the cycle's fee rows were built from (pool activity
/// and, since #91, staking and the fees note). Closed positions (#144) are listed
/// beside the live ones, never among them: `prev` (the previous snapshot) supplies the
/// time each was first recorded as closed, and decides which closings are news. The
/// second value is one sentence per position that was live in `prev` and is closed now.
pub(crate) fn cycle_snapshot_data(
    mut raw_data: RawOnChainData,
    derived_metrics: DerivedMetrics,
    prev: Option<&SnapshotData>,
    now: &str,
) -> (SnapshotData, Vec<String>) {
    let positions = snapshot_positions(&raw_data);
    // One reading per tracked ladder (#167); empty, and absent from the payload, without one.
    let ladders = ladder_readings(&raw_data);
    let mut closed_positions = std::mem::take(&mut raw_data.closed_positions);
    stamp_first_seen_closed(&mut closed_positions, prev.map(|p| p.closed_positions.as_slice()), now);
    let prev_live_ids: Option<Vec<String>> =
        prev.map(|p| p.positions.iter().map(|x| x.position_id.clone()).collect());
    let closed_notes = closed_position_notes(prev_live_ids.as_deref(), &closed_positions);
    let snapshot_data = SnapshotData {
        wallet_balances: raw_data.wallet_balances,
        positions,
        pool_mechanics: raw_data.pool_mechanics,
        concentrated_liquidity: raw_data.concentrated_liquidity,
        contract_fees: raw_data.contract_fees,
        closed_positions,
        ladders,
        derived_metrics,
    };
    (snapshot_data, closed_notes)
}

pub(crate) fn compute_state_hash(data: &SnapshotData) -> String {
    // Canonical JSON: sorted keys, no whitespace, wall-clock fields stripped
    let canonical = canonical_state_json(data);
    let mut hasher = Sha256::new();
    hasher.update(serde_json::to_vec(&canonical).unwrap());
    format!("{:x}", hasher.finalize())
}

/// Canonical hash input: the snapshot payload with every wall-clock field removed.
///
/// Timestamps (`updated_at`, `high_water_mark_date`, series `time_points`, channel
/// `start_time`/`end_time`/`break_point`, `LinePoint.time`) are produced fresh on every
/// ingestion cycle and carry no state information. Including them made the hash change
/// every cycle, defeating snapshot deduplication (`store_snapshot` would insert a new
/// row every cycle even when on-chain state was unchanged, growing the table unboundedly
/// and filling history charts with duplicate points).
pub(crate) fn canonical_state_json(data: &SnapshotData) -> serde_json::Value {
    let mut value = serde_json::to_value(data).expect("SnapshotData is JSON-serializable");
    strip_volatile_time_fields(&mut value);
    value
}

pub(crate) fn strip_volatile_time_fields(value: &mut serde_json::Value) {
    const VOLATILE_KEYS: [&str; 21] = [
        // The structural channels (#200): drawn on hourly closes of the stored history, so
        // they move every hour while the wallet's state does not. Hashing them would store
        // a row an hour by themselves.
        "structural_channels",
        // The exit preview (2.16.0): worked out from the hashed balances, positions, floor
        // and cost basis; it adds nothing to the wallet's state.
        "exit_preview",
        // Below the ladder bottom (#198): the alert's clocks, the signals on stored hourly
        // closes and the buy, worked out from the hashed state and the history. The doubled
        // deposits themselves are in lp_rebuild, which is hashed.
        "below_bottom",
        // The bet card (#181): worked out from the hashed positions and the bet pool's
        // price, which moves with every swap; it adds nothing to the wallet's state.
        "bet_suggestion",
        // The ladder shape (#169): worked out from the hashed positions and ladders.
        "ladder_profile",
        // Ladder maintenance and the calls-to-action events (#169): worked out from the
        // hashed state, the clocks carried from the previous snapshot and this cycle's
        // time ("out of range above for 3.2 h"). Hashing them would store a row every cycle.
        "ladder_maintenance",
        "events",
        // Position detection's scan block (v0.9.0): the chain's head moves every cycle.
        "checked_at_block",
        // Route quotes for a due tranche (issue #115): contract reads at a stated
        // block, fresh every cycle. They say nothing about the wallet's state.
        "route_quotes",
        // Fees measured over stored history (2.10.0): derived from the rows already
        // stored, re-priced every cycle. Hashing it would store a row every cycle.
        "fee_yield",
        // The pool's in-range liquidity (2.10.0): the pool's state, not the wallet's.
        "active_liquidity_raw",
        // The configured ladder shape (2.10.0): worked out from the hashed state and the
        // fee measurement, so it adds nothing to the state.
        "ladder_shape",
        // A rung's fee estimate on the ladder suggestion: the same measurement, re-measured
        // at most hourly. The rest of the suggestion follows from the hashed state.
        "fee_estimate",
        // Fill detection's check time (issue #118): fresh every cycle, no state.
        "last_checked_at",
        "updated_at",
        "high_water_mark_date",
        "time_points",
        "time",
        "start_time",
        "end_time",
        // A close's time. It is inside structural_channels, which is left out whole.
        "break_point",
    ];
    match value {
        serde_json::Value::Object(map) => {
            for key in VOLATILE_KEYS {
                map.remove(key);
            }
            for (_, v) in map.iter_mut() {
                strip_volatile_time_fields(v);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                strip_volatile_time_fields(item);
            }
        }
        _ => {}
    }
}

pub(crate) async fn store_snapshot(db: &PgPool, envelope: &SnapshotEnvelope) -> Result<()> {
    // Deduplicate: check if most recent snapshot has identical state hash
    let latest = sqlx::query!(
        "SELECT snapshot_id, state_hash FROM snapshots ORDER BY generated_at DESC LIMIT 1"
    )
    .fetch_optional(db)
    .await?;

    if let Some(ref r) = latest {
        if r.state_hash.trim() == envelope.meta.state_hash.trim() {
            tracing::info!(
                "State hash unchanged ({}), preserving historical snapshot timestamp",
                &r.state_hash[..16]
            );
            return Ok(());
        }
    }

    let mut data_json = serde_json::to_value(&envelope.data)?;
    slim_stored_data(&mut data_json);
    sqlx::query!(
        r#"
        INSERT INTO snapshots (snapshot_id, generated_at, state_hash, version, data)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (snapshot_id) DO UPDATE SET
            generated_at = EXCLUDED.generated_at,
            state_hash = EXCLUDED.state_hash,
            version = EXCLUDED.version,
            data = EXCLUDED.data
        "#,
        envelope.meta.snapshot_id,
        envelope.meta.generated_at,
        envelope.meta.state_hash,
        envelope.meta.version,
        data_json
    )
    .execute(db)
    .await?;
    Ok(())
}

/// What a stored row leaves out (review of #166 rungs, finding 8). The fee measurement's
/// by-day and per-band detail and the ladder shape's grid and full fee estimates are
/// re-derived every cycle and are kept in the worker's memory (the latest snapshot,
/// served by the API and both MCP transports); a stored row keeps the summary, with a
/// note naming what is left out. That keeps each row's added size to a few KB, so the
/// scans over stored rows (the hourly fee query, the high-water mark) stay bounded. Pure.
pub(crate) const STORED_DETAIL_NOTE: &str = "left out of the stored row: the latest snapshot in the worker's memory carries it, and the next cycle measures it again";

pub(crate) fn slim_stored_data(data: &mut serde_json::Value) {
    if let Some(pools) = data.pointer_mut("/derived_metrics/fee_yield/pools").and_then(|p| p.as_array_mut()) {
        for p in pools {
            if let Some(o) = p.as_object_mut() {
                o.remove("by_day");
                o.remove("spans");
                o.insert("detail_note".to_string(), serde_json::json!(format!("by_day and spans are {STORED_DETAIL_NOTE}")));
            }
        }
    }
    if let Some(shape) = data.pointer_mut("/derived_metrics/ladder_shape").and_then(|v| v.as_object_mut()) {
        shape.remove("grid");
        shape.remove("tracked_note");
        if let Some(fb) = shape.get_mut("floor_breach_effect").filter(|v| v.is_object()) {
            *fb = serde_json::json!({ "status": fb["status"], "reason": fb["reason"] });
        }
        if let Some(rungs) = shape.get_mut("rungs").and_then(|r| r.as_array_mut()) {
            for r in rungs {
                if let Some(o) = r.as_object_mut() {
                    for k in ["mint_note", "remaining_note", "round_trip", "if_pulled_at_fill"] {
                        o.remove(k);
                    }
                    if let Some(cap) = o.get_mut("cap").and_then(|c| c.as_object_mut()) {
                        cap.remove("note");
                        cap.remove("band_rule");
                    }
                }
                let Some(fe) = r.get("fee_estimate").cloned() else { continue };
                let g = |p: &str| fe.pointer(p).cloned().unwrap_or(serde_json::Value::Null);
                r["fee_estimate"] = serde_json::json!({
                    "status": g("/status"),
                    "reason": g("/reason"),
                    "per_day_in_range_usd": g("/per_day_in_range_usd"),
                    "per_day_in_range_diluted_usd": g("/per_day_in_range_diluted_usd"),
                    "measured_days": g("/measured_days"),
                    "intervals": g("/intervals"),
                    "in_range_share_pct": g("/in_range_share_stored_history/share_pct"),
                    "replay_inside_upper_usd": g("/stored_history_replay/inside_upper_usd"),
                    "replay_edge_upper_usd": g("/stored_history_replay/edge_upper_usd"),
                    "band_usd_per_day": g("/band_measured/usd_per_day"),
                    "detail_note": format!("the full estimate is {STORED_DETAIL_NOTE}"),
                });
            }
        }
        shape.insert("detail_note".to_string(), serde_json::json!(format!("the grid, the full fee estimates, the floor-crossing detail, round trips and notes are {STORED_DETAIL_NOTE}")));
    }
    // The ladder suggestion's fee estimates are outside the state hash (re-measured
    // hourly), so a stored row would keep whichever one it was first stored with: it
    // states that they are left out instead.
    if let Some(rungs) = data.pointer_mut("/derived_metrics/ladder_suggestion/rungs").and_then(|r| r.as_array_mut()) {
        for r in rungs {
            if r.get("fee_estimate").map_or(false, |f| f.is_object()) {
                r["fee_estimate"] = serde_json::json!({ "status": "unavailable", "reason": format!("the fee estimate is {STORED_DETAIL_NOTE}") });
            }
        }
    }
    slim_stored_ladder_suggestion(data);
    // The structural channels' line points and closes (#200) are measured again every
    // cycle from the stored history itself: a stored row keeps the rule, the window and
    // each channel's times.
    slim_stored_channels(data);
}

/// Why a stored ladder card is not shown (it is read back after a restart).
pub(crate) const STORED_LADDER_NOTE: &str = "This is the stored row of the ladder card: its links, amounts to enter, limits, picture and outcomes are left out of it. The next cycle shows the whole card again.";

/// The ladder card in a stored row (review of the bottle, finding 1): what it said and
/// what each deposit was (its rung, ticks, pool and exact mint, which position detection
/// matches a new NFT against after a restart), without the links, texts, picture, gates
/// and outcomes, which the worker's memory carries. A stored ready card is not shown: it
/// says so, and the next cycle shows the whole card again. Pure.
pub(crate) fn slim_stored_ladder_suggestion(data: &mut serde_json::Value) {
    let Some(l) = data.pointer_mut("/derived_metrics/ladder_suggestion").and_then(|v| v.as_object_mut()) else {
        return;
    };
    for k in ["assumptions", "stated", "picture", "outcomes", "after_deposit", "gates", "wallet_after", "mint_note", "candidates", "fit"] {
        if l.contains_key(k) {
            l.insert(k.to_string(), serde_json::Value::Null);
        }
    }
    let keep = |v: &serde_json::Value, keys: &[&str]| -> serde_json::Value {
        match v.as_object() {
            Some(o) => serde_json::Value::Object(keys.iter().filter_map(|k| o.get(*k).map(|x| (k.to_string(), x.clone()))).collect()),
            None => serde_json::Value::Null,
        }
    };
    if let Some(rungs) = l.get_mut("rungs").and_then(|r| r.as_array_mut()) {
        for r in rungs.iter_mut() {
            *r = serde_json::json!({
                "index": r["index"],
                "of": r["of"],
                "rung": r["rung"],
                "status": r["status"],
                "summary": r["summary"],
                "tick_lower": r["tick_lower"],
                "tick_upper": r["tick_upper"],
                "pool": keep(&r["pool"], &["position_id", "protocol", "network", "pool_id", "label"]),
                "usdc": keep(&r["usdc"], &["amount", "raw", "to_enter"]),
                "nock": keep(&r["nock"], &["amount", "raw", "to_enter"]),
                "mint": r["mint"],
                "fee_estimate": r["fee_estimate"],
            });
        }
    }
    if let Some(rows) = l.get_mut("shape").and_then(|s| s.get_mut("rungs")).and_then(|r| r.as_array_mut()) {
        for r in rows.iter_mut() {
            *r = keep(r, &["index", "of", "rung", "status", "text", "tick_lower", "tick_upper", "remaining_usdc", "counterparts", "found"]);
        }
    }
    if l.get("shown").and_then(|v| v.as_bool()) == Some(true) {
        l.insert("shown".to_string(), serde_json::json!(false));
        l.insert("reason".to_string(), serde_json::json!(STORED_LADDER_NOTE));
    }
    l.insert("detail_note".to_string(), serde_json::json!(format!("the deposit links, texts, limits, picture, gates and outcomes are {STORED_DETAIL_NOTE}")));
}
