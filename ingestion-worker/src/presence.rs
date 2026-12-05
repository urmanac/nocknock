//! Who is looking, and how often the worker reads the chain because of it.
//!
//! Every ingestion cycle costs RPC compute units (about 170 requests in December 2026),
//! so the worker reads the chain on a slow idle interval (`idle_sync_window_seconds`) and
//! only goes back to `sync_window_seconds` while a signed-in viewer is present.
//!
//! A viewer signs in by signing a one-time message with a tracked wallet
//! (`personal_sign`, EIP-191): `POST /v1/session/challenge`, then `POST /v1/session/verify`
//! with the signature, which answers a session token. Nothing is sent to the chain and no
//! RPC call is made: the address is recovered from the signature here. While the
//! dashboard (or a phone app) is on screen it sends `POST /v1/presence` with the token
//! about once a minute; a viewer is present for `PRESENCE_TTL_SECONDS` after the last
//! one. `POST /v1/ingest` needs the same token.
//!
//! A session lasts `SESSION_TTL_SECONDS` (30 days) from its last use, so a viewer who
//! comes back inside that time never signs again: looking needs no wallet connection at
//! all, only the token. Sessions are kept in memory and in the `viewer_sessions` table
//! (so a restart or a deploy signs nobody out), as the SHA-256 of the token, never the
//! token itself, and no handler logs it. The table is written in the background: a
//! database that cannot be written leaves the session working until the next restart.
//!
//! Not covered: a contract wallet (EIP-1271), whose signature cannot be recovered to its
//! own address without a chain read.

use crate::*;
use k256::ecdsa::{RecoveryId, Signature, VerifyingKey};
use sha3::Keccak256;
use std::time::{Duration, Instant};

/// How long a sign-in message may wait for its signature.
pub(crate) const CHALLENGE_TTL_SECONDS: u64 = 300;
/// How long a session token is good for after its last use (it slides).
pub(crate) const SESSION_TTL_SECONDS: i64 = 30 * 24 * 3600;
/// A session's last use is written to the database at most this often.
pub(crate) const SESSION_TOUCH_SECONDS: i64 = 3600;
/// How long after its last heartbeat a viewer still counts as present. The dashboard
/// sends one every `PRESENCE_HEARTBEAT_SECONDS`, so one lost heartbeat does not end it.
pub(crate) const PRESENCE_TTL_SECONDS: u64 = 150;
/// What a client is told to use as its heartbeat interval.
pub(crate) const PRESENCE_HEARTBEAT_SECONDS: u64 = 60;
/// Unanswered sign-in messages and live sessions kept at most. Past it the oldest goes.
pub(crate) const MAX_CHALLENGES: usize = 32;
pub(crate) const MAX_SESSIONS: usize = 32;

/// The exact text a wallet is asked to sign. Pure. The server rebuilds it from what it
/// stored for the nonce, so a client cannot have a different text accepted.
pub(crate) fn sign_in_message(address: &str, nonce: &str, issued: &DateTime<Utc>) -> String {
    format!(
        "NockNock sign-in\n\nThis signature only proves you hold this wallet. It sends no transaction and spends nothing.\n\nWallet: {}\nNonce: {}\nIssued: {}",
        address.to_lowercase(),
        nonce,
        issued.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    )
}

