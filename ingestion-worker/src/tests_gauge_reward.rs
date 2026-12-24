//! #222: AERO paid inside a transaction record-harvest otherwise refuses is booked when the
//! gauge's own event proves it, alone. #218: no row is ever dated by the wall clock.
//!
//! `testdata/harvest/gauge_rewards_2026-12.json` holds the wallet's real receipts, with each
//! transaction's value and block time. A receipt a test alters is made by `altered(...)`.
use super::*;
use serde_json::{json, Value};

const WALLET: &str = "0xeE114cC97eC5adeB34bA5645e315B497D8487a45";
const FIXTURE: &str = include_str!("../testdata/harvest/gauge_rewards_2026-12.json");
const BASIC_GAUGE: &str = "0xc82782ee66d82c4d19db0429652091a085083526";
const CL_GAUGE: &str = "0x3bf70c880adc8370917994ab0df68e763b7a60fd";

/// The eight transactions of #222: hash, the AERO in raw units, the refusal of the rest.
const PROVEN: [(&str, u128, &str); 8] = [
    ("0xd943595402aaa90ee31832b307984a60b7ce6003d96dd62425294d2277a1af75", 1597185512980669779, "PRINCIPAL_NOT_SEPARABLE"),
    ("0x3523b7d8ca82ad4f80d75f3716fc4817716a716e42ab70fe1f2bfa9c8a0fb137", 870617128177908435, "PRINCIPAL_NOT_SEPARABLE"),
    ("0x048b5120f8e20b49f9de84a308292fac448ae69774c365c3958533487cad7479", 232725246044984013, "PRINCIPAL_NOT_SEPARABLE"),
    ("0x273556a5c57ef5e1ba2571349128b61f77e913c3e2b9ee5091debf8e295dd415", 2300881789222782621, "PRINCIPAL_NOT_SEPARABLE"),
    ("0x3145a6d254478e6e6dae76bf66c00a87739879cac79a522c02346c2e7cc40e2d", 514032379542428419, "PRINCIPAL_NOT_SEPARABLE"),
    ("0xac295320f3bd065ed7fbe138b9d5fad3b8d98f586161be073676b3fda61bda3f", 1588801175324513644, "PRINCIPAL_NOT_SEPARABLE"),
    ("0x949521f56edd52cb0017b227540d25b2fcad98af4fc3efae678a1c927d249168", 6567125191719233, "NOT_A_CLAIM"),
    ("0xffb5af2dceebbd5429d5a33410b1918b5dbd289be97e68ceb9e0e9f7c5a5573e", 8568902952571340, "NOT_A_CLAIM"),
];

fn cases() -> Vec<Value> {
    serde_json::from_str::<Value>(FIXTURE).expect("fixture parses")["cases"].as_array().unwrap().clone()
}

fn case(hash: &str) -> Value {
    cases().into_iter().find(|c| c["tx_hash"] == hash).unwrap_or_else(|| panic!("no case {hash}"))
}

fn of_kind(kind: &str) -> Vec<Value> {
    cases().into_iter().filter(|c| c["kind"] == kind).collect()
}

/// An ALTERED copy of a real case.
fn altered(hash: &str, change: impl Fn(&mut Value)) -> Value {
    let mut c = case(hash);
    change(&mut c);
    c
}

fn gauges() -> Vec<(String, GaugeKind)> {
    known_gauges(&[], None)
}

fn log_index(c: &Value, topic: &str) -> usize {
    c["receipt"]["logs"].as_array().unwrap().iter().position(|l| l["topics"][0] == topic).expect("the log is there")
}

/// The AERO mint to the wallet.
fn mint_index(c: &Value) -> usize {
    let wallet = WALLET.trim_start_matches("0x").to_lowercase();
    c["receipt"]["logs"]
        .as_array()
        .unwrap()
        .iter()
        .position(|l| {
            l["address"].as_str().unwrap().eq_ignore_ascii_case(AERO_BASE)
                && l["topics"][0] == TRANSFER_EVENT_TOPIC
                && l["topics"][2].as_str().unwrap().ends_with(&wallet)
        })
        .expect("the mint is there")
}

