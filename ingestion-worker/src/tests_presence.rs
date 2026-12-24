//! Wallet sign-in, sessions, presence and the idle/active schedule (presence.rs).

use crate::*;
use k256::ecdsa::SigningKey;
use sha3::Keccak256;
use std::time::{Duration, Instant};

/// The first account of the published Hardhat/Anvil test mnemonic. A test key everyone
/// knows: it holds nothing and is used here only to make signatures.
const TEST_KEY: &str = "ac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80";
const TEST_ADDRESS: &str = "0xf39fd6e51aad88f6f4ce6ab8827279cfffb92266";
/// The second account of the same mnemonic.
const OTHER_KEY: &str = "59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d";
const OTHER_ADDRESS: &str = "0x70997970c51812dc3a010c7d01b50e0d17dc79c8";

/// What a wallet's `personal_sign` returns for `message`: r ‖ s ‖ v, v 27 or 28.
fn personal_sign(key_hex: &str, message: &str) -> String {
    let key = SigningKey::from_slice(&hex::decode(key_hex).unwrap()).unwrap();
    let mut hasher = Keccak256::new();
    hasher.update(format!("\x19Ethereum Signed Message:\n{}", message.len()).as_bytes());
    hasher.update(message.as_bytes());
    let (signature, recovery) = key.sign_prehash_recoverable(&hasher.finalize()).unwrap();
    format!("0x{}{:02x}", hex::encode(signature.to_bytes()), recovery.to_byte() + 27)
}

fn issued() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 5, 12, 0, 0).unwrap()
}

#[test]
fn test_personal_sign_recovers_the_signer_address() {
    let message = sign_in_message(TEST_ADDRESS, "00112233445566778899aabbccddeeff", &issued());
    assert!(message.contains("Wallet: 0xf39fd6e51aad88f6f4ce6ab8827279cfffb92266"));
    assert!(message.contains("Issued: 2026-12-05T12:00:00Z"));
    assert!(message.contains("sends no transaction"));
    // The address is derived here from the key's public point; it equals the published one.
    assert_eq!(recover_personal_sign_address(&message, &personal_sign(TEST_KEY, &message)).unwrap(), TEST_ADDRESS);
    assert_eq!(recover_personal_sign_address(&message, &personal_sign(OTHER_KEY, &message)).unwrap(), OTHER_ADDRESS);
    // Another text recovers another address, never the signer's.
    let other = recover_personal_sign_address("some other text", &personal_sign(TEST_KEY, &message)).unwrap();
    assert_ne!(other, TEST_ADDRESS);
}

#[test]
fn test_signature_encodings_a_wallet_may_send() {
    let message = "hello";
    let signature = personal_sign(TEST_KEY, message);
    let bytes = hex::decode(signature.trim_start_matches("0x")).unwrap();
    // v as 0/1 instead of 27/28, and without the 0x prefix.
    let mut zero_one = bytes.clone();
    zero_one[64] -= 27;
    assert_eq!(recover_personal_sign_address(message, &hex::encode(&zero_one)).unwrap(), TEST_ADDRESS);
    // The high-s twin: s replaced by n - s and the recovery bit flipped.
    let low = k256::ecdsa::Signature::from_slice(&bytes[..64]).unwrap();
    let (r, s) = low.split_scalars();
    let high = k256::ecdsa::Signature::from_scalars(r, -*s).unwrap();
    let mut twin = high.to_bytes().to_vec();
    twin.push(if bytes[64] == 27 { 28 } else { 27 });
    assert_ne!(twin[..64], bytes[..64]);
    assert_eq!(recover_personal_sign_address(message, &hex::encode(&twin)).unwrap(), TEST_ADDRESS);

    // Refused, each with its reason.
    let short = recover_personal_sign_address(message, &hex::encode(&bytes[..64])).unwrap_err().to_string();
    assert!(short.contains("64 bytes, not 65"), "{short}");
    assert!(recover_personal_sign_address(message, "0xzz").unwrap_err().to_string().contains("not hex"));
    let mut bad_v = bytes.clone();
    bad_v[64] = 35;
    assert!(recover_personal_sign_address(message, &hex::encode(&bad_v)).unwrap_err().to_string().contains("recovery byte is 35"));
    let zeros = vec![0u8; 65];
    assert!(recover_personal_sign_address(message, &hex::encode(&zeros)).is_err());
}