/// The address (0x, lowercase) whose key made `signature_hex` over `message` with
/// `personal_sign` (EIP-191 version 0x45). Pure. The signature is 65 bytes, r ‖ s ‖ v,
/// with v 27/28 or 0/1.
pub(crate) fn recover_personal_sign_address(message: &str, signature_hex: &str) -> Result<String> {
    let bytes = hex::decode(signature_hex.trim().trim_start_matches("0x"))
        .map_err(|_| anyhow::anyhow!("the signature is not hex"))?;
    if bytes.len() != 65 {
        return Err(anyhow::anyhow!("the signature is {} bytes, not 65", bytes.len()));
    }
    let v = match bytes[64] {
        27 | 28 => bytes[64] - 27,
        0 | 1 => bytes[64],
        other => return Err(anyhow::anyhow!("the signature's recovery byte is {other}, not 27, 28, 0 or 1")),
    };
    let mut signature =
        Signature::from_slice(&bytes[..64]).map_err(|_| anyhow::anyhow!("the signature's r and s are not a valid pair"))?;
    let mut recovery = v;
    // A wallet may send the high-s twin of a signature: it names the same signer once s
    // and the recovery bit are both flipped.
    if let Some(low) = signature.normalize_s() {
        signature = low;
        recovery ^= 1;
    }
    let recovery = RecoveryId::from_byte(recovery).ok_or_else(|| anyhow::anyhow!("the recovery byte is out of range"))?;
    let mut hasher = Keccak256::new();
    hasher.update(format!("\x19Ethereum Signed Message:\n{}", message.len()).as_bytes());
    hasher.update(message.as_bytes());
    let digest = hasher.finalize();
    let key = VerifyingKey::recover_from_prehash(&digest, &signature, recovery)
        .map_err(|_| anyhow::anyhow!("no key recovers from the signature"))?;
    let point = key.to_encoded_point(false);
    let hashed = Keccak256::digest(&point.as_bytes()[1..]);
    Ok(format!("0x{}", hex::encode(&hashed[12..])))
}

/// Seconds between cycles: the short window while a viewer is present, the idle one
/// otherwise. Pure. The idle window is never shorter than the short one.
pub(crate) fn cycle_window_seconds(viewer_present: bool, active_seconds: u64, idle_seconds: u64) -> u64 {
    if viewer_present {
        active_seconds.max(1)
    } else {
        idle_seconds.max(active_seconds).max(1)
    }
}

/// How long the scheduler waits before the next cycle. Pure. Zero when no cycle has
/// started yet (boot) or the window has already passed.
pub(crate) fn next_cycle_delay(since_last_cycle: Option<Duration>, window_seconds: u64) -> Duration {
    match since_last_cycle {
        None => Duration::ZERO,
        Some(since) => Duration::from_secs(window_seconds).saturating_sub(since),
    }
}

/// Why a sign-in was refused. The text is safe to send to the client.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SignInRefusal {
    UnknownNonce,
    Expired,
    WrongAddress,
    BadSignature(String),
    WrongSigner,
}

impl SignInRefusal {
    pub(crate) fn describe(&self) -> String {
        match self {
            SignInRefusal::UnknownNonce => "this sign-in message is not one the worker issued, or it was already used: ask for a new one".to_string(),
            SignInRefusal::Expired => format!("this sign-in message is older than {CHALLENGE_TTL_SECONDS} seconds: ask for a new one"),
            SignInRefusal::WrongAddress => "this sign-in message was issued for another wallet".to_string(),
            SignInRefusal::BadSignature(why) => format!("the signature could not be read: {why}"),
            SignInRefusal::WrongSigner => "the signature was not made by the wallet it names".to_string(),
        }
    }
}

struct Challenge {
    address: String,
    issued: DateTime<Utc>,
    at: Instant,
}

struct Session {
    last_used: DateTime<Utc>,
    /// The last use the database holds.
    stored: DateTime<Utc>,
}

/// What a token is, and whether its last use should be written to the database now
/// (`Some(key)`: the row's key).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SessionUse {
    Invalid,
    Valid(Option<String>),
}

#[derive(Default)]
struct PresenceInner {
    challenges: HashMap<String, Challenge>,
    /// Keyed by the SHA-256 of the token.
    sessions: HashMap<String, Session>,
    last_heartbeat: Option<Instant>,
    /// The last scheduled tick or cycle: what the schedule counts from.
    last_cycle_started: Option<Instant>,
    /// The last full cycle, and the chain just before it (quiet.rs).
    last_full_cycle_started: Option<Instant>,
    baseline: Option<ChainBaseline>,
    /// The last time the cheap evidence showed nothing had moved since the snapshot.
    last_quiet_check: Option<DateTime<Utc>>,
}