/// A local JSON-RPC endpoint that answers for one transaction. Everything else (prices,
/// positions) answers with an error, so nothing depends on it silently.
async fn serve(c: Value) -> String {
    let handler = move |Json(req): Json<Value>| {
        let c = c.clone();
        async move {
            let result = match req["method"].as_str().unwrap_or("") {
                "eth_getTransactionReceipt" => c["receipt"].clone(),
                "eth_getTransactionByHash" => json!({ "value": c["value"] }),
                "eth_getBlockByNumber" if c["block_timestamp"].is_string() => json!({ "timestamp": c["block_timestamp"] }),
                "eth_getBlockByNumber" => Value::Null,
                _ => return Json(json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -32601, "message": "not served" } })),
            };
            Json(json!({ "jsonrpc": "2.0", "id": 1, "result": result }))
        }
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, axum::Router::new().route("/", axum::routing::post(handler))).await.unwrap() });
    url
}

async fn verify(c: Value) -> std::result::Result<VerifiedHarvest, HarvestRefusal> {
    let hash = c["tx_hash"].as_str().unwrap().to_string();
    let url = serve(c).await;
    verify_harvest(&Client::new(), &url, WALLET, &hash, &gauges()).await
}

async fn refused(c: Value) -> (StatusCode, String, String) {
    let (status, body) = verify(c).await.expect_err("nothing may be recorded");
    (status, body["error"].as_str().unwrap().to_string(), body["detail"].as_str().unwrap().to_string())
}

// ---------------------------------------------------------------- the eight transactions

#[tokio::test]
async fn test_the_eight_real_transactions_book_exactly_the_aero() {
    let mut total = 0u128;
    for (hash, aero, code) in PROVEN {
        let c = case(hash);
        let v = verify(c.clone()).await.unwrap_or_else(|e| panic!("{hash}: {e:?}"));
        assert_eq!(v.transfers.len(), 1, "{hash}");
        let row = &v.transfers[0];
        assert_eq!((row.token_symbol.as_str(), row.amount_raw.as_str()), ("AERO", aero.to_string().as_str()), "{hash}");
        assert_eq!(row.recipient, WALLET);
        assert!(v.principal_excluded.is_empty());
        let block_time = u64::from_str_radix(c["block_timestamp"].as_str().unwrap().trim_start_matches("0x"), 16).unwrap();
        assert_eq!(v.confirmed_at.timestamp(), block_time as i64, "{hash} is dated by its block");
        let left = v.left_out.expect("the other legs are stated");
        assert_eq!(left.code, code, "{hash}");
        assert!(left.legs.iter().all(|l| l.token_symbol.as_deref() != Some("AERO")), "{hash}: {:?}", left.legs);
        assert!(left.statement.contains(&row.amount_human) && left.statement.contains(&left.reason), "{}", left.statement);
        total += aero;
    }
    assert_eq!(format_units(total, 18), "7.119379259437577484");
}

#[tokio::test]
async fn test_a_withdrawal_names_the_returned_principal_it_left_out() {
    let left = verify(case(PROVEN[0].0)).await.unwrap().left_out.unwrap();
    assert_eq!(left.proven_by, vec![BASIC_GAUGE.to_string()]);
    let legs: Vec<_> = left.legs.iter().map(|l| (l.direction, l.token_symbol.as_deref().unwrap(), l.amount_human.as_deref().unwrap())).collect();
    assert_eq!(legs, vec![("received", "USDC", "148.509285"), ("received", "NOCK", "11133.7897727847491829")]);
}

#[tokio::test]
async fn test_a_bet_top_up_names_the_eth_and_nock_it_paid() {
    let left = verify(case(PROVEN[6].0)).await.unwrap().left_out.unwrap();
    assert_eq!(left.proven_by, vec![CL_GAUGE.to_string()]);
    let legs: Vec<_> = left.legs.iter().map(|l| (l.direction, l.token_symbol.as_deref().unwrap(), l.amount_human.as_deref().unwrap())).collect();
    assert_eq!(legs, vec![("paid", "NOCK", "1500.2551555072402961"), ("paid", "ETH", "0.01134")]);
}

// ---------------------------------------------------------------- still refused

