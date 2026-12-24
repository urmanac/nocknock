//! #229: the fees a Uniswap v4 deposit into an open range nets into its payment.
//!
//! `testdata/harvest/v4_topups_2026-12.json` holds the two such deposits the wallet made after
//! block 61,068,415: the node's own answers for the pool's logs and the StateView's answers just
//! before each; their receipts are in `testdata/records/`. A receipt or an answer a test changes
//! is made by `altered(...)`.
use super::tests_v4_withdrawal::{fees_by_growth, hex_of, state_words, topic_of};
use super::*;
use crate::mint_math::{amounts_for_liquidity, sqrt_ratio_at_tick, Big};
use crate::records::*;
use crate::records_range::*;
use serde_json::{json, Value};

const WALLET: &str = "0xeE114cC97eC5adeB34bA5645e315B497D8487a45";
const SOMEONE: &str = "0x7c12cd5b7db841f7ba9b3fd1b7a6d02c1304386d";
/// (hash, block, cost, fees) of the deposits into the open range #3163450, raw units.
type TopUp = (&'static str, i64, (i128, i128), (i128, i128));
const FIRST: &str = "0xfabebe9cdc01baef3af816a8ebb32704da6959c05367fc162cd0ab7253fceef3";
const SECOND: &str = "0xfb5b07932e5b22b4f79407f5ea914e985c72b9cb37efba639ef6eec37f65e06f";
const TOPUPS: [TopUp; 2] = [
    (FIRST, 62_215_393, (12_806_146, 9_179_999_956_467_636_088), (437_610, 270_523_560_965_346_550)),
    (SECOND, 62_568_378, (16_085_956, 11_359_999_388_338_900_668), (70_352, 24_447_450_298_401_961)),
];
const POSITION: &str = "uniswap-v4:base:3163450";
const RECORD: &str = include_str!("../../docs/kb/reconciliation-2026-12-23-harvest-ledger.md");

fn receipt_file(path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("{}/testdata/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()
}

fn case(hash: &str) -> Value {
    let fixture: Value = serde_json::from_str(include_str!("../testdata/harvest/v4_topups_2026-12.json")).unwrap();
    assert_eq!(fixture["cases"].as_array().unwrap().len(), TOPUPS.len());
    let mut c = fixture["cases"].as_array().unwrap().iter().find(|c| c["tx_hash"] == hash).unwrap().clone();
    c["receipt"] = receipt_file(c["receipt_file"].as_str().unwrap());
    c
}

/// An ALTERED copy of a real case.
fn altered(hash: &str, change: impl Fn(&mut Value)) -> Value {
    let mut c = case(hash);
    change(&mut c);
    c
}

fn logs_mut(c: &mut Value) -> &mut Vec<Value> {
    c["receipt"]["logs"].as_array_mut().unwrap()
}

fn modify_mut(c: &mut Value) -> &mut Value {
    logs_mut(c).iter_mut().find(|l| is_modify(l)).unwrap()
}

/// The receipt's transfer of `token`, wallet to pool.
fn transfer_mut<'a>(c: &'a mut Value, token: &str) -> &'a mut Value {
    logs_mut(c).iter_mut().find(|l| log_address(l) == token && l["topics"][0] == TRANSFER_EVENT_TOPIC).unwrap()
}

fn pool_logs_mut(c: &mut Value) -> &mut Vec<Value> {
    c["pool_logs"]["answer"]["result"].as_array_mut().unwrap()
}

/// The recorded swap that prices the deposit: the last one before it.
fn swap_index(c: &Value) -> usize {
    c["pool_logs"]["answer"]["result"].as_array().unwrap().iter().rposition(|l| !is_modify(l)).unwrap()
}

fn word(v: i128) -> Value {
    json!(format!("0x{v:064x}"))
}

/// Move `raw` of `token` between the wallet and the pool: paid when positive, received when
/// negative, no transfer at all for zero.
fn set_paid(c: &mut Value, token: &str, raw: i128) {
    if raw == 0 {
        logs_mut(c).retain(|l| log_address(l) != token);
        return;
    }
    let t = transfer_mut(c, token);
    t["data"] = word(raw.abs());
    let (from, to) = if raw > 0 { (WALLET, V4_POOL_MANAGER_BASE) } else { (V4_POOL_MANAGER_BASE, WALLET) };
    t["topics"][1] = topic_of(from);
    t["topics"][2] = topic_of(to);
}

/// Put the pool at `tick` exactly, in the swap that prices the deposit.
fn set_price(c: &mut Value, tick: i32) {
    let i = swap_index(c);
    let data = pool_logs_mut(c)[i]["data"].as_str().unwrap().to_string();
    let price = sqrt_ratio_at_tick(tick).unwrap().to_u128().unwrap();
    pool_logs_mut(c)[i]["data"] = json!(format!("{}{price:064x}{}{tick:064x}{}", &data[..2 + 128], &data[2 + 192..2 + 256], &data[2 + 320..]));
}

fn modify_of(c: &Value) -> Modify {
    logs_of(&c["receipt"]).iter().find(|l| is_modify(l)).and_then(read_modify).unwrap().unwrap()
}

fn cost_at(tick: i32, m: &Modify) -> (i128, i128) {
    let (a0, a1) = amounts_for_liquidity(tick, &sqrt_ratio_at_tick(tick).unwrap(), m.lower, m.upper, &Big::from_u128(m.delta.unsigned_abs())).unwrap();
    (a0.to_u128().unwrap() as i128, a1.to_u128().unwrap() as i128)
}

type Asked = Arc<std::sync::Mutex<Vec<Value>>>;