/// Sign-ins, sessions, the last heartbeat and when the last cycle started. Every method
/// takes the time, so the tests need no clock.
#[derive(Default)]
pub(crate) struct Presence {
    inner: std::sync::Mutex<PresenceInner>,
    /// Wakes the scheduler: a viewer arrived, so the next cycle may be due now.
    pub(crate) wake: tokio::sync::Notify,
}

fn token_key(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

impl Presence {
    fn lock(&self) -> std::sync::MutexGuard<'_, PresenceInner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Remember a sign-in message for `address` under `nonce` and return its text.
    pub(crate) fn issue_challenge(&self, address: &str, nonce: &str, issued: DateTime<Utc>, now: Instant) -> String {
        let mut inner = self.lock();
        inner.challenges.retain(|_, c| now.duration_since(c.at).as_secs() < CHALLENGE_TTL_SECONDS);
        while inner.challenges.len() >= MAX_CHALLENGES {
            let Some(oldest) = inner.challenges.iter().min_by_key(|(_, c)| c.at).map(|(k, _)| k.clone()) else { break };
            inner.challenges.remove(&oldest);
        }
        let address = address.to_lowercase();
        let message = sign_in_message(&address, nonce, &issued);
        inner.challenges.insert(nonce.to_string(), Challenge { address, issued, at: now });
        message
    }

    /// Check the signature for the message issued under `nonce` and, when it was made by
    /// `address`, open a session for `token`. A nonce is used up by its first attempt.
    /// Answers the key of the row to store.
    pub(crate) fn redeem(&self, address: &str, nonce: &str, signature_hex: &str, token: &str, now: Instant, now_utc: DateTime<Utc>) -> std::result::Result<String, SignInRefusal> {
        let mut inner = self.lock();
        let challenge = inner.challenges.remove(nonce).ok_or(SignInRefusal::UnknownNonce)?;
        if now.duration_since(challenge.at).as_secs() >= CHALLENGE_TTL_SECONDS {
            return Err(SignInRefusal::Expired);
        }
        let address = address.to_lowercase();
        if challenge.address != address {
            return Err(SignInRefusal::WrongAddress);
        }
        let message = sign_in_message(&challenge.address, nonce, &challenge.issued);
        let signer = recover_personal_sign_address(&message, signature_hex).map_err(|e| SignInRefusal::BadSignature(e.to_string()))?;
        if signer != address {
            return Err(SignInRefusal::WrongSigner);
        }
        let key = token_key(token);
        Self::insert_session(&mut inner, key.clone(), now_utc, now_utc);
        Ok(key)
    }

    fn insert_session(inner: &mut PresenceInner, key: String, last_used: DateTime<Utc>, now_utc: DateTime<Utc>) {
        inner.sessions.retain(|_, s| (now_utc - s.last_used).num_seconds() < SESSION_TTL_SECONDS);
        while inner.sessions.len() >= MAX_SESSIONS {
            let Some(oldest) = inner.sessions.iter().min_by_key(|(_, s)| s.last_used).map(|(k, _)| k.clone()) else { break };
            inner.sessions.remove(&oldest);
        }
        inner.sessions.insert(key, Session { last_used, stored: last_used });
    }

    /// A session read back from the database at startup, by its key.
    pub(crate) fn restore_session(&self, key: &str, last_used: DateTime<Utc>, now_utc: DateTime<Utc>) {
        if (now_utc - last_used).num_seconds() < SESSION_TTL_SECONDS {
            Self::insert_session(&mut self.lock(), key.to_string(), last_used, now_utc);
        }
    }

    /// Use a token: a session that has not expired is valid and its 30 days start again.
    pub(crate) fn use_session(&self, token: &str, now_utc: DateTime<Utc>) -> SessionUse {
        if token.is_empty() {
            return SessionUse::Invalid;
        }
        let key = token_key(token);
        let mut inner = self.lock();
        let Some(session) = inner.sessions.get_mut(&key) else {
            return SessionUse::Invalid;
        };
        if (now_utc - session.last_used).num_seconds() >= SESSION_TTL_SECONDS {
            inner.sessions.remove(&key);
            return SessionUse::Invalid;
        }
        session.last_used = now_utc;
        if (now_utc - session.stored).num_seconds() >= SESSION_TOUCH_SECONDS {
            session.stored = now_utc;
            return SessionUse::Valid(Some(key));
        }
        SessionUse::Valid(None)
    }

    /// A signed-in viewer says it is on screen. `Invalid` (and nothing recorded) without
    /// a valid session.
    pub(crate) fn heartbeat(&self, token: &str, now: Instant, now_utc: DateTime<Utc>) -> SessionUse {
        let used = self.use_session(token, now_utc);
        if used != SessionUse::Invalid {
            self.lock().last_heartbeat = Some(now);
        }
        used
    }

    /// End the session of `token` and answer its key. A viewer that signs out stops
    /// counting once no session is left.
    pub(crate) fn sign_out(&self, token: &str) -> String {
        let key = token_key(token);
        let mut inner = self.lock();
        inner.sessions.remove(&key);
        if inner.sessions.is_empty() {
            inner.last_heartbeat = None;
        }
        key
    }

    pub(crate) fn viewer_present(&self, now: Instant) -> bool {
        self.lock().last_heartbeat.map(|at| now.duration_since(at).as_secs() < PRESENCE_TTL_SECONDS).unwrap_or(false)
    }

    /// A full cycle starts.
    pub(crate) fn note_cycle_started(&self, now: Instant) {
        let mut inner = self.lock();
        inner.last_cycle_started = Some(now);
        inner.last_full_cycle_started = Some(now);
    }

    /// A scheduled tick that may let the snapshot stand.
    pub(crate) fn note_tick(&self, now: Instant) {
        self.lock().last_cycle_started = Some(now);
    }

    pub(crate) fn since_last_full_cycle(&self, now: Instant) -> Option<Duration> {
        self.lock().last_full_cycle_started.map(|at| now.duration_since(at))
    }

    /// The baseline of the cycle that just ended (None when it failed or could not be
    /// read). A new snapshot starts with no quiet check of its own.
    pub(crate) fn set_baseline(&self, baseline: Option<ChainBaseline>) {
        let mut inner = self.lock();
        inner.baseline = baseline;
        inner.last_quiet_check = None;
    }

    pub(crate) fn baseline(&self) -> Option<ChainBaseline> {
        self.lock().baseline
    }

    pub(crate) fn note_quiet_check(&self, at: DateTime<Utc>) {
        self.lock().last_quiet_check = Some(at);
    }

    pub(crate) fn last_quiet_check(&self) -> Option<DateTime<Utc>> {
        self.lock().last_quiet_check
    }

    pub(crate) fn since_last_cycle(&self, now: Instant) -> Option<Duration> {
        self.lock().last_cycle_started.map(|at| now.duration_since(at))
    }
}

impl AppState {
    /// Seconds between scheduled cycles right now.
    pub(crate) fn cycle_window_seconds(&self, now: Instant) -> u64 {
        cycle_window_seconds(self.presence.viewer_present(now), self.config.sync_window_seconds, self.config.idle_sync_window_seconds)
    }

    /// The longest gap between two cycles the schedule allows.
    pub(crate) fn idle_window_seconds(&self) -> u64 {
        cycle_window_seconds(false, self.config.sync_window_seconds, self.config.idle_sync_window_seconds)
    }

    /// The age a reader should judge the snapshot against (/health, the MCP texts, the
    /// dashboard): the oldest it may get while the schedule is keeping its promise. A
    /// snapshot stands for as long as the cheap evidence says nothing moved (quiet.rs),
    /// up to the idle window while a viewer is present and `quiet_full_read_seconds`
    /// otherwise.
    pub(crate) fn health_window_seconds(&self, now: Instant) -> u64 {
        max_snapshot_age_seconds(self.presence.viewer_present(now), self.idle_window_seconds(), self.config.quiet_full_read_seconds)
    }
}

/// The session token of a request: `Authorization: Bearer <token>`.
pub(crate) fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(axum::http::header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.trim().split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim()).filter(|t| !t.is_empty())
}