#[tokio::test]
async fn test_real_transactions_without_a_gauge_reward_are_refused_as_before() {
    // The v4 withdrawal in this fixture is split since the second half of #222:
    // tests_v4_withdrawal.rs.
    for (kind, code) in [("aero_sale", "NOT_A_CLAIM"), ("bet_mint", "NOT_A_CLAIM")] {
        for c in of_kind(kind) {
            // The refusal is word for word the one the checks gave before #222.
            let value = u128::from_str_radix(c["value"].as_str().unwrap().trim_start_matches("0x"), 16).unwrap();
            let before = scan_liquidity_decreases(&c["receipt"]).err().or_else(|| check_is_claim(&c["receipt"], value, WALLET).err()).expect("refused before");
            let (status, error, detail) = refused(c).await;
            assert_eq!((status, error.as_str()), (StatusCode::UNPROCESSABLE_ENTITY, code), "{kind}");
            assert_eq!(detail, format!("{}; nothing recorded", before.detail), "{kind}");
        }
    }
    // The operator's NOCK buy on the Aero basic pool.
    let buy: Value = serde_json::from_str(include_str!("../testdata/harvest/aero_basic_nock_buy_receipt.json")).unwrap();
    let (_, error, detail) = refused(json!({ "tx_hash": buy["transactionHash"], "value": "0x0", "block_timestamp": "0x1", "receipt": buy })).await;
    assert_eq!(error, "NOT_A_CLAIM");
    assert!(detail.ends_with("; nothing recorded"), "{detail}");
}

#[tokio::test]
async fn test_another_wallets_claim_is_refused() {
    // The real claim of another account on the same basic gauge (tests_aero_rewards.rs).
    let claim = super::tests_aero_rewards::real_claim_receipt();
    assert_eq!(prove_aero_reward(&claim, WALLET, &gauges()), Ok(None));
    let (_, error, _) = refused(json!({ "tx_hash": claim["transactionHash"], "value": "0x0", "block_timestamp": "0x1", "receipt": claim })).await;
    assert_eq!(error, "NO_TRACKED_TRANSFERS");
}

#[tokio::test]
async fn test_a_transaction_the_wallet_did_not_send_proves_nothing() {
    let c = altered(PROVEN[0].0, |c| c["receipt"]["from"] = json!("0x7c12cd5b7db841f7ba9b3fd1b7a6d02c1304386d"));
    let (_, error, detail) = refused(c).await;
    assert_eq!(error, "PRINCIPAL_NOT_SEPARABLE");
    assert!(detail.contains("did not send"), "{detail}");
}

#[tokio::test]
async fn test_an_event_from_an_unknown_contract_proves_nothing() {
    let fake = "0x00000000000000000000000000000000deadbeef";
    let c = altered(PROVEN[0].0, |c| {
        let i = log_index(c, BASIC_EMISSIONS_CLAIMED_TOPIC);
        c["receipt"]["logs"][i]["address"] = json!(fake);
    });
    let (_, error, detail) = refused(c).await;
    assert_eq!(error, "PRINCIPAL_NOT_SEPARABLE");
    assert!(detail.contains(fake) && detail.contains("not a gauge NockNock knows"), "{detail}");

    // A spoofed event added beside no mint at all: the original refusal, unchanged.
    let sale = of_kind("aero_sale")[0]["tx_hash"].as_str().unwrap().to_string();
    let real = case(PROVEN[0].0)["receipt"]["logs"][log_index(&case(PROVEN[0].0), BASIC_EMISSIONS_CLAIMED_TOPIC)].clone();
    let c = altered(&sale, |c| {
        let mut spoof = real.clone();
        spoof["address"] = json!(fake);
        c["receipt"]["logs"].as_array_mut().unwrap().push(spoof);
    });
    assert_eq!(refused(c).await.1, "NOT_A_CLAIM");

    // A known gauge's address with the other kind's event is not that gauge's event.
    let c = case(PROVEN[0].0);
    assert!(prove_aero_reward(&c["receipt"], WALLET, &[(BASIC_GAUGE.to_string(), GaugeKind::Cl)]).is_err());
}