/// A local JSON-RPC endpoint for one case. It answers exactly the requests that were recorded;
/// anything else is an error, so nothing depends on it silently.
async fn serve(c: Value) -> (String, Asked) {
    let asked: Asked = Default::default();
    let seen = asked.clone();
    let handler = move |Json(req): Json<Value>| {
        let (c, seen) = (c.clone(), seen.clone());
        async move {
            seen.lock().unwrap().push(req.clone());
            let not_served = || Json(json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -32601, "message": "not served" } }));
            let result = match req["method"].as_str().unwrap_or("") {
                "eth_getTransactionReceipt" => c["receipt"].clone(),
                "eth_getTransactionByHash" => json!({ "value": c["value"] }),
                "eth_getBlockByNumber" if c["block_timestamp"].is_string() => json!({ "timestamp": c["block_timestamp"] }),
                "eth_getBlockByNumber" => Value::Null,
                "eth_getLogs" => {
                    let (f, recorded) = (&req["params"][0], &c["pool_logs"]);
                    let same = f["fromBlock"] == recorded["fromBlock"] && f["toBlock"] == recorded["toBlock"];
                    return if same { Json(recorded["answer"].clone()) } else { not_served() };
                }
                "eth_call" => {
                    let recorded = &c["state_before"];
                    let (to, data) = (req["params"][0]["to"].as_str().unwrap(), req["params"][0]["data"].as_str().unwrap());
                    if to != UNISWAP_V4_STATE_VIEW_BASE || req["params"][1] != recorded["block"] {
                        return not_served();
                    }
                    let answer = match &data[..10] {
                        V4_STATE_VIEW_GET_POSITION_INFO => &recorded["getPositionInfo"],
                        V4_STATE_VIEW_GET_FEE_GROWTH_INSIDE => &recorded["getFeeGrowthInside"],
                        _ => return not_served(),
                    };
                    if answer.get("error").is_some() {
                        return Json(answer.clone());
                    }
                    answer.clone()
                }
                _ => return not_served(),
            };
            Json(json!({ "jsonrpc": "2.0", "id": 1, "result": result }))
        }
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, axum::Router::new().route("/", axum::routing::post(handler))).await.unwrap() });
    (url, asked)
}

async fn verify_with(c: Value) -> (std::result::Result<VerifiedHarvest, HarvestRefusal>, Vec<Value>) {
    let hash = c["receipt"]["transactionHash"].as_str().unwrap().to_string();
    let (url, asked) = serve(c).await;
    let v = verify_harvest(&Client::new(), &url, WALLET, &hash, &known_gauges(&[], None)).await;
    let asked = asked.lock().unwrap().clone();
    (v, asked)
}

async fn verify(c: Value) -> std::result::Result<VerifiedHarvest, HarvestRefusal> {
    verify_with(c).await.0
}

async fn refused(c: Value) -> (u16, String, String) {
    let (status, body) = verify(c).await.expect_err("nothing may be recorded");
    (status.as_u16(), body["error"].as_str().unwrap().to_string(), body["detail"].as_str().unwrap().to_string())
}

/// Refused as not separable, with `why` in the detail and nothing recorded.
async fn not_separable(c: Value, why: &str) {
    let (status, error, detail) = refused(c).await;
    assert_eq!((status, error.as_str()), (422, "DEPOSIT_NOT_SEPARABLE"), "{why}: {detail}");
    assert!(detail.contains(why) && detail.contains("nothing recorded"), "{why}: {detail}");
}

/// (symbol, raw amount, from_address) of each row.
fn rows_of(v: &VerifiedHarvest) -> Vec<(String, i128, String)> {
    v.transfers.iter().map(|t| (t.token_symbol.clone(), t.amount_raw.parse().unwrap(), t.from_address.clone())).collect()
}

fn marker() -> String {
    format!("netted-into-deposit:{POSITION}")
}

fn legs(l: (i128, i128)) -> Legs {
    Legs { usdc: l.0, nock: l.1 }
}

// ---------------------------------------------------------------- the two known deposits

#[tokio::test]
async fn test_the_two_known_deposits_book_exactly_the_fees_netted_into_them() {
    for (hash, block, cost, fees) in TOPUPS {
        let c = case(hash);
        let (v, asked) = verify_with(c.clone()).await;
        let v = v.unwrap_or_else(|e| panic!("{hash}: {e:?}"));
        assert_eq!(rows_of(&v), vec![("USDC".to_string(), fees.0, marker()), ("NOCK".to_string(), fees.1, marker())], "{hash}");
        assert_eq!((v.tx_hash.as_str(), v.block_number), (hash, block));
        assert_eq!(v.confirmed_at.timestamp(), hex_of(&c["block_timestamp"]), "{hash} is dated by its block");
        assert!(v.principal_excluded.is_empty() && v.principal_evidence.is_none() && v.left_out.is_none());
        let e = v.deposit.unwrap();
        // What the wallet paid is read here from the two transfers alone.
        let paid = |token: &str| i128::from_str_radix(&transfer_mut(&mut c.clone(), token)["data"].as_str().unwrap()[2..], 16).unwrap();
        assert_eq!(e.paid, legs((paid(USDC_BASE_LC), paid(NOCK_BASE_LC))), "{hash}");
        assert_eq!((e.cost, e.fees_netted, e.fees_paid_out), (legs(cost), legs(fees), Legs::default()), "{hash}");
        assert_eq!((e.paid.usdc + fees.0, e.paid.nock + fees.1), cost, "{hash}");
        assert_eq!(e.position_id, POSITION);
        // One read of the pool's logs and two of its state.
        let count = |m: &str| asked.iter().filter(|r| r["method"] == m).count();
        assert_eq!((count("eth_getLogs"), count("eth_call"), asked.len()), (1, 2, 6), "{hash}");
    }
}