/// 401 SIGN_IN_REQUIRED, for a request that needs a session and has none.
pub(crate) fn sign_in_required() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({
            "error": "SIGN_IN_REQUIRED",
            "detail": "Sign in with the tracked wallet to refresh: reading the chain on demand is for a signed-in viewer (the dashboard's Sign in with wallet button; over the API, POST /v1/session/challenge then /v1/session/verify)."
        })),
    )
        .into_response()
}

fn random_hex(bytes: usize) -> Result<String> {
    let mut buf = vec![0u8; bytes];
    getrandom::getrandom(&mut buf).map_err(|e| anyhow::anyhow!("the system gave no random bytes: {e}"))?;
    Ok(hex::encode(buf))
}

fn refused(status: StatusCode, code: &str, detail: String) -> Response {
    (status, Json(json!({ "error": code, "detail": detail }))).into_response()
}

fn is_tracked_wallet(config: &AppConfig, address: &str) -> bool {
    config.tracked_wallets.iter().any(|w| w.trim().eq_ignore_ascii_case(address.trim()))
}

#[derive(Deserialize)]
pub(crate) struct ChallengeRequest {
    address: String,
}

/// POST /v1/session/challenge: the text for a tracked wallet to sign.
pub(crate) async fn session_challenge_handler(Extension(state): Extension<Arc<AppState>>, Json(req): Json<ChallengeRequest>) -> Response {
    if !is_tracked_wallet(&state.config, &req.address) {
        return refused(StatusCode::FORBIDDEN, "NOT_A_TRACKED_WALLET", "only a wallet in tracked_wallets can sign in".to_string());
    }
    let nonce = match random_hex(16) {
        Ok(n) => n,
        Err(e) => return refused(StatusCode::INTERNAL_SERVER_ERROR, "NO_RANDOMNESS", e.to_string()),
    };
    let message = state.presence.issue_challenge(&req.address, &nonce, Utc::now(), Instant::now());
    Json(json!({ "nonce": nonce, "message": message, "expires_in_seconds": CHALLENGE_TTL_SECONDS })).into_response()
}