#[tokio::test]
async fn test_an_event_that_disagrees_with_the_mint_is_refused() {
    let one_more = |data: &Value| json!(format!("0x{:064x}", u128::from_str_radix(data.as_str().unwrap().trim_start_matches("0x"), 16).unwrap() + 1));
    for (hash, topic) in [(PROVEN[0].0, BASIC_EMISSIONS_CLAIMED_TOPIC), (PROVEN[6].0, CL_EMISSIONS_CLAIMED_TOPIC)] {
        let (_, _, detail) = refused(altered(hash, |c| {
            let i = log_index(c, topic);
            c["receipt"]["logs"][i]["data"] = one_more(&c["receipt"]["logs"][i]["data"]);
        }))
        .await;
        assert!(detail.contains("they must be equal"), "{detail}");
        // The mint missing, or paid by someone who is not the zero address.
        let missing = altered(hash, |c| {
            let i = mint_index(c);
            c["receipt"]["logs"].as_array_mut().unwrap().remove(i);
        });
        assert!(refused(missing).await.2.contains("they must be equal"));
        let not_minted = altered(hash, |c| {
            let i = mint_index(c);
            c["receipt"]["logs"][i]["topics"][1] = json!(format!("0x000000000000000000000000{}", &CL_GAUGE[2..]));
        });
        assert!(refused(not_minted).await.2.contains("they must be equal"));
        // The mint of another token.
        let other_token = altered(hash, |c| {
            let i = mint_index(c);
            c["receipt"]["logs"][i]["address"] = json!("0x6cdda0e730744dc6ff67654b35350adad05ecee7");
        });
        assert!(refused(other_token).await.2.contains("they must be equal"));
        // An event that cannot be read, or that names a second account.
        let unreadable = altered(hash, |c| {
            let i = log_index(c, topic);
            c["receipt"]["logs"][i]["data"] = json!("0x");
        });
        assert!(refused(unreadable).await.2.contains("could not be read"));
        let two_accounts = altered(hash, |c| {
            let i = log_index(c, topic);
            c["receipt"]["logs"][i]["topics"][1] = json!("0x0000000000000000000000007c12cd5b7db841f7ba9b3fd1b7a6d02c1304386d");
        });
        assert!(refused(two_accounts).await.2.contains("another account"));
    }
}

#[tokio::test]
async fn test_two_claims_in_one_transaction_are_summed_and_bought_aero_is_left_out() {
    // ALTERED: the event and the mint are doubled, and AERO also arrives from a pool.
    let c = altered(PROVEN[6].0, |c| {
        let (e, m) = (log_index(c, CL_EMISSIONS_CLAIMED_TOPIC), mint_index(c));
        let logs = c["receipt"]["logs"].as_array_mut().unwrap();
        let (event, mint) = (logs[e].clone(), logs[m].clone());
        let mut bought = mint.clone();
        bought["topics"][1] = json!(format!("0x000000000000000000000000{}", &DEFAULT_AERO_PRICE_POOL[2..]));
        logs.extend([event, mint, bought]);
    });
    let v = verify(c).await.unwrap();
    assert_eq!(v.transfers[0].amount_raw, (2 * PROVEN[6].1).to_string());
    let left = v.left_out.unwrap();
    let aero: Vec<_> = left.legs.iter().filter(|l| l.token_symbol.as_deref() == Some("AERO")).collect();
    assert_eq!(aero.len(), 1);
    assert_eq!((aero[0].direction, aero[0].amount_raw.clone()), ("received", PROVEN[6].1.to_string()));
}

// ---------------------------------------------------------------- which gauges are known

#[test]
fn test_the_claim_topics_are_the_hashes_of_their_signatures() {
    use sha3::{Digest, Keccak256};
    let topic = |s: &str| format!("0x{}", hex::encode(Keccak256::digest(s.as_bytes())));
    assert_eq!(topic("EmissionsClaimed(address,uint256,address,uint256)"), CL_EMISSIONS_CLAIMED_TOPIC);
    assert_eq!(topic("EmissionsClaimed(address,address,uint256)"), BASIC_EMISSIONS_CLAIMED_TOPIC);
}

#[test]
fn test_a_gauge_stays_known_after_its_position_is_gone() {
    // No configured position and no snapshot: the recorded gauges are enough.
    for (hash, aero, _) in PROVEN {
        let p = prove_aero_reward(&case(hash)["receipt"], WALLET, &known_gauges(&[], None)).unwrap().unwrap();
        assert_eq!(p.amount_raw, aero);
    }
    for g in VERIFIED_BASIC_CLAIM_GAUGES {
        assert!(RECORDED_GAUGES.contains(&(g, GaugeKind::Basic)));
    }
    for g in VERIFIED_CL_CLAIM_GAUGES {
        assert!(RECORDED_GAUGES.contains(&(g, GaugeKind::Cl)));
    }
}