#[test]
fn test_a_sign_in_is_accepted_once_and_only_from_the_wallet_it_names() {
    let presence = Presence::default();
    let t0 = Instant::now();
    let now = issued();

    let message = presence.issue_challenge("0xF39Fd6e51aad88F6F4ce6aB8827279cffFb92266", "n1", now, t0);
    assert_eq!(message, sign_in_message(TEST_ADDRESS, "n1", &now), "the address is lowercased in the text");
    let signature = personal_sign(TEST_KEY, &message);
    assert!(presence.redeem(TEST_ADDRESS, "n1", &signature, "token-1", t0, now).is_ok());
    assert_eq!(presence.use_session("token-1", now), SessionUse::Valid(None));
    assert_eq!(presence.use_session("token-2", now), SessionUse::Invalid);
    assert_eq!(presence.use_session("", now), SessionUse::Invalid);
    // The nonce is used up: the same signature opens nothing a second time.
    assert_eq!(presence.redeem(TEST_ADDRESS, "n1", &signature, "token-2", t0, now), Err(SignInRefusal::UnknownNonce));
    assert_eq!(presence.use_session("token-2", now), SessionUse::Invalid);

    // Signed by another key.
    let message = presence.issue_challenge(TEST_ADDRESS, "n2", now, t0);
    assert_eq!(presence.redeem(TEST_ADDRESS, "n2", &personal_sign(OTHER_KEY, &message), "t", t0, now), Err(SignInRefusal::WrongSigner));
    // A failed attempt uses the nonce up as well.
    assert_eq!(presence.redeem(TEST_ADDRESS, "n2", &personal_sign(TEST_KEY, &message), "t", t0, now), Err(SignInRefusal::UnknownNonce));

    // A message issued for one wallet, presented for another.
    let message = presence.issue_challenge(TEST_ADDRESS, "n3", now, t0);
    assert_eq!(presence.redeem(OTHER_ADDRESS, "n3", &personal_sign(OTHER_KEY, &message), "t", t0, now), Err(SignInRefusal::WrongAddress));

    // Too late.
    let message = presence.issue_challenge(TEST_ADDRESS, "n4", now, t0);
    let late = t0 + Duration::from_secs(CHALLENGE_TTL_SECONDS);
    assert_eq!(presence.redeem(TEST_ADDRESS, "n4", &personal_sign(TEST_KEY, &message), "t", late, now), Err(SignInRefusal::Expired));

    // Not a signature.
    presence.issue_challenge(TEST_ADDRESS, "n5", now, t0);
    assert!(matches!(presence.redeem(TEST_ADDRESS, "n5", "0x1234", "t", t0, now), Err(SignInRefusal::BadSignature(_))));
    assert_eq!(presence.use_session("t", now), SessionUse::Invalid);
    for refusal in [SignInRefusal::UnknownNonce, SignInRefusal::Expired, SignInRefusal::WrongAddress, SignInRefusal::WrongSigner] {
        assert!(!refusal.describe().is_empty());
    }
}

#[test]
fn test_unanswered_sign_in_messages_are_bounded() {
    let presence = Presence::default();
    let t0 = Instant::now();
    for i in 0..(MAX_CHALLENGES + 5) {
        presence.issue_challenge(TEST_ADDRESS, &format!("n{i}"), issued(), t0 + Duration::from_millis(i as u64));
    }
    let message = sign_in_message(TEST_ADDRESS, "n0", &issued());
    // The oldest was dropped to make room; the newest is still there.
    assert_eq!(presence.redeem(TEST_ADDRESS, "n0", &personal_sign(TEST_KEY, &message), "t", t0, issued()), Err(SignInRefusal::UnknownNonce));
    let last = format!("n{}", MAX_CHALLENGES + 4);
    let message = sign_in_message(TEST_ADDRESS, &last, &issued());
    assert!(presence.redeem(TEST_ADDRESS, &last, &personal_sign(TEST_KEY, &message), "t", t0, issued()).is_ok());
}

fn signed_in(presence: &Presence, token: &str, now: DateTime<Utc>) -> String {
    let t0 = Instant::now();
    let message = presence.issue_challenge(TEST_ADDRESS, token, now, t0);
    presence.redeem(TEST_ADDRESS, token, &personal_sign(TEST_KEY, &message), token, t0, now).unwrap()
}