#[derive(Deserialize)]
pub(crate) struct VerifyRequest {
    address: String,
    nonce: String,
    signature: String,
}

/// POST /v1/session/verify: the signature for a challenge, answered with a session token.
pub(crate) async fn session_verify_handler(Extension(state): Extension<Arc<AppState>>, Json(req): Json<VerifyRequest>) -> Response {
    if !is_tracked_wallet(&state.config, &req.address) {
        return refused(StatusCode::FORBIDDEN, "NOT_A_TRACKED_WALLET", "only a wallet in tracked_wallets can sign in".to_string());
    }
    let token = match random_hex(32) {
        Ok(t) => t,
        Err(e) => return refused(StatusCode::INTERNAL_SERVER_ERROR, "NO_RANDOMNESS", e.to_string()),
    };
    match state.presence.redeem(&req.address, &req.nonce, &req.signature, &token, Instant::now(), Utc::now()) {
        Ok(key) => {
            store_session_in_background(&state, key, req.address.to_lowercase());
            Json(json!({
            "token": token,
            "expires_in_seconds": SESSION_TTL_SECONDS,
            "heartbeat_seconds": PRESENCE_HEARTBEAT_SECONDS
            }))
            .into_response()
        }
        Err(refusal) => refused(StatusCode::UNAUTHORIZED, "SIGN_IN_REFUSED", refusal.describe()),
    }
}