/// The pool's fee growth on the liquidity that was already there, computed apart from the
/// worker's code, and the cost at the price the pool itself stored.
#[test]
fn test_the_pools_own_fee_growth_gives_the_same_fees_for_a_deposit() {
    for (hash, block, cost, fees) in TOPUPS {
        let c = case(hash);
        assert_eq!((&c["tx_hash"], &c["receipt"]["transactionHash"]), (&json!(hash), &json!(hash)));
        assert_eq!((hex_of(&c["receipt"]["blockNumber"]), hex_of(&c["state_before"]["block"])), (block, block - 1));
        assert_eq!(fees_by_growth(&c), fees, "{hash}");
        let m = modify_of(&c);
        assert!(m.nft_id == 3163450 && m.delta > 0 && !state_words(&c, "getPositionInfo")[0].is_zero());
        let sqrt_price = state_words(&c, "getSlot0")[0].clone();
        let tick = parse_hex_word_i32(&c["state_before"]["getSlot0"].as_str().unwrap()[2 + 64..2 + 128]).unwrap();
        let (a0, a1) = amounts_for_liquidity(tick, &sqrt_price, m.lower, m.upper, &Big::from_u128(m.delta.unsigned_abs())).unwrap();
        assert_eq!((a0.to_u128().unwrap() as i128, a1.to_u128().unwrap() as i128), cost, "{hash}");
        let swap = &c["pool_logs"]["answer"]["result"][swap_index(&c)];
        assert_eq!(evidence_price(swap, &m.pool, (block, m.log_index)).unwrap(), (tick, sqrt_price), "{hash}");
    }
}

/// The calls that were made to the node, byte for byte, when the fixture was recorded.
#[test]
fn test_the_state_is_read_with_the_recorded_calls_at_the_block_before() {
    let d = read_v4_deposit(&case(FIRST)["receipt"], WALLET).unwrap().unwrap();
    let [position, growth] = range_before_requests(&d);
    let pool = "064a5df2ecfcb7c05779b147aa38e4b0e91c966267fbdbc8cf16addd83636b13";
    let ticks = "00000000000000000000000000000000000000000000000000000000000400380000000000000000000000000000000000000000000000000000000000044ebc";
    let posm = "0000000000000000000000007c5f5a4bbd8fd63184577525326123b519429bdc";
    let id = "000000000000000000000000000000000000000000000000000000000030453a";
    assert_eq!(position["params"], json!([{ "to": UNISWAP_V4_STATE_VIEW_BASE, "data": format!("0xdacf1d2f{pool}{posm}{ticks}{id}") }, "0x3b554e0"]));
    assert_eq!(growth["params"], json!([{ "to": UNISWAP_V4_STATE_VIEW_BASE, "data": format!("0x53e9c1fb{pool}{ticks}") }, "0x3b554e0"]));
}

/// The record for the CPA names every deposit that netted fees, with the amounts pinned above
/// and the ones the stored snapshots show from before the node's logs begin.
#[test]
fn test_the_reconciliation_record_states_the_fees_netted_into_deposits() {
    let row = |cells: &[String]| {
        assert!(RECORD.lines().any(|l| l.starts_with('|') && cells.iter().all(|c| l.contains(c.as_str()))), "no row of the record states {cells:?}");
    };
    let (mut usdc, mut nock) = (0, 0);
    for (hash, block, _, fees) in TOPUPS {
        row(&[hash.to_string(), block.to_string(), format_units(fees.0 as u128, 6), format_units(fees.1 as u128, 16)]);
        usdc += fees.0;
        nock += fees.1;
    }
    let total = format!("{} USDC and {} NOCK", format_units(usdc as u128, 6), format_units(nock as u128, 16));
    assert_eq!(total, "0.507962 USDC and 29.4971011263748511 NOCK");
    assert!(RECORD.contains(&total));

    // Stored readings of the range: [generated_at, liquidity, uncollected USDC, uncollected NOCK, ..].
    let history: Value = serde_json::from_str(include_str!("../testdata/fee_yield/history_v4_3163450.json")).unwrap();
    let rows = history["rows"].as_array().unwrap();
    let text = |r: &Value, i: usize| r[i].as_str().unwrap().to_string();
    let added: Vec<_> = rows.windows(2).filter(|w| w[0][1] != "0" && w[0][1] != w[1][1]).collect();
    assert_eq!(added.len(), 3);
    for w in added {
        assert!(text(&w[1], 1).parse::<u128>().unwrap() > text(&w[0], 1).parse::<u128>().unwrap());
        row(&[text(&w[0], 0)[..16].replace('T', " "), text(&w[1], 0)[..16].replace('T', " "), text(&w[0], 2), text(&w[0], 3)]);
    }
}

// ---------------------------------------------------------------- what a reader is told