#[test]
fn test_a_configured_gauge_is_known_with_its_own_kind() {
    let other = "0x4CBB6188C6101CACD4EB1126CC14882BD93DC3DB";
    let known = known_gauges(&[super::tests_aero_rewards::basic_config(Some(other))], None);
    assert_eq!(known.len(), RECORDED_GAUGES.len() + 1);
    assert!(known.contains(&(other.to_lowercase(), GaugeKind::Basic)));
    // A recorded gauge that is also configured is listed once.
    assert_eq!(known_gauges(&[super::tests_aero_rewards::basic_config(Some(BASIC_GAUGE))], None).len(), RECORDED_GAUGES.len());
}

#[test]
fn test_a_gauge_the_latest_cycle_read_is_known() {
    let live: Value = serde_json::from_str(include_str!("../testdata/bets/live_v3_bet_2026-12-19.json")).unwrap();
    let mut data = crate::tests_bets::live_data();
    data.positions = serde_json::from_value(live["positions"].clone()).expect("the recorded bets are positions");
    let other = "0xf33a96b5932d9e9b9a0eda447abd8c9d48d2e0c8";
    let p = data.positions.iter_mut().find(|p| p.protocol == AERO_CL_PROTOCOL && p.collectible_reward.is_some()).expect("a staked CL position");
    p.collectible_reward.as_mut().unwrap().gauge = Some(other.to_string()); // ALTERED
    assert!(known_gauges(&[], Some(&data)).contains(&(other.to_string(), GaugeKind::Cl)));
}

// ---------------------------------------------------------------- accepted cases, unchanged

#[tokio::test]
async fn test_a_plain_claim_is_recorded_as_before() {
    let accepted = of_kind("accepted");
    assert_eq!(accepted.len(), 2);
    for c in accepted {
        let v = verify(c.clone()).await.unwrap();
        assert_eq!(v.transfers, merge_harvest_transfers(parse_harvest_transfers(&c["receipt"], WALLET)).unwrap());
        assert_eq!(v.left_out, None);
        // The answers keep their bytes: no new key.
        assert_eq!(
            recorded_answer(vec![], 0, vec![], principal_json(&v.principal_excluded, v.principal_evidence.as_ref()), v.left_out.as_ref()).to_string(),
            r#"{"already_present":0,"priced":[],"principal_excluded":[],"recorded":[]}"#
        );
        assert_eq!(
            already_recorded_answer(1, json!([]), None).to_string(),
            r#"{"detail":"All transfers from this transaction are already in the ledger","error":"ALREADY_RECORDED","skipped":1}"#
        );
    }
}

// ---------------------------------------------------------------- one transaction, one key

#[tokio::test]
async fn test_every_spelling_of_a_hash_is_one_ledger_key() {
    // One claim accepted whole and one booked for its proven AERO only.
    for c in [of_kind("accepted")[0].clone(), case(PROVEN[0].0)] {
        let hash = c["tx_hash"].as_str().unwrap().to_string();
        let as_stored = verify(c.clone()).await.unwrap();
        assert_eq!(as_stored.tx_hash, hash, "the normal form is kept as it is");
        for spelling in spellings(&hash) {
            assert!(is_valid_tx_hash(&spelling), "{spelling} reaches the ledger");
            let url = serve(c.clone()).await;
            let v = verify_harvest(&Client::new(), &url, WALLET, &spelling, &gauges()).await.unwrap();
            assert_eq!(v, as_stored, "{spelling}");
        }
    }
}

// ---------------------------------------------------------------- #218: the row's date

#[tokio::test]
async fn test_no_block_time_means_no_row() {
    let plain = of_kind("accepted")[0]["tx_hash"].as_str().unwrap().to_string();
    for hash in [plain.as_str(), PROVEN[0].0, PROVEN[6].0] {
        let (status, error, detail) = refused(altered(hash, |c| c["block_timestamp"] = Value::Null)).await;
        assert_eq!((status, error.as_str()), (StatusCode::SERVICE_UNAVAILABLE, "RPC_UNAVAILABLE"), "{hash}");
        assert!(detail.contains("not recorded"), "{detail}");
        for block in [Value::Null, json!("0x0")] {
            let (status, error, detail) = refused(altered(hash, |c| c["receipt"]["blockNumber"] = block.clone())).await;
            assert_eq!((status, error.as_str()), (StatusCode::SERVICE_UNAVAILABLE, "RPC_UNAVAILABLE"), "{hash}");
            assert!(detail.contains("no block number"), "{detail}");
        }
    }
}