/// POST /v1/presence: a signed-in viewer is on screen. Wakes the scheduler, which runs a
/// cycle now when the snapshot is older than the short window.
pub(crate) async fn presence_handler(Extension(state): Extension<Arc<AppState>>, headers: HeaderMap) -> Response {
    let now = Instant::now();
    match bearer_token(&headers).map(|t| state.presence.heartbeat(t, now, Utc::now())).unwrap_or(SessionUse::Invalid) {
        SessionUse::Invalid => return sign_in_required(),
        SessionUse::Valid(touch) => touch_session_in_background(&state, touch),
    }
    state.presence.wake.notify_one();
    Json(json!({
        "viewer_present": true,
        "present_for_seconds": PRESENCE_TTL_SECONDS,
        "heartbeat_seconds": PRESENCE_HEARTBEAT_SECONDS,
        "sync_window_seconds": state.config.sync_window_seconds,
        "idle_sync_window_seconds": state.idle_window_seconds()
    }))
    .into_response()
}

/// POST /v1/session/end: sign out.
pub(crate) async fn session_end_handler(Extension(state): Extension<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Some(token) = bearer_token(&headers) {
        let key = state.presence.sign_out(token);
        let db = state.db.clone();
        tokio::spawn(async move {
            if let Err(e) = sqlx::query("DELETE FROM viewer_sessions WHERE token_sha256 = $1").bind(key).execute(&db).await {
                tracing::warn!("a signed-out session could not be deleted: {e}");
            }
        });
    }
    Json(json!({ "signed_out": true })).into_response()
}

/// True when the request carries a valid session; its use is recorded.
pub(crate) fn request_has_session(state: &Arc<AppState>, headers: &HeaderMap) -> bool {
    match bearer_token(headers).map(|t| state.presence.use_session(t, Utc::now())).unwrap_or(SessionUse::Invalid) {
        SessionUse::Invalid => false,
        SessionUse::Valid(touch) => {
            touch_session_in_background(state, touch);
            true
        }
    }
}

fn store_session_in_background(state: &Arc<AppState>, key: String, address: String) {
    let db = state.db.clone();
    tokio::spawn(async move {
        let stored = sqlx::query(
            "INSERT INTO viewer_sessions (token_sha256, address) VALUES ($1, $2) ON CONFLICT (token_sha256) DO UPDATE SET last_used_at = NOW()",
        )
        .bind(key)
        .bind(address)
        .execute(&db)
        .await;
        if let Err(e) = stored {
            tracing::warn!("a session could not be stored; it lasts until the worker restarts: {e}");
        }
    });
}

fn touch_session_in_background(state: &Arc<AppState>, key: Option<String>) {
    let Some(key) = key else { return };
    let db = state.db.clone();
    tokio::spawn(async move {
        if let Err(e) = sqlx::query("UPDATE viewer_sessions SET last_used_at = NOW() WHERE token_sha256 = $1").bind(key).execute(&db).await {
            tracing::warn!("a session's last use could not be stored: {e}");
        }
    });
}

/// At startup: forget expired sessions and read the others back, so a restart signs
/// nobody out. Fail-open: without the table the worker starts with no sessions.
pub(crate) async fn restore_sessions(state: &Arc<AppState>) {
    let ttl = SESSION_TTL_SECONDS as f64;
    if let Err(e) = sqlx::query("DELETE FROM viewer_sessions WHERE last_used_at < NOW() - make_interval(secs => $1)").bind(ttl).execute(&state.db).await {
        tracing::warn!("stored sessions could not be read: {e}");
        return;
    }
    match sqlx::query("SELECT token_sha256, last_used_at FROM viewer_sessions ORDER BY last_used_at ASC").fetch_all(&state.db).await {
        Ok(rows) => {
            let now = Utc::now();
            for row in rows {
                if let (Ok(key), Ok(last_used)) = (row.try_get::<String, _>("token_sha256"), row.try_get::<DateTime<Utc>, _>("last_used_at")) {
                    state.presence.restore_session(&key, last_used, now);
                }
            }
        }
        Err(e) => tracing::warn!("stored sessions could not be read: {e}"),
    }
}