#[tokio::test]
async fn test_the_answer_states_the_cost_the_payment_and_the_fees_netted() {
    let v = verify(case(FIRST)).await.unwrap();
    let answer = with_deposit(recorded_answer(vec![], 0, vec![], json!([]), None), v.deposit.as_ref());
    assert_eq!(
        answer["deposit"],
        json!({
            "position_id": POSITION,
            "pool_id": UNISWAP_V4_USDC_NOCK_3PCT_ID,
            "tick_lower": 262200,
            "tick_upper": 282300,
            "liquidity_added": "27463143319629",
            "liquidity_before": "283687495614364",
            "cost": { "usdc": "12.806146", "nock": "917.9999956467636088" },
            "paid": { "usdc": "12.368536", "nock": "890.9476395502289538" },
            "fees_netted": { "usdc": "0.43761", "nock": "27.052356096534655" },
            "fees_paid_out": { "usdc": "0", "nock": "0" },
            "swap": {
                "tx_hash": "0x3ca484576d7544ddbd931dbff3addcf87937ffd95a2eb4f0e971bb96f00ec6c7",
                "block_number": 62213722,
                "log_index": 16,
                "sqrt_price_x96": "65584989778190584403902892465561600",
                "tick": 272544,
                "usdc_per_nock": "0.0145931906",
            },
            "growth_block": 62215392,
            "statement": v.deposit.as_ref().unwrap().statement,
        })
    );
    let statement = &v.deposit.as_ref().unwrap().statement;
    for part in [
        "added in block 62215393 to ticks 262200 to 282300 of NFT #3163450 cost 12.806146 USDC and 917.9999956467636088 NOCK",
        "The wallet paid 12.368536 USDC and 890.9476395502289538 NOCK.",
        "The difference, 0.43761 USDC and 27.052356096534655 NOCK, is fees the range had earned.",
        "they never arrived in the wallet as a transfer, and the deposit's cost is what the wallet paid plus these fees",
        "read at block 62215392, gives the same fees",
    ] {
        assert!(statement.contains(part), "{part}: {statement}");
    }
    // Every other answer keeps its bytes.
    let plain = recorded_answer(vec![], 0, vec![], json!([]), None);
    assert_eq!(with_deposit(plain.clone(), None).to_string(), plain.to_string());

    // A repeat does not say that transfers are in the ledger: there were none.
    let repeat = with_deposit(already_recorded_answer(2, json!([]), None), v.deposit.as_ref());
    assert_eq!((repeat["error"].as_str(), repeat["skipped"].as_i64()), (Some("ALREADY_RECORDED"), Some(2)));
    let detail = repeat["detail"].as_str().unwrap();
    assert!(!detail.contains("All transfers") && detail.contains("never arrived in the wallet"), "{detail}");
    assert_eq!(repeat["deposit"], answer["deposit"]);
}

#[test]
fn test_the_export_says_that_netted_fees_never_arrived() {
    let row = |note: Option<String>| HarvestExportRow {
        platform: "uniswap-v4".to_string(),
        tx_hash: FIRST.to_string(),
        token_symbol: "USDC".to_string(),
        amount_human: "0.43761".to_string(),
        usd_value: Some("0.4376".to_string()),
        confirmed_at: "2026-11-25T19:04:14+00:00".to_string(),
        note,
    };
    let note = netted_into(&marker()).map(netted_row_description);
    let csv = format_koinly_csv(&[row(None), row(note.clone())]);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines[0], "Date, Sent Amount, Sent Currency, Received Amount, Received Currency, Fee Amount, Fee Currency, Net Worth Amount, Net Worth Currency, Label, Description, TxHash");
    // An ordinary row keeps its bytes.
    assert_eq!(lines[1], format!("2026-11-25T19:04:14+00:00, , , 0.43761, USDC, , , 0.4376, USD, income, \"NockNock fee harvest (uniswap-v4)\", {FIRST}"));
    assert_eq!(
        lines[2],
        format!("2026-11-25T19:04:14+00:00, , , 0.43761, USDC, , , 0.4376, USD, income, \"NockNock fee income netted into a deposit to uniswap-v4:base:3163450: it never arrived in the wallet as a transfer. The deposit cost what the wallet paid plus these fees\", {FIRST}")
    );
    // The same columns however a reader treats the quotes.
    assert!(lines.iter().all(|l| l.matches(',').count() == 11), "{csv}");
    // JSON: an ordinary row has no new key.
    assert_eq!(
        serde_json::to_string(&row(None)).unwrap(),
        format!(r#"{{"platform":"uniswap-v4","tx_hash":"{FIRST}","token_symbol":"USDC","amount_human":"0.43761","usd_value":"0.4376","confirmed_at":"2026-11-25T19:04:14+00:00"}}"#)
    );
    assert_eq!(json!(row(note.clone()))["note"], json!(note.unwrap()));
    // Only the marker marks: an address, the pool's included, is a row that was paid out.
    for address in [V4_POOL_MANAGER_BASE, ZERO_ADDRESS, WALLET, ""] {
        assert_eq!(netted_into(address), None);
    }
}

// ---------------------------------------------------------------- a deposit that netted nothing

#[tokio::test]
async fn test_a_new_range_nets_nothing() {
    // Real: the wallet's own mint of a new range.
    let mint = receipt_file("records/receipt_0xd959cc8388.json");
    let (answer, asked) = verify_with(json!({ "receipt": mint, "value": "0x0" })).await;
    let (status, body) = answer.unwrap_err();
    assert_eq!((status.as_u16(), body["error"].as_str()), (422, Some("NO_FEES_NETTED")));
    let detail = body["detail"].as_str().unwrap();
    assert!(detail.contains("opens a new Uniswap v4 range") && detail.contains("nothing recorded"), "{detail}");
    assert_eq!(asked.len(), 1, "the receipt says so by itself");
}

#[tokio::test]
async fn test_a_deposit_that_netted_nothing_is_refused_with_its_figures() {
    let (hash, _, cost, _) = TOPUPS[0];
    // ALTERED: the full cost is paid, and the fee growth has not moved since the last change.
    let full = altered(hash, |c| {
        set_paid(c, USDC_BASE_LC, cost.0);
        set_paid(c, NOCK_BASE_LC, cost.1);
        let p = c["state_before"]["getPositionInfo"].as_str().unwrap().to_string();
        c["state_before"]["getFeeGrowthInside"] = json!(format!("0x{}", &p[2 + 64..]));
    });
    let (status, body) = verify(full.clone()).await.unwrap_err();
    assert_eq!((status.as_u16(), body["error"].as_str()), (422, Some("NO_FEES_NETTED")));
    assert_eq!(body["deposit"]["cost"], body["deposit"]["paid"]);
    assert_eq!(body["deposit"]["fees_netted"], json!({ "usdc": "0", "nock": "0" }));
    assert!(body["detail"].as_str().unwrap().contains("No fees were netted into the deposit."), "{body}");
    // ALTERED further: the range was empty. Its old growth earns nothing.
    let empty = {
        let mut c = full;
        let p = c["state_before"]["getPositionInfo"].as_str().unwrap().to_string();
        c["state_before"]["getPositionInfo"] = json!(format!("0x{}{}", "0".repeat(64), &p[2 + 64..]));
        c["state_before"]["getFeeGrowthInside"] = case(hash)["state_before"]["getFeeGrowthInside"].clone();
        c
    };
    assert_eq!(refused(empty).await.1, "NO_FEES_NETTED");
}