// ---------------------------------------------------------------- the key leaves room for the rest

#[test]
fn test_the_ledgers_key_leaves_room_for_the_left_out_legs() {
    // The ledger's key is (tx_hash, token_address) and an insert never changes a row.
    assert!(INSERT_HARVEST_SQL.contains("ON CONFLICT (tx_hash, token_address) DO NOTHING"));
    assert!(include_str!("../migrations/20261012000002_create_harvest_events_table.up.sql").contains("UNIQUE (tx_hash, token_address)"));
    for (hash, ..) in PROVEN {
        let c = case(hash);
        let aero = prove_aero_reward(&c["receipt"], WALLET, &gauges()).unwrap().unwrap().row;
        // What a whole-transaction record would insert: the same AERO row, so it conflicts
        // and is left alone, and every other row under a key of its own.
        let all = merge_harvest_transfers(parse_harvest_transfers(&c["receipt"], WALLET)).unwrap();
        assert_eq!(all.iter().filter(|r| r.token_address == aero.token_address).collect::<Vec<_>>(), vec![&aero], "{hash}");
        assert!(all.iter().filter(|r| !r.token_address.eq_ignore_ascii_case(&aero.token_address)).all(|r| r.token_symbol != "AERO"));
    }
}

#[test]
fn test_a_repeat_does_not_claim_that_every_transfer_is_in_the_ledger() {
    let c = case(PROVEN[0].0);
    let proven = prove_aero_reward(&c["receipt"], WALLET, &gauges()).unwrap().unwrap();
    let refusal = scan_liquidity_decreases(&c["receipt"]).unwrap_err();
    let left = left_out_of(&c["receipt"], WALLET, 0, &refusal, &proven).unwrap();
    let answer = already_recorded_answer(1, json!([]), Some(&left));
    assert_eq!(answer["error"], "ALREADY_RECORDED");
    assert!(!answer["detail"].as_str().unwrap().contains("All transfers"));
    assert_eq!(answer["left_out"]["code"], "PRINCIPAL_NOT_SEPARABLE");
}

/// Other ways to write a hash that `is_valid_tx_hash` accepts. A node answers the ones with
/// 0x with the same receipt whatever the letter case.
fn spellings(hash: &str) -> Vec<String> {
    let digits = hash.trim_start_matches("0x");
    vec![digits.to_string(), digits.to_uppercase(), format!("0x{}", digits.to_uppercase()), format!("0x0x{digits}")]
}

/// The worker's state over the scratch database, with every migration applied and no snapshot.
pub(super) async fn scratch_state() -> AppState {
    let url = std::env::var("NOCKNOCK_SCRATCH_DATABASE_URL").expect("NOCKNOCK_SCRATCH_DATABASE_URL is set");
    let db = PgPool::connect(&url).await.expect("scratch database reachable");
    let name: String = sqlx::query("SELECT current_database() AS n").fetch_one(&db).await.unwrap().get("n");
    assert!(name.ends_with("_scratch"), "refusing to run against database {name:?}: its name must end in _scratch");
    sqlx::migrate!("./migrations").run(&db).await.expect("every migration applies");
    AppState {
        db,
        http_client: Client::new(),
        config: Arc::new(serde_yaml::from_str("alchemy_api_keys: [\"YOUR_ALCHEMY_API_KEY\"]\n").unwrap()),
        latest_snapshot: Mutex::new(None),
        last_sync_duration_ms: std::sync::atomic::AtomicU64::new(0),
        last_ingest_error: std::sync::Mutex::new(None),
        cycle_gate: CycleGate::default(),
        quote_refresh_at: std::sync::Mutex::new(None),
        exit: ExitState::default(),
        history: HistoryState::default(),
        presence: Presence::default(),
    }
}