#[test]
fn test_a_session_lasts_thirty_days_from_its_last_use() {
    let presence = Presence::default();
    let start = issued();
    let key = signed_in(&presence, "tok", start);
    assert_eq!(key.len(), 64, "the stored key is a SHA-256, not the token");
    assert_ne!(key, "tok");
    let day = chrono::Duration::days(1);

    // Inside the hour nothing is written to the database again.
    assert_eq!(presence.use_session("tok", start + chrono::Duration::minutes(59)), SessionUse::Valid(None));
    // After an hour the last use is due to be stored, once.
    assert_eq!(presence.use_session("tok", start + chrono::Duration::minutes(61)), SessionUse::Valid(Some(key.clone())));
    assert_eq!(presence.use_session("tok", start + chrono::Duration::minutes(62)), SessionUse::Valid(None));

    // A visit on day 29 keeps it, and the 30 days start again from that visit: day 58
    // is still inside them. No signature was asked for in between.
    assert!(matches!(presence.use_session("tok", start + day * 29), SessionUse::Valid(_)));
    assert!(matches!(presence.use_session("tok", start + day * 58), SessionUse::Valid(_)));
    // Thirty days without a visit end it, and it stays ended.
    assert_eq!(presence.use_session("tok", start + day * 88), SessionUse::Invalid);
    assert_eq!(presence.use_session("tok", start + day * 58), SessionUse::Invalid);
}

#[test]
fn test_a_stored_session_survives_a_restart_and_an_expired_one_does_not() {
    let before = Presence::default();
    let start = issued();
    let key = signed_in(&before, "tok", start);

    // A new worker reads the row back by its key: the same token is still signed in.
    let after = Presence::default();
    let restart = start + chrono::Duration::days(10);
    after.restore_session(&key, start, restart);
    assert!(matches!(after.use_session("tok", restart), SessionUse::Valid(_)));

    let late = Presence::default();
    late.restore_session(&key, start, start + chrono::Duration::days(31));
    assert_eq!(late.use_session("tok", start + chrono::Duration::days(31)), SessionUse::Invalid);
}

#[test]
fn test_a_viewer_is_present_only_after_a_signed_in_heartbeat() {
    let presence = Presence::default();
    let now = issued();
    let t0 = Instant::now();
    assert!(!presence.viewer_present(t0));
    // A heartbeat without a session records nothing.
    assert_eq!(presence.heartbeat("nobody", t0, now), SessionUse::Invalid);
    assert!(!presence.viewer_present(t0));

    signed_in(&presence, "tok", now);
    assert!(!presence.viewer_present(t0), "signing in is not looking");
    assert!(matches!(presence.heartbeat("tok", t0, now), SessionUse::Valid(_)));
    assert!(presence.viewer_present(t0));
    assert!(presence.viewer_present(t0 + Duration::from_secs(PRESENCE_TTL_SECONDS - 1)));
    assert!(!presence.viewer_present(t0 + Duration::from_secs(PRESENCE_TTL_SECONDS)));
    // One lost heartbeat does not end it.
    assert!(PRESENCE_TTL_SECONDS > 2 * PRESENCE_HEARTBEAT_SECONDS);

    // Signing out ends it at once.
    presence.heartbeat("tok", t0, now);
    presence.sign_out("tok");
    assert!(!presence.viewer_present(t0));
    assert_eq!(presence.use_session("tok", now), SessionUse::Invalid);
}

#[test]
fn test_the_schedule_is_idle_unless_a_viewer_is_present() {
    assert_eq!(cycle_window_seconds(false, 300, 1800), 1800);
    assert_eq!(cycle_window_seconds(true, 300, 1800), 300);
    // An idle window shorter than the short one is read as the short one.
    assert_eq!(cycle_window_seconds(false, 300, 60), 300);
    assert_eq!(cycle_window_seconds(false, 0, 0), 1);

    // Boot: no cycle yet, run now.
    assert_eq!(next_cycle_delay(None, 1800), Duration::ZERO);
    assert_eq!(next_cycle_delay(Some(Duration::from_secs(100)), 1800), Duration::from_secs(1700));
    assert_eq!(next_cycle_delay(Some(Duration::from_secs(1800)), 1800), Duration::ZERO);
    // A viewer arrives 20 minutes into an idle wait: the short window has passed.
    assert_eq!(next_cycle_delay(Some(Duration::from_secs(1200)), 300), Duration::ZERO);
    // A viewer arrives right after a cycle: nothing is read again for the rest of it.
    assert_eq!(next_cycle_delay(Some(Duration::from_secs(40)), 300), Duration::from_secs(260));
}