// ---------------------------------------------------------------- the arithmetic: refusals

#[tokio::test]
async fn test_one_raw_unit_off_is_refused() {
    for (hash, _, cost, fees) in TOPUPS {
        for (token, cost, fee) in [(USDC_BASE_LC, cost.0, fees.0), (NOCK_BASE_LC, cost.1, fees.1)] {
            for off in [1, -1] {
                not_separable(altered(hash, |c| set_paid(c, token, cost - fee + off)), "two ways to compute them disagree").await;
            }
            // More than the cost: the fee would be negative.
            not_separable(altered(hash, |c| set_paid(c, token, cost + 1)), "the wallet paid more than the liquidity cost").await;
        }
    }
}

#[tokio::test]
async fn test_a_swap_missing_from_the_nodes_logs_is_refused() {
    // ALTERED: the answer still holds the deposit's own event, but not the last swap.
    let without_last = |hash: &str| {
        altered(hash, |c| {
            let i = swap_index(c);
            pool_logs_mut(c).remove(i);
        })
    };
    // The swap before it leaves a price so close that cost less payment is still above zero in
    // both tokens, and wrong: only the fee growth shows it. So it is on both deposits.
    let c = without_last(FIRST);
    let m = modify_of(&c);
    let swap = &c["pool_logs"]["answer"]["result"][swap_index(&c)];
    let (tick, p) = evidence_price(swap, &m.pool, (62_215_393, m.log_index)).unwrap();
    let (a0, a1) = amounts_for_liquidity(tick, &p, m.lower, m.upper, &Big::from_u128(m.delta.unsigned_abs())).unwrap();
    let wrong = (a0.to_u128().unwrap() as i128 - 12_368_536, a1.to_u128().unwrap() as i128 - 8_909_476_395_502_289_538);
    assert!(wrong.0 > 0 && wrong.1 > 0 && wrong != TOPUPS[0].3, "{wrong:?}");
    not_separable(c, "two ways to compute them disagree").await;
    not_separable(without_last(SECOND), "two ways to compute them disagree").await;
    // No swap at all.
    let (status, error, detail) = refused(altered(FIRST, |c| pool_logs_mut(c).retain(is_modify))).await;
    assert_eq!((status, error.as_str()), (503, "POOL_PRICE_UNREADABLE"), "the older window is not served: {detail}");
}

#[tokio::test]
async fn test_a_swap_in_the_deposits_own_block_is_refused_when_before_it_and_ignored_after() {
    // ALTERED: the pool's first recorded swap, moved into the deposit's block.
    let at = |log_index: i64| {
        altered(SECOND, |c| {
            let mut s = pool_logs_mut(c).iter().find(|l| !is_modify(l)).unwrap().clone();
            s["blockNumber"] = c["receipt"]["blockNumber"].clone();
            s["logIndex"] = json!(format!("0x{log_index:x}"));
            pool_logs_mut(c).push(s);
        })
    };
    let own = modify_of(&case(SECOND)).log_index;
    not_separable(at(own - 1), "the wallet paid more than the liquidity cost").await;
    assert_eq!(rows_of(&verify(at(own + 1)).await.unwrap()), rows_of(&verify(case(SECOND)).await.unwrap()));
}

// ---------------------------------------------------------------- a price outside the range

#[tokio::test]
async fn test_a_one_token_deposit_books_the_other_tokens_fees_as_paid_out() {
    let (hash, _, _, fees) = TOPUPS[0];
    // ALTERED: the pool's price is outside the range, so the deposit costs one token. Its fees
    // are netted; the other token's reach the wallet as a transfer.
    for (tick, netted_usdc) in [(262_000, true), (282_300, false)] {
        let c = altered(hash, |c| {
            set_price(c, tick);
            let cost = cost_at(tick, &modify_of(c));
            assert_eq!((cost.0 > 0, cost.1 > 0), (netted_usdc, !netted_usdc));
            set_paid(c, USDC_BASE_LC, cost.0 - fees.0);
            set_paid(c, NOCK_BASE_LC, cost.1 - fees.1);
        });
        let v = verify(c).await.unwrap();
        let paid_out = V4_POOL_MANAGER_BASE.to_string();
        let (of_usdc, of_nock) = if netted_usdc { (marker(), paid_out) } else { (paid_out, marker()) };
        assert_eq!(rows_of(&v), vec![("USDC".to_string(), fees.0, of_usdc), ("NOCK".to_string(), fees.1, of_nock)]);
        let e = v.deposit.unwrap();
        let (netted, out) = if netted_usdc { ((fees.0, 0), (0, fees.1)) } else { ((0, fees.1), (fees.0, 0)) };
        assert_eq!((e.fees_netted, e.fees_paid_out), (legs(netted), legs(out)));
        assert_eq!((e.paid.usdc + e.fees_netted.usdc, e.paid.nock + e.fees_netted.nock), (e.cost.usdc, e.cost.nock));
        assert!(e.statement.contains("of fees to the wallet as a transfer"), "{}", e.statement);
    }
}