// The whole route against a real table: `NOCKNOCK_SCRATCH_DATABASE_URL=postgres://…_scratch
// cargo test scratch_database -- --ignored --test-threads=1`.
#[tokio::test]
#[ignore = "needs NOCKNOCK_SCRATCH_DATABASE_URL (a scratch PostgreSQL; the migrations are applied to it)"]
async fn test_harvest_recording_against_a_scratch_database() {
    let state = scratch_state().await;
    let db = state.db.clone();
    let hash = PROVEN[0].0;
    let clean = || sqlx::query("DELETE FROM harvest_events WHERE tx_hash = $1").bind(hash).execute(&db);
    clean().await.unwrap();
    let rows = || async {
        sqlx::query("SELECT token_symbol, amount_raw, confirmed_at, recorded_at FROM harvest_events WHERE tx_hash = $1 ORDER BY id")
            .bind(hash)
            .fetch_all(&db)
            .await
            .unwrap()
            .iter()
            .map(|r| (r.get::<String, _>("token_symbol"), r.get::<String, _>("amount_raw"), r.get::<DateTime<Utc>, _>("confirmed_at"), r.get::<DateTime<Utc>, _>("recorded_at")))
            .collect::<Vec<_>>()
    };
    let post_as = |spelling: String, c: Value| {
        let state = &state;
        async move {
            let req = RecordHarvestRequest { platform: "aerodrome".to_string(), tx_hash: spelling };
            let resp = record_harvest_from(state, &serve(c).await, WALLET, &req).await;
            let status = resp.status();
            let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20).await.unwrap();
            (status, serde_json::from_slice::<Value>(&bytes).unwrap())
        }
    };
    let post = |c: Value| post_as(hash.to_string(), c);
    let all_rows = || async { sqlx::query("SELECT COUNT(*) AS n FROM harvest_events").fetch_one(&db).await.unwrap().get::<i64, _>("n") };

    // #218: no block time, no row.
    let (status, body) = post(altered(hash, |c| c["block_timestamp"] = Value::Null)).await;
    assert_eq!((status, body["error"].as_str()), (StatusCode::SERVICE_UNAVAILABLE, Some("RPC_UNAVAILABLE")));
    assert!(rows().await.is_empty());

    // The proven AERO, alone, at its block's time.
    let (status, body) = post(case(hash)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["recorded"].as_array().unwrap().len(), 1);
    assert_eq!(body["left_out"]["legs"].as_array().unwrap().len(), 2);
    let first = rows().await;
    assert_eq!(first.len(), 1);
    assert_eq!((first[0].0.as_str(), first[0].1.clone()), ("AERO", PROVEN[0].1.to_string()));
    assert_eq!(first[0].2.to_rfc3339(), body["recorded"][0]["confirmed_at"].as_str().unwrap());

    // Again: nothing changes, and the answer still says what is missing.
    let (status, body) = post(case(hash)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(body["left_out"].is_object());
    assert_eq!(rows().await, first);

    // The same transaction in another spelling is the same row, not a second income.
    let count = all_rows().await;
    for spelling in spellings(hash) {
        let (status, body) = post_as(spelling.clone(), case(hash)).await;
        assert_eq!((status, body["error"].as_str()), (StatusCode::CONFLICT, Some("ALREADY_RECORDED")), "{spelling}");
        assert_eq!(all_rows().await, count, "{spelling}");
    }
    assert_eq!(rows().await, first);
    // Recorded first in another spelling, it is stored and answered in the one form.
    clean().await.unwrap();
    let (status, body) = post_as(spellings(hash)[0].clone(), case(hash)).await;
    assert_eq!((status, body["recorded"][0]["tx_hash"].as_str()), (StatusCode::OK, Some(hash)));
    assert_eq!((rows().await.len(), all_rows().await), (1, count));
    let first = rows().await;

    // No route records the other legs. Inserted by the ledger's own
    // statement, they are added and the AERO row stays.
    let all = merge_harvest_transfers(parse_harvest_transfers(&case(hash)["receipt"], WALLET)).unwrap();
    let mut added = Vec::new();
    for t in &all {
        let r = sqlx::query(INSERT_HARVEST_SQL)
            .bind("aerodrome")
            .bind(hash)
            .bind(&t.token_address)
            .bind(&t.token_symbol)
            .bind(&t.from_address)
            .bind(&t.recipient)
            .bind(&t.amount_raw)
            .bind(&t.amount_human)
            .bind(t.decimals)
            .bind(None::<String>)
            .bind(63630045i64)
            .bind(first[0].2)
            .bind(None::<String>)
            .bind(None::<String>)
            .execute(&db)
            .await
            .unwrap();
        added.push((t.token_symbol.as_str(), r.rows_affected()));
    }
    assert_eq!(added, vec![("AERO", 0), ("USDC", 1), ("NOCK", 1)]);
    let after = rows().await;
    assert_eq!(after.len(), 3);
    assert_eq!(after[0], first[0]);
    clean().await.unwrap();
}