fn presence_state() -> Arc<AppState> {
    let config: AppConfig =
        serde_yaml::from_str("alchemy_api_keys: [\"YOUR_ALCHEMY_API_KEY\"]\ntracked_wallets: [\"0xF39Fd6e51aad88F6F4ce6aB8827279cffFb92266\"]\n").unwrap();
    assert_eq!(config.sync_window_seconds, 300);
    assert_eq!(config.idle_sync_window_seconds, 1800, "the idle default");
    Arc::new(AppState {
        // No database is ever reached; give up on it quickly so the refused cycle is fast.
        db: sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(Duration::from_millis(200))
            .connect_lazy("postgres://nobody@127.0.0.1:1/none")
            .unwrap(),
        http_client: Client::new(),
        config: Arc::new(config),
        latest_snapshot: Mutex::new(None),
        last_sync_duration_ms: std::sync::atomic::AtomicU64::new(0),
        last_ingest_error: std::sync::Mutex::new(None),
        cycle_gate: CycleGate::default(),
        quote_refresh_at: std::sync::Mutex::new(None),
        exit: ExitState::default(),
        history: HistoryState::default(),
        presence: Presence::default(),
    })
}

#[tokio::test]
async fn test_the_schedule_and_the_age_health_judges_by_follow_the_viewer() {
    let state = presence_state();
    let t0 = Instant::now();
    assert_eq!(state.idle_window_seconds(), 1800);
    assert_eq!(state.config.quiet_full_read_seconds, 86_400, "the default: a quiet chain is read in full once a day");
    // Nobody looking: a tick every 30 minutes, and a snapshot may stand for a day while
    // the cheap evidence says nothing moved.
    assert_eq!(state.cycle_window_seconds(t0), 1800);
    assert_eq!(state.health_window_seconds(t0), 86_400);

    signed_in(&state.presence, "tok", issued());
    state.presence.heartbeat("tok", t0, issued());
    // A viewer: a tick every 5 minutes, and a snapshot older than 30 minutes is read again.
    assert_eq!(state.cycle_window_seconds(t0), 300);
    assert_eq!(state.health_window_seconds(t0), 1800);
    // The viewer leaves: back to idle for both.
    let later = t0 + Duration::from_secs(PRESENCE_TTL_SECONDS);
    assert_eq!(state.cycle_window_seconds(later), 1800);
    assert_eq!(state.health_window_seconds(later), 86_400);
}