#[tokio::test]
async fn test_fees_above_the_cost_are_refused_and_equal_to_it_are_netted() {
    let (hash, _, _, fees) = TOPUPS[0];
    // ALTERED: a small deposit. The range had earned more than it cost, so the pool pays the
    // rest out in both tokens and the wallet pays nothing. The transfers alone look like a claim.
    let small = altered(hash, |c| {
        let data = modify_mut(c)["data"].as_str().unwrap().to_string();
        modify_mut(c)["data"] = json!(format!("{}{:064x}{}", &data[..2 + 128], 1_000_000_000u64, &data[2 + 192..]));
        let m = modify_of(c);
        let swap = c["pool_logs"]["answer"]["result"][swap_index(c)].clone();
        let (tick, p) = evidence_price(&swap, &m.pool, (62_215_393, m.log_index)).unwrap();
        let (a0, a1) = amounts_for_liquidity(tick, &p, m.lower, m.upper, &Big::from_u128(1_000_000_000)).unwrap();
        set_paid(c, USDC_BASE_LC, a0.to_u128().unwrap() as i128 - fees.0);
        set_paid(c, NOCK_BASE_LC, a1.to_u128().unwrap() as i128 - fees.1);
    });
    assert!(check_is_claim(&small["receipt"], 0, WALLET).is_ok());
    not_separable(small, "one ledger row cannot state both").await;

    // ALTERED: the range had earned exactly what the deposit cost in USDC, so no USDC moves.
    let c = altered(hash, |c| {
        let cost = TOPUPS[0].2 .0 as u128;
        set_paid(c, USDC_BASE_LC, 0);
        let (l, last) = (state_words(c, "getPositionInfo")[0].clone(), state_words(c, "getPositionInfo")[1].clone());
        let now = last.add(&Big::from_u128(cost).shl(128).div_up(&l));
        let (hi, lo) = now.divmod(&Big::from_u128(1).shl(128));
        let growth = c["state_before"]["getFeeGrowthInside"].as_str().unwrap().to_string();
        c["state_before"]["getFeeGrowthInside"] = json!(format!("0x{:032x}{:032x}{}", hi.to_u128().unwrap(), lo.to_u128().unwrap(), &growth[2 + 64..]));
    });
    let v = verify(c).await.unwrap();
    assert_eq!(rows_of(&v)[0], ("USDC".to_string(), TOPUPS[0].2 .0, marker()));
    assert_eq!(v.deposit.unwrap().paid.usdc, 0);
}

// ---------------------------------------------------------------- the receipt: refusals

#[tokio::test]
async fn test_a_deposit_that_is_not_alone_in_its_transaction_is_refused() {
    // Every receipt here is ALTERED from the first deposit's.
    let swap = case(FIRST)["pool_logs"]["answer"]["result"][swap_index(&case(FIRST))].clone();
    let another = |token: &str, from: &str, to: &str| {
        altered(FIRST, |c| {
            let mut t = transfer_mut(c, USDC_BASE_LC).clone();
            t["address"] = json!(token);
            t["topics"][1] = topic_of(from);
            t["topics"][2] = topic_of(to);
            logs_mut(c).push(t);
        })
    };
    not_separable(altered(FIRST, |c| c["receipt"]["from"] = json!(SOMEONE)), "did not send").await;
    not_separable(
        altered(FIRST, |c| {
            let m = modify_mut(c).clone();
            logs_mut(c).push(m);
        }),
        "2 ModifyLiquidity events",
    )
    .await;
    not_separable(altered(FIRST, |c| logs_mut(c).push(swap.clone())), "also swaps").await;
    not_separable(altered(FIRST, |c| modify_mut(c)["topics"][1] = json!(format!("0x{}", "ab".repeat(32)))), "is not a USDC/NOCK pool NockNock knows").await;
    // Someone else pays part of it, or is paid; a sweep through the position manager.
    not_separable(another(USDC_BASE_LC, SOMEONE, V4_POOL_MANAGER_BASE), "address other than the wallet").await;
    not_separable(another(USDC_BASE_LC, V4_POOL_MANAGER_BASE, UNISWAP_V4_POSM_BASE), "address other than the wallet").await;
    not_separable(another(USDC_BASE_LC, UNISWAP_V4_POSM_BASE, WALLET), "another event").await;
    not_separable(another(USDC_BASE_LC, WALLET, UNISWAP_V4_POSM_BASE), "another event").await;
    not_separable(another(WETH_BASE, WALLET, V4_POOL_MANAGER_BASE), "another event").await;
    // The pool's own bookkeeping moved: a donation, or claim tokens spent instead of a payment.
    not_separable(
        altered(FIRST, |c| {
            let mut l = modify_mut(c).clone();
            l["topics"][0] = json!(format!("0x{}", "29".repeat(32)));
            logs_mut(c).push(l);
        }),
        "another event",
    )
    .await;
    // ETH along with it, and an amount that does not fit.
    not_separable(altered(FIRST, |c| c["value"] = json!("0x1")), "also sends ETH").await;
    not_separable(altered(FIRST, |c| transfer_mut(c, NOCK_BASE_LC)["data"] = json!(format!("0x{}", "f".repeat(64)))), "could not be read").await;
    // A refund of the same token by the pool nets out of the payment, exactly.
    let refund = altered(FIRST, |c| {
        let mut t = transfer_mut(c, USDC_BASE_LC).clone();
        set_paid(c, USDC_BASE_LC, 12_368_536 + 500);
        t["data"] = word(500);
        t["topics"][1] = topic_of(V4_POOL_MANAGER_BASE);
        t["topics"][2] = topic_of(WALLET);
        logs_mut(c).push(t);
    });
    assert_eq!(verify(refund).await.unwrap(), verify(case(FIRST)).await.unwrap());
}

#[tokio::test]
async fn test_approvals_beside_the_deposit_change_nothing() {
    // ALTERED: a Permit2 permit and an ERC-20 approval in the same transaction.
    let c = altered(FIRST, |c| {
        let approval = json!({ "address": USDC_BASE_LC, "topics": ["0x8c5be1e5ebec7d5bd14f71427d1e84f3dd0314c0f7b2291e5b200ac8c7c3b925", topic_of(WALLET), topic_of(SOMEONE)], "data": "0x01" });
        let permit = json!({ "address": "0x000000000022D473030F116dDEE9F6B43aC78BA3", "topics": ["0xc6a377bfc4eb120024a8ac08eef205be16b817020812c73223e81d1bdb9708ec"], "data": "0x" });
        logs_mut(c).extend([approval, permit]);
    });
    assert_eq!(verify(c).await.unwrap(), verify(case(FIRST)).await.unwrap());
}

#[tokio::test]
async fn test_liquidity_another_contract_adds_is_not_the_wallets_deposit() {
    // ALTERED: the liquidity is added by a contract other than the position manager.
    let c = altered(FIRST, |c| modify_mut(c)["topics"][2] = topic_of(SOMEONE));
    assert_eq!(read_v4_deposit(&c["receipt"], WALLET), Ok(None));
    assert_eq!(refused(c).await.1, "NOT_A_CLAIM");
    // Real: a v4 fee claim (delta zero) is no deposit.
    assert_eq!(read_v4_deposit(&receipt_file("records/receipt_0x1125481eb9.json"), WALLET), Ok(None));
}

#[tokio::test]
async fn test_a_gauges_aero_beside_a_deposit_is_still_booked_alone() {
    // ALTERED: the real claim event and AERO mint of another transaction are added.
    let gauges: Value = serde_json::from_str(include_str!("../testdata/harvest/gauge_rewards_2026-12.json")).unwrap();
    let claim = gauges["cases"].as_array().unwrap().iter().find(|c| c["kind"] == "accepted").unwrap();
    let aero = merge_harvest_transfers(parse_harvest_transfers(&claim["receipt"], WALLET)).unwrap();
    let v = verify(altered(FIRST, |c| logs_mut(c).extend(logs_of(&claim["receipt"]).iter().cloned()))).await.unwrap();
    assert_eq!((v.transfers, v.deposit), (aero, None));
    assert_eq!(v.left_out.unwrap().code, "DEPOSIT_NOT_SEPARABLE");
}

// ---------------------------------------------------------------- the node: refusals

#[tokio::test]
async fn test_a_node_that_cannot_answer_records_nothing_for_a_deposit() {
    let pruned = json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": 4444, "message": "pruned history unavailable" } });
    let (status, error, detail) = refused(altered(FIRST, |c| c["pool_logs"]["answer"] = pruned.clone())).await;
    assert_eq!((status, error.as_str()), (503, "POOL_PRICE_UNREADABLE"));
    assert!(detail.contains("before the deposit in block 62215393") && detail.contains("pruned history unavailable"), "{detail}");
    // ALTERED: a node behind the deposit's block answers with what it has, and no error.
    let (status, error, detail) = refused(altered(FIRST, |c| pool_logs_mut(c).retain(|l| l["transactionHash"] != FIRST))).await;
    assert_eq!((status, error.as_str()), (503, "POOL_PRICE_UNREADABLE"));
    assert!(detail.contains("does not hold the deposit itself"), "{detail}");
    for call in ["getPositionInfo", "getFeeGrowthInside"] {
        for answer in [pruned.clone(), json!("0x"), json!(format!("0x{}", "0".repeat(64))), Value::Null] {
            let (status, error, detail) = refused(altered(FIRST, |c| c["state_before"][call] = answer.clone())).await;
            assert_eq!((status, error.as_str()), (503, "POOL_STATE_UNREADABLE"), "{call}: {detail}");
            assert!(detail.contains("eth_call at block 62215392") && detail.contains("nothing recorded"), "{detail}");
        }
    }
}

#[tokio::test]
async fn test_a_deposit_that_cannot_be_dated_is_refused() {
    let (status, error, _) = refused(altered(FIRST, |c| c["block_timestamp"] = Value::Null)).await;
    assert_eq!((status, error.as_str()), (503, "RPC_UNAVAILABLE"));
    let (status, error, detail) = refused(altered(FIRST, |c| c["receipt"]["blockNumber"] = Value::Null)).await;
    assert_eq!((status, error.as_str()), (503, "RPC_UNAVAILABLE"));
    assert!(detail.contains("no block number"), "{detail}");
}