#[tokio::test]
async fn test_refresh_and_presence_need_a_wallet_sign_in_over_http() {
    let state = presence_state();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let served = state.clone();
    tokio::spawn(async move { axum::serve(listener, api_router(served)).await.unwrap() });
    let base = format!("http://{addr}");
    let client = Client::new();
    let json_of = |r: reqwest::Response| async move { r.json::<serde_json::Value>().await.unwrap() };

    // Nobody signed in: no refresh, no presence, and the schedule is idle.
    let r = client.post(format!("{base}/v1/ingest")).send().await.unwrap();
    assert_eq!(r.status(), reqwest::StatusCode::UNAUTHORIZED);
    assert_eq!(json_of(r).await["error"].as_str(), Some("SIGN_IN_REQUIRED"));
    let r = client.post(format!("{base}/v1/ingest")).header("Authorization", "Bearer made-up").send().await.unwrap();
    assert_eq!(r.status(), reqwest::StatusCode::UNAUTHORIZED);
    let r = client.post(format!("{base}/v1/presence")).header("Authorization", "Bearer made-up").send().await.unwrap();
    assert_eq!(r.status(), reqwest::StatusCode::UNAUTHORIZED);
    let health = json_of(client.get(format!("{base}/health")).send().await.unwrap()).await;
    assert_eq!(health["viewer_present"].as_bool(), Some(false));
    assert_eq!(health["sync_window_seconds"].as_u64(), Some(86_400));
    assert_eq!(health["quiet_full_read_seconds"].as_u64(), Some(86_400));
    assert!(health["last_quiet_check_at"].is_null());
    assert_eq!(health["idle_sync_window_seconds"].as_u64(), Some(1800));
    assert_eq!(health["active_sync_window_seconds"].as_u64(), Some(300));

    // A wallet that is not tracked gets no message to sign.
    let r = client.post(format!("{base}/v1/session/challenge")).json(&json!({ "address": OTHER_ADDRESS })).send().await.unwrap();
    assert_eq!(r.status(), reqwest::StatusCode::FORBIDDEN);
    assert_eq!(json_of(r).await["error"].as_str(), Some("NOT_A_TRACKED_WALLET"));

    // The tracked wallet signs the message it is given.
    let r = client.post(format!("{base}/v1/session/challenge")).json(&json!({ "address": TEST_ADDRESS })).send().await.unwrap();
    assert_eq!(r.status(), reqwest::StatusCode::OK);
    let challenge = json_of(r).await;
    let nonce = challenge["nonce"].as_str().unwrap().to_string();
    assert_eq!(nonce.len(), 32);
    let message = challenge["message"].as_str().unwrap();
    // Another key's signature over it is refused, and uses the nonce up.
    let r = client
        .post(format!("{base}/v1/session/verify"))
        .json(&json!({ "address": TEST_ADDRESS, "nonce": nonce, "signature": personal_sign(OTHER_KEY, message) }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), reqwest::StatusCode::UNAUTHORIZED);
    assert_eq!(json_of(r).await["error"].as_str(), Some("SIGN_IN_REFUSED"));

    let challenge = json_of(client.post(format!("{base}/v1/session/challenge")).json(&json!({ "address": TEST_ADDRESS })).send().await.unwrap()).await;
    let r = client
        .post(format!("{base}/v1/session/verify"))
        .json(&json!({
            "address": "0xF39Fd6e51aad88F6F4ce6aB8827279cffFb92266",
            "nonce": challenge["nonce"],
            "signature": personal_sign(TEST_KEY, challenge["message"].as_str().unwrap())
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), reqwest::StatusCode::OK);
    let session = json_of(r).await;
    let token = session["token"].as_str().unwrap().to_string();
    assert_eq!(token.len(), 64);
    assert_eq!(session["expires_in_seconds"].as_i64(), Some(30 * 24 * 3600));
    let bearer = format!("Bearer {token}");

    // Signed in but not on screen: still idle.
    assert!(!state.presence.viewer_present(Instant::now()));
    // The heartbeat makes the viewer present and the scheduler's window short.
    let r = client.post(format!("{base}/v1/presence")).header("Authorization", &bearer).send().await.unwrap();
    assert_eq!(r.status(), reqwest::StatusCode::OK);
    let body = json_of(r).await;
    assert_eq!(body["viewer_present"].as_bool(), Some(true));
    assert_eq!(body["sync_window_seconds"].as_u64(), Some(300));
    assert_eq!(state.cycle_window_seconds(Instant::now()), 300);
    let health = json_of(client.get(format!("{base}/health")).send().await.unwrap()).await;
    assert_eq!(health["viewer_present"].as_bool(), Some(true));
    assert_eq!(health["sync_window_seconds"].as_u64(), Some(1800));

    // The refresh now reaches the cycle (this worker has no wallet RPC and no database,
    // so the cycle itself fails: 500, not 401), and the schedule counts from it.
    assert!(state.presence.since_last_cycle(Instant::now()).is_none());
    let r = client.post(format!("{base}/v1/ingest")).header("Authorization", &bearer).send().await.unwrap();
    assert_eq!(r.status(), reqwest::StatusCode::INTERNAL_SERVER_ERROR);
    assert!(state.presence.since_last_cycle(Instant::now()).is_some());

    // A page elsewhere cannot use the endpoints at all (the cross-site guard, #133).
    let r = client.post(format!("{base}/v1/presence")).header("Authorization", &bearer).header("Origin", "https://evil.example").send().await.unwrap();
    assert_eq!(r.status(), reqwest::StatusCode::FORBIDDEN);

    // Signing out ends it.
    let r = client.post(format!("{base}/v1/session/end")).header("Authorization", &bearer).send().await.unwrap();
    assert_eq!(r.status(), reqwest::StatusCode::OK);
    let r = client.post(format!("{base}/v1/presence")).header("Authorization", &bearer).send().await.unwrap();
    assert_eq!(r.status(), reqwest::StatusCode::UNAUTHORIZED);
    assert!(!state.presence.viewer_present(Instant::now()));
}

#[test]
fn test_bearer_token_is_read_from_the_authorization_header() {
    let mut headers = HeaderMap::new();
    assert_eq!(bearer_token(&headers), None);
    headers.insert("authorization", "Bearer abc".parse().unwrap());
    assert_eq!(bearer_token(&headers), Some("abc"));
    headers.insert("authorization", "bearer   abc ".parse().unwrap());
    assert_eq!(bearer_token(&headers), Some("abc"));
    headers.insert("authorization", "Basic abc".parse().unwrap());
    assert_eq!(bearer_token(&headers), None);
    headers.insert("authorization", "Bearer".parse().unwrap());
    assert_eq!(bearer_token(&headers), None);
}