// The whole route and the export against a real table: `NOCKNOCK_SCRATCH_DATABASE_URL=
// postgres://…_scratch cargo test scratch_database -- --ignored --test-threads=1`.
#[tokio::test]
#[ignore = "needs NOCKNOCK_SCRATCH_DATABASE_URL (a scratch PostgreSQL; the migrations are applied to it)"]
async fn test_netted_deposit_fees_against_a_scratch_database() {
    let state = Arc::new(super::tests_gauge_reward::scratch_state().await);
    let body_of = |resp: Response| async move {
        let status = resp.status().as_u16();
        (status, String::from_utf8(axum::body::to_bytes(resp.into_body(), 1 << 20).await.unwrap().to_vec()).unwrap())
    };
    let post = |platform: &str, hash: String, c: Value| {
        let (state, req) = (state.clone(), RecordHarvestRequest { platform: platform.to_string(), tx_hash: hash });
        async move {
            let (status, body) = body_of(record_harvest_from(&state, &serve(c).await.0, WALLET, &req).await).await;
            (status, serde_json::from_str::<Value>(&body).unwrap())
        }
    };
    let export = |format: &str| {
        let query = std::collections::HashMap::from([("format".to_string(), format.to_string())]);
        let state = state.clone();
        async move { body_of(tax_export_handler(Extension(state), axum::extract::Query(query)).await.into_response()).await.1 }
    };
    let plain = "0x".to_string() + &"5".repeat(64);
    let hashes = vec![FIRST.to_string(), plain.clone()];
    let clean = || sqlx::query("DELETE FROM harvest_events WHERE tx_hash = ANY($1)").bind(hashes.clone()).execute(&state.db);
    let rows = || async {
        sqlx::query("SELECT token_symbol, amount_raw, from_address, recipient, usd_value, price_source FROM harvest_events WHERE tx_hash = $1 ORDER BY id")
            .bind(FIRST)
            .fetch_all(&state.db)
            .await
            .unwrap()
            .iter()
            .map(|r| {
                let text = |k: &str| r.get::<Option<String>, _>(k);
                (text("token_symbol"), text("amount_raw"), text("from_address"), text("recipient"), text("usd_value"), text("price_source"))
            })
            .collect::<Vec<_>>()
    };
    let at = hex_of(&case(FIRST)["block_timestamp"]);
    let priced_at = Utc.timestamp_opt(at + 60, 0).unwrap();
    let no_price = || sqlx::query("DELETE FROM market_price_history WHERE timestamp = $1").bind(priced_at).execute(&state.db);
    clean().await.unwrap();
    no_price().await.unwrap();

    // A row paid out before, as every existing row is.
    sqlx::query(INSERT_HARVEST_SQL)
        .bind("uniswap-v4").bind(&plain).bind(USDC_BASE_LC).bind("USDC").bind(V4_POOL_MANAGER_BASE).bind(WALLET)
        .bind("119983").bind("0.119983").bind(6).bind(Some("0.1200")).bind(1i64)
        .bind(Utc.timestamp_opt(at - 1000, 0).unwrap()).bind(Some("1")).bind(Some("USDC at $1"))
        .execute(&state.db)
        .await
        .unwrap();
    let (csv_before, json_before) = (export("koinly").await, export("json").await);

    // Refused, or filed under another venue: no row.
    assert_eq!(post("uniswap-v4", FIRST.to_string(), altered(FIRST, |c| set_paid(c, USDC_BASE_LC, 1))).await.0, 422);
    let (status, body) = post("aerodrome", FIRST.to_string(), case(FIRST)).await;
    assert_eq!((status, body["error"].as_str()), (422, Some("INVALID_PLATFORM")));
    assert!(rows().await.is_empty());

    // Recorded, marked, with no NOCK price near the block yet.
    let (status, body) = post("uniswap-v4", FIRST.to_string(), case(FIRST)).await;
    assert_eq!(status, 200, "{body}");
    assert!(body["recorded"].as_array().unwrap().iter().all(|r| r["netted_into_deposit"] == POSITION), "{body}");
    assert_eq!((&body["deposit"]["paid"]["usdc"], &body["deposit"]["fees_netted"]["usdc"]), (&json!("12.368536"), &json!("0.43761")));
    let row = |symbol: &str, raw: &str, usd: Option<&str>, source: Option<&str>| {
        let s = |v: &str| Some(v.to_string());
        (s(symbol), s(raw), Some(marker()), s(WALLET), usd.map(String::from), source.map(String::from))
    };
    let usdc = row("USDC", "437610", Some("0.4376"), Some("USDC at $1"));
    assert_eq!(rows().await, vec![usdc.clone(), row("NOCK", "270523560965346550", None, None)]);

    // Once a price near the block is stored, a repeat fills the value at the deposit's block.
    sqlx::query("INSERT INTO market_price_history (timestamp, price_usd, source, is_backfilled) VALUES ($1, 0.0146, 'test', false)")
        .bind(priced_at)
        .execute(&state.db)
        .await
        .unwrap();
    let (status, body) = post("uniswap-v4", FIRST.to_string(), case(FIRST)).await;
    assert_eq!((status, body["priced"][0]["netted_into_deposit"].as_str()), (200, Some(POSITION)), "{body}");
    let source = format!("market_price_history test at {}", priced_at.to_rfc3339());
    let booked = vec![usdc, row("NOCK", "270523560965346550", Some("0.3950"), Some(&source))];
    assert_eq!(rows().await, booked);

    // Any spelling of the hash is the same transaction.
    let digits = FIRST.trim_start_matches("0x");
    for spelling in [FIRST.to_string(), digits.to_string(), digits.to_uppercase(), format!("0x{}", digits.to_uppercase()), format!("0x0x{digits}")] {
        let (status, body) = post("uniswap-v4", spelling.clone(), case(FIRST)).await;
        assert_eq!((status, body["error"].as_str()), (409, Some("ALREADY_RECORDED")), "{spelling}");
        assert!(body["detail"].as_str().unwrap().contains("never arrived in the wallet") && body["deposit"].is_object(), "{body}");
        assert_eq!(rows().await, booked, "{spelling}");
    }

    // The export: the rows that were there keep their bytes, and the new ones say what they are.
    let (csv, json) = (export("koinly").await, export("json").await);
    let without_new: String = csv.split_inclusive('\n').filter(|l| !l.trim_end().ends_with(FIRST)).collect();
    assert_eq!(without_new, csv_before);
    let new: Vec<&str> = csv.lines().filter(|l| l.ends_with(FIRST)).collect();
    assert!(new.len() == 2 && new.iter().all(|l| l.contains("never arrived in the wallet as a transfer") && l.matches(',').count() == 11), "{csv}");
    let list = |t: &str| serde_json::from_str::<Value>(t).unwrap()["rows"].as_array().unwrap().clone();
    let (old, now) = (list(&json_before), list(&json));
    let (new, kept): (Vec<Value>, Vec<Value>) = now.into_iter().partition(|r| r["tx_hash"] == FIRST);
    assert_eq!(kept, old);
    assert!(kept.iter().all(|r| r.get("note").is_none()));
    assert!(new.len() == 2 && new.iter().all(|r| r["note"].as_str().is_some_and(|n| n.contains(POSITION))), "{json}");
    clean().await.unwrap();
    no_price().await.unwrap();
}
