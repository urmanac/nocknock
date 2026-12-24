//! #222, second half: the fees a Uniswap v4 withdrawal pays out together with the principal.
//!
//! `testdata/harvest/v4_withdrawals_2026-12.json` holds the fifteen withdrawals the wallet
//! sent between 2026-11-24 and 2026-12-23: real receipts, the node's own answers for the
//! pool's logs, and the StateView's answers just before each. The expected amounts were
//! computed separately, in Python integers, from the same receipts and logs. An answer or a
//! receipt a test changes is made by `altered(...)`.
use super::*;
use crate::mint_math::{amounts_for_burn, amounts_for_liquidity, Big};
use crate::records::*;
use crate::records_range::*;
use serde_json::{json, Value};

const WALLET: &str = "0xeE114cC97eC5adeB34bA5645e315B497D8487a45";
const FIXTURE: &str = include_str!("../testdata/harvest/v4_withdrawals_2026-12.json");
const SOMEONE: &str = "0x7c12cd5b7db841f7ba9b3fd1b7a6d02c1304386d";

/// (hash, NFT, principal, fees), USDC and NOCK in raw units.
type Pin = (&'static str, u64, (i128, i128), (i128, i128));
const WITHDRAWALS: [Pin; 15] = [
    ("0xf0841e90781ca39faaf1e5f2c7c42f914d9a78d54195f560cf4e08a97803fca2", 3244700, (111_089_999, 0), (0, 0)),
    ("0xf3a561a72f674645b204d98b228a89cdaf1dc5b56b616d490271c5bc8f9992e4", 3249844, (63_949_106, 31_123_584_157_257_894_777), (0, 0)),
    ("0x77fbba67cf53ac18902c36799044620dfd2fef283d8a5de4bd76f05168f8e726", 3244699, (7_147_714, 15_308_915_141_743_814_210), (257_353, 641_168_609_292_303_402)),
    ("0x762510cfb1534389abc2ef095509ca49c2613d6781b977fad56cd9d4e159c76b", 3163450, (141_146_652, 129_775_816_131_249_070_185), (0, 0)),
    ("0xace312a9459a0d9b87d76f2162e090a32f203b48a85c3bd0333fe9b477f36b82", 3163450, (98_563_088, 140_588_045_724_434_818_594), (1_211_290, 1_629_485_185_901_804_420)),
    (DEEP, 3244701, (29_183_036, 571_325_711_385_678_033_828), (498_755, 18_135_693_231_175_600_713)),
    ("0x2015866362dadbdf691a6650e4c7a33bfb86701e714a82a32e5ca1e86e0d4e18", 3163450, (87_918_970, 241_450_853_615_583_753_649), (0, 1_265_290_581_482_754_275)),
    ("0x2ae5e0ada7b1096aa2477cef2ca7178688b532eac6a6b55d7006bfc528c2a2f1", 3163450, (164_705_647, 170_118_597_182_615_863_863), (350_790, 665_602_089_872_834_845)),
    ("0x3aa1bdbd64cbcb7674f68c5fed96e6f839b250157d66a394e87a3516d7fe20e2", 3356084, (0, 192_499_031_584_943_986_977), (0, 934_085_928_339_519_670)),
    ("0xbe63b082c88af0fe671594bc02ef43b5e401112842c4564e0ed3c653f899fdfc", 3356093, (0, 31_666_143_189_809_974_614), (0, 979_365_253_293_091_998)),
    ("0xa6b3330258174d6eaf364e9503d56283b18dc11af84e1b52042ff8b0876a6f7b", 3356096, (0, 196_387_052_549_002_081_005), (0, 6_073_826_367_494_909_722)),
    ("0xbcede2a14e2bdf59b0b274edf80c61450da10eddc2fe44acc43ce3a3f218e3ef", 3163450, (119_552_518, 210_711_709_715_922_502_037), (43_441, 0)),
    (ONLY_USDC, 3372643, (3_395_142, 0), (88_989, 0)),
    ("0xb27ecf58858dfa2ca27a297e115bfac4926f629cd2294f496364e2499ca2e4da", 3372645, (1_651_436, 1_245_894_864_083_378_055), (105_180, 142_277_481_174_185_749)),
    ("0x9de8ae8897f8ac46269b3b02be0ff906b08c8ce84d8a9f0c39d4568e599ce4e2", 3163450, (112_956_868, 218_784_476_165_343_935_444), (0, 105_977_577_503_455_353)),
];
/// The ladder's deep rung: both tokens, fees in both.
const DEEP: &str = "0x3e392c317c2f9884f90414f037ff9b38566639241234869a0aec1a5a92e824da";
/// Paid USDC only.
const ONLY_USDC: &str = "0xdb652beb1058e36cbea255790803c6feeeea409776d0cfffcffc41ac99ec6ed2";
/// Both tokens, and no fees in either.
const NO_FEES: &str = "0xf3a561a72f674645b204d98b228a89cdaf1dc5b56b616d490271c5bc8f9992e4";

fn cases() -> Vec<Value> {
    serde_json::from_str::<Value>(FIXTURE).expect("fixture parses")["cases"].as_array().unwrap().clone()
}

fn case(hash: &str) -> Value {
    cases().into_iter().find(|c| c["tx_hash"] == hash).unwrap_or_else(|| panic!("no case {hash}"))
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

/// The receipt's one ModifyLiquidity.
fn modify_mut(c: &mut Value) -> &mut Value {
    logs_mut(c).iter_mut().find(|l| is_modify(l)).unwrap()
}

/// The receipt's transfer of `token`.
fn transfer_mut<'a>(c: &'a mut Value, token: &str) -> &'a mut Value {
    logs_mut(c).iter_mut().find(|l| log_address(l) == token && l["topics"][0] == TRANSFER_EVENT_TOPIC).unwrap()
}

fn pool_logs_mut(c: &mut Value) -> &mut Vec<Value> {
    c["pool_logs"]["answer"]["result"].as_array_mut().unwrap()
}

/// The recorded swap that prices the withdrawal: the last one before it.
fn swap_index(c: &Value) -> usize {
    let w = read_v4_withdrawal(&c["receipt"], WALLET).unwrap().unwrap();
    let logs = c["pool_logs"]["answer"]["result"].as_array().unwrap();
    let swap = last_swap_before(logs, &w.modify.pool, (w.block, w.modify.log_index)).unwrap();
    logs.iter().position(|l| l == swap).unwrap()
}

fn topic_of(address: &str) -> Value {
    json!(format!("0x{}", addr_word(address)))
}

fn hex_of(v: &Value) -> i64 {
    i64::from_str_radix(v.as_str().unwrap().trim_start_matches("0x"), 16).unwrap()
}

/// What the local node was asked: each `eth_getLogs` filter.
type Asked = Arc<std::sync::Mutex<Vec<Value>>>;

/// A local JSON-RPC endpoint for one case. `eth_getLogs` answers the recorded answer for the
/// recorded window, `older` for any window before it, and an error for anything else.
/// `positions()` and every other call answer an error, so nothing depends on them silently.
async fn serve(c: Value, older: Value) -> (String, Asked) {
    let asked: Asked = Default::default();
    let seen = asked.clone();
    let handler = move |Json(req): Json<Value>| {
        let (c, older, seen) = (c.clone(), older.clone(), seen.clone());
        async move {
            let result = match req["method"].as_str().unwrap_or("") {
                "eth_getTransactionReceipt" => c["receipt"].clone(),
                "eth_getTransactionByHash" => json!({ "value": c["value"] }),
                "eth_getBlockByNumber" if c["block_timestamp"].is_string() => json!({ "timestamp": c["block_timestamp"] }),
                "eth_getBlockByNumber" => Value::Null,
                "eth_getLogs" => {
                    let f = req["params"][0].clone();
                    seen.lock().unwrap().push(f.clone());
                    let recorded = &c["pool_logs"];
                    return Json(if f["fromBlock"] == recorded["fromBlock"] && f["toBlock"] == recorded["toBlock"] {
                        recorded["answer"].clone()
                    } else if hex_of(&f["toBlock"]) < hex_of(&recorded["fromBlock"]) {
                        older
                    } else {
                        json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -32602, "message": "not the recorded window" } })
                    });
                }
                _ => return Json(json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -32601, "message": "not served" } })),
            };
            Json(json!({ "jsonrpc": "2.0", "id": 1, "result": result }))
        }
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, axum::Router::new().route("/", axum::routing::post(handler))).await.unwrap() });
    (url, asked)
}

fn nothing_older() -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "result": [] })
}

async fn verify_with(c: Value, older: Value) -> (std::result::Result<VerifiedHarvest, HarvestRefusal>, Vec<Value>) {
    let hash = c["tx_hash"].as_str().unwrap().to_string();
    let (url, asked) = serve(c, older).await;
    let v = verify_harvest(&Client::new(), &url, WALLET, &hash, &known_gauges(&[], None)).await;
    let asked = asked.lock().unwrap().clone();
    (v, asked)
}

async fn verify(c: Value) -> std::result::Result<VerifiedHarvest, HarvestRefusal> {
    verify_with(c, nothing_older()).await.0
}

async fn refused(c: Value) -> (u16, String, String) {
    let (status, body) = verify(c).await.expect_err("nothing may be recorded");
    (status.as_u16(), body["error"].as_str().unwrap().to_string(), body["detail"].as_str().unwrap().to_string())
}

/// Refused as not separable, with `why` in the detail and nothing recorded.
async fn not_separable(c: Value, why: &str) {
    let (status, error, detail) = refused(c).await;
    assert_eq!((status, error.as_str()), (422, "PRINCIPAL_NOT_SEPARABLE"), "{detail}");
    assert!(detail.contains(why) && detail.contains("nothing recorded"), "{why}: {detail}");
}

fn raw_of(rows: &[ParsedHarvestTransfer], symbol: &str) -> i128 {
    rows.iter().filter(|r| r.token_symbol == symbol).map(|r| r.amount_raw.parse::<i128>().unwrap()).sum()
}

// ---------------------------------------------------------------- the fifteen withdrawals

#[tokio::test]
async fn test_the_fifteen_real_withdrawals_book_exactly_their_fees() {
    assert_eq!(cases().len(), WITHDRAWALS.len());
    let (mut usdc, mut nock, mut with_fees) = (0, 0, 0);
    for (hash, nft, principal, fees) in WITHDRAWALS {
        let c = case(hash);
        assert_eq!(c["receipt"]["transactionHash"], hash);
        let received = position_transfers(&c["receipt"], WALLET).unwrap();
        assert_eq!((received.usdc, received.nock), (principal.0 + fees.0, principal.1 + fees.1), "{hash}");
        if fees == (0, 0) {
            let (status, body) = verify(c).await.expect_err("principal only");
            assert_eq!((status.as_u16(), body["error"].as_str()), (422, Some("PRINCIPAL_ONLY")), "{hash}");
            let stated: Vec<_> = body["principal_excluded"].as_array().unwrap().iter().map(|p| p["amount_human"].as_str().unwrap().to_string()).collect();
            let expected: Vec<_> = [(principal.0, 6), (principal.1, 16)].into_iter().filter(|(a, _)| *a > 0).map(|(a, d)| format_units(a as u128, d)).collect();
            assert_eq!(stated, expected, "{hash}");
            continue;
        }
        let v = verify(c.clone()).await.unwrap_or_else(|e| panic!("{hash}: {e:?}"));
        assert_eq!((raw_of(&v.transfers, "USDC"), raw_of(&v.transfers, "NOCK")), fees, "{hash}");
        assert_eq!((raw_of(&v.principal_excluded, "USDC"), raw_of(&v.principal_excluded, "NOCK")), principal, "{hash}");
        // No row for a token without fees, and none for anything else.
        assert_eq!(v.transfers.len(), usize::from(fees.0 > 0) + usize::from(fees.1 > 0), "{hash}");
        assert_eq!(v.left_out, None);
        assert_eq!(v.confirmed_at.timestamp(), hex_of(&c["block_timestamp"]), "{hash} is dated by its block");
        assert_eq!(v.principal_evidence.unwrap().position_id, format!("uniswap-v4:base:{nft}"));
        usdc += fees.0;
        nock += fees.1;
        with_fees += 1;
    }
    assert_eq!((usdc, nock, with_fees), (2_555_798, 30_572_772_305_530_460_147, 12));
}

/// The 32-byte words of one recorded StateView answer.
fn state_words(c: &Value, call: &str) -> Vec<Big> {
    let data = c["state_before"][call].as_str().unwrap().trim_start_matches("0x");
    (0..data.len() / 64).map(|i| Big::from_hex(&data[i * 64..(i + 1) * 64]).unwrap()).collect()
}

/// The pool's own bookkeeping, which uses neither the Swap log nor the burn amounts:
/// liquidity × (fee growth inside the ticks now − at the position's last change) / 2^128,
/// from the StateView at the block before.
fn fees_by_growth(c: &Value) -> (i128, i128) {
    let two256 = Big::from_u128(1).shl(256);
    let (position, inside) = (state_words(c, "getPositionInfo"), state_words(c, "getFeeGrowthInside"));
    let earned = |i: usize| {
        let grown = inside[i].add(&two256).sub(&position[i + 1]).divmod(&two256).1;
        position[0].mul(&grown).shr(128).to_u128().unwrap() as i128
    };
    (earned(0), earned(1))
}

#[test]
fn test_the_pools_own_fee_growth_gives_the_same_fees() {
    for (hash, _, _, fees) in WITHDRAWALS {
        let c = case(hash);
        let w = read_v4_withdrawal(&c["receipt"], WALLET).unwrap().unwrap();
        assert_eq!(hex_of(&c["state_before"]["block"]), w.block - 1);
        assert_eq!(state_words(&c, "getPositionInfo")[0], Big::from_u128(w.modify.delta.unsigned_abs()), "{hash} withdraws all of it");
        assert_eq!(fees_by_growth(&c), fees, "{hash}");
        // And its price is the one the last Swap log states.
        let swap = &c["pool_logs"]["answer"]["result"][swap_index(&c)];
        let (_, sqrt_price) = evidence_price(swap, &w.modify.pool, (w.block, w.modify.log_index)).unwrap();
        assert_eq!(state_words(&c, "getSlot0")[0], sqrt_price, "{hash}");
    }
}

#[tokio::test]
async fn test_no_price_is_read_when_one_token_came_out_as_zero() {
    for (hash, _, principal, _) in WITHDRAWALS {
        let c = case(hash);
        let (_, asked) = verify_with(c.clone(), nothing_older()).await;
        let w = read_v4_withdrawal(&c["receipt"], WALLET).unwrap().unwrap();
        let one_sided = principal.0 == 0 || principal.1 == 0;
        assert_eq!((w.needs_price(), asked.len()), (!one_sided, usize::from(!one_sided)), "{hash}");
        if one_sided {
            // The recorded price puts the range entirely in the same token, with the same amount.
            let place = (w.block, w.modify.log_index);
            let swap = &c["pool_logs"]["answer"]["result"][swap_index(&c)];
            let (tick, p) = evidence_price(swap, &w.modify.pool, place).unwrap();
            let l = Big::from_u128(w.modify.delta.unsigned_abs());
            let (a0, a1) = amounts_for_burn(tick, &p, w.modify.lower, w.modify.upper, &l).unwrap();
            assert_eq!((a0.to_u128().unwrap() as i128, a1.to_u128().unwrap() as i128), principal, "{hash}");
        } else {
            // One request: the pool's logs over the 45,000 blocks that end at the withdrawal.
            assert_eq!(asked[0]["address"], V4_POOL_MANAGER_BASE);
            assert_eq!(asked[0]["topics"], json!([[V4_SWAP_TOPIC, V4_MODIFY_LIQUIDITY_TOPIC], w.modify.pool]));
            assert_eq!((hex_of(&asked[0]["fromBlock"]), hex_of(&asked[0]["toBlock"])), (w.block - 44_999, w.block));
        }
    }
    let one_sided = WITHDRAWALS.iter().filter(|(_, _, p, _)| p.0 == 0 || p.1 == 0).count();
    assert_eq!(one_sided, 5);
}

#[tokio::test]
async fn test_a_token_paid_while_the_price_is_outside_the_range_is_all_fees() {
    // ALTERED: the other token is paid too, a few raw units of it. The price is still outside
    // the range, so the principal is in one token and those units are fees.
    let also_paid = |hash: &str, there: &str, token: &str, raw: u128| {
        altered(hash, |c| {
            let mut t = transfer_mut(c, there).clone();
            t["address"] = json!(token);
            t["data"] = json!(format!("0x{raw:064x}"));
            logs_mut(c).push(t);
        })
    };
    let cases = [
        // Above the range: all NOCK. Below it: all USDC.
        (also_paid(WITHDRAWALS[8].0, NOCK_BASE_LC, USDC_BASE_LC, 5), (5, 934_085_928_339_519_670), WITHDRAWALS[8].2),
        (also_paid(ONLY_USDC, USDC_BASE_LC, NOCK_BASE_LC, 7), (88_989, 7), WITHDRAWALS[12].2),
    ];
    for (c, fees, principal) in cases {
        let (v, asked) = verify_with(c, nothing_older()).await;
        let v = v.unwrap();
        assert_eq!((raw_of(&v.transfers, "USDC"), raw_of(&v.transfers, "NOCK")), fees);
        assert_eq!((raw_of(&v.principal_excluded, "USDC"), raw_of(&v.principal_excluded, "NOCK")), principal);
        assert_eq!(v.principal_excluded.len(), 1);
        // Both tokens came out, so the price was read, and it says which side.
        assert_eq!(asked.len(), 1);
        assert!(v.principal_evidence.unwrap().swap.is_some());
    }
}

// ---------------------------------------------------------------- fees netted into a deposit

/// (hash, block, principal, fees) of the deposits into the open range #3163450, raw units.
type TopUp = (&'static str, i64, (i128, i128), (i128, i128));
const TOPUPS: [TopUp; 2] = [
    ("0xfabebe9cdc01baef3af816a8ebb32704da6959c05367fc162cd0ab7253fceef3", 62_215_393, (12_806_146, 9_179_999_956_467_636_088), (437_610, 270_523_560_965_346_550)),
    ("0xfb5b07932e5b22b4f79407f5ea914e985c72b9cb37efba639ef6eec37f65e06f", 62_568_378, (16_085_956, 11_359_999_388_338_900_668), (70_352, 24_447_450_298_401_961)),
];
const RECORD: &str = include_str!("../../docs/kb/reconciliation-2026-12-23-harvest-ledger.md");

fn topups() -> Vec<Value> {
    let fixture: Value = serde_json::from_str(include_str!("../testdata/harvest/v4_topups_2026-12.json")).unwrap();
    let with_receipt = |c: &Value| {
        let mut c = c.clone();
        let text = std::fs::read_to_string(format!("{}/testdata/{}", env!("CARGO_MANIFEST_DIR"), c["receipt_file"].as_str().unwrap())).unwrap();
        c["receipt"] = serde_json::from_str(&text).unwrap();
        c
    };
    fixture["cases"].as_array().unwrap().iter().map(with_receipt).collect()
}

/// A deposit into a range that has earned fees costs the wallet less by those fees. The
/// ledger does not book them: the refusal is pinned here, and the amounts, two ways.
#[tokio::test]
async fn test_a_deposit_into_an_open_range_nets_its_fees_and_is_refused() {
    let cases = topups();
    assert_eq!(cases.len(), TOPUPS.len());
    for (c, (hash, block, principal, fees)) in cases.into_iter().zip(TOPUPS) {
        assert_eq!((&c["tx_hash"], &c["receipt"]["transactionHash"]), (&json!(hash), &json!(hash)));
        assert_eq!((hex_of(&c["receipt"]["blockNumber"]), hex_of(&c["state_before"]["block"])), (block, block - 1));
        // One way: the pool's fee growth on the liquidity that was already there.
        assert_eq!(fees_by_growth(&c), fees, "{hash}");
        // The other: what the added liquidity cost, rounded up, less what the wallet paid.
        let m = logs_of(&c["receipt"]).iter().find(|l| is_modify(l)).and_then(read_modify).unwrap().unwrap();
        assert!(m.nft_id == 3163450 && m.delta > 0 && !state_words(&c, "getPositionInfo")[0].is_zero());
        let sqrt_price = state_words(&c, "getSlot0")[0].clone();
        let tick = parse_hex_word_i32(&c["state_before"]["getSlot0"].as_str().unwrap()[2 + 64..2 + 128]).unwrap();
        let (a0, a1) = amounts_for_liquidity(tick, &sqrt_price, m.lower, m.upper, &Big::from_u128(m.delta.unsigned_abs())).unwrap();
        assert_eq!((a0.to_u128().unwrap() as i128, a1.to_u128().unwrap() as i128), principal, "{hash}");
        let paid = position_transfers(&c["receipt"], WALLET).unwrap();
        assert_eq!((principal.0 + paid.usdc, principal.1 + paid.nock), fees, "{hash}");
        let (status, error, detail) = refused(c).await;
        assert_eq!((status, error.as_str()), (422, "NOT_A_CLAIM"));
        assert!(detail.contains("the wallet pays out token"), "{detail}");
    }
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

// ---------------------------------------------------------------- what the answer states

#[tokio::test]
async fn test_the_answer_states_the_principal_and_its_evidence() {
    let v = verify(case(DEEP)).await.unwrap();
    let answer = recorded_answer(vec![], 0, vec![], principal_json(&v.principal_excluded, v.principal_evidence.as_ref()), v.left_out.as_ref());
    let evidence = json!({
        "position_id": "uniswap-v4:base:3244701",
        "pool_id": UNISWAP_V4_USDC_NOCK_3PCT_ID,
        "tick_lower": 275400,
        "tick_upper": 276300,
        "liquidity_removed": "13661212735329633",
        "swap": {
            "tx_hash": "0x7f797b6e8e97c19cbe3022746bb8f70eb8753139d4b249890c151a3b95697339",
            "block_number": 66152726,
            "log_index": 16,
            "sqrt_price_x96": "78964564555057089126746748997634396",
            "tick": 276257,
            "usdc_per_nock": "0.0100668750",
        },
        "statement": "Principal is what the pool returns for the 13661212735329633 liquidity withdrawn from ticks 275400 to 276300 of NFT #3244701, computed at 0.0100668750 USDC per NOCK (tick 276257), the price the pool's last swap before the withdrawal left it at: transaction 0x7f797b6e8e97c19cbe3022746bb8f70eb8753139d4b249890c151a3b95697339, block 66152726, log 16, rounded down as the pool rounds it. The fees are what the wallet received less that.",
    });
    let row = |symbol: &str, address: &str, amount: &str| json!({ "token_symbol": symbol, "token_address": address, "amount_human": amount, "evidence": evidence });
    assert_eq!(
        answer["principal_excluded"],
        json!([row("USDC", USDC_BASE_LC, "29.183036"), row("NOCK", NOCK_BASE_LC, "57132.5711385678033828")])
    );
    assert!(answer.get("left_out").is_none());
    assert_eq!(v.transfers.iter().map(|t| (t.token_symbol.as_str(), t.amount_human.as_str())).collect::<Vec<_>>(), vec![("USDC", "0.498755"), ("NOCK", "1813.5693231175600713")]);

    // One token only: no swap, and the reason.
    let e = verify(case(ONLY_USDC)).await.unwrap().principal_evidence.unwrap();
    assert_eq!(e.swap, None);
    assert!(e.statement.contains("no NOCK came out and the range was therefore entirely in USDC"), "{}", e.statement);
    let e = verify(case(WITHDRAWALS[8].0)).await.unwrap().principal_evidence.unwrap();
    assert!(e.swap.is_none() && e.statement.contains("no USDC came out and the range was therefore entirely in NOCK"), "{}", e.statement);

    // A refusal for principal alone states the evidence too.
    let (_, body) = verify(case(NO_FEES)).await.unwrap_err();
    let swap = &body["principal_excluded"][1]["evidence"]["swap"];
    assert_eq!((swap["block_number"].as_i64(), swap["log_index"].as_i64()), (Some(62_213_722), Some(16)));
}

#[tokio::test]
async fn test_a_repeat_does_not_say_that_the_principal_is_in_the_ledger() {
    let v = verify(case(DEEP)).await.unwrap();
    let principal = principal_json(&v.principal_excluded, v.principal_evidence.as_ref());
    let answer = already_recorded_answer(2, principal.clone(), v.left_out.as_ref());
    assert_eq!(
        answer,
        json!({
            "error": "ALREADY_RECORDED",
            "detail": "The fees of this transaction are already in the ledger; nothing changed. The principal it returned is not in the ledger.",
            "skipped": 2,
            "principal_excluded": principal,
        })
    );
}

// ---------------------------------------------------------------- the price: refusals

#[tokio::test]
async fn test_a_node_that_refuses_or_cannot_be_read_records_nothing() {
    let answers = [
        (json!({ "jsonrpc": "2.0", "id": 1, "error": { "code": -32701, "message": "exceed maximum block range: 50000" } }), "the node refused: "),
        (json!({ "jsonrpc": "2.0", "id": 1, "result": null }), "no result list"),
        (json!({ "jsonrpc": "2.0", "id": 1 }), "neither a result nor an error"),
    ];
    for (answer, why) in answers {
        let (status, error, detail) = refused(altered(DEEP, |c| c["pool_logs"]["answer"] = answer.clone())).await;
        assert_eq!((status, error.as_str()), (503, "POOL_PRICE_UNREADABLE"), "{detail}");
        assert!(detail.contains(why) && detail.contains("66117014 to 66162013") && detail.ends_with("; nothing recorded"), "{detail}");
    }
    // The node's own words are kept.
    let (_, _, detail) = refused(altered(DEEP, |c| c["pool_logs"]["answer"] = json!({ "error": { "code": -32701, "message": "exceed maximum block range: 50000" } }))).await;
    assert!(detail.contains("exceed maximum block range"), "{detail}");
}

#[tokio::test]
async fn test_an_answer_that_stops_short_of_the_withdrawal_is_not_believed() {
    // ALTERED: a node behind the withdrawal's block answers with what it has, and no error.
    let (status, error, detail) = refused(altered(DEEP, |c| pool_logs_mut(c).retain(|l| !(is_modify(l) && l["transactionHash"] == DEEP)))).await;
    assert_eq!((status, error.as_str()), (503, "POOL_PRICE_UNREADABLE"));
    assert!(detail.contains("does not hold the withdrawal itself"), "{detail}");
}

#[tokio::test]
async fn test_an_answer_with_a_log_that_was_not_asked_for_is_refused() {
    type Change = fn(&mut Value);
    let changes: [(Change, &str); 4] = [
        (|l| l["address"] = json!(SOMEONE), "not one that was asked for"),
        (|l| l["topics"][1] = json!(UNISWAP_V4_USDC_NOCK_15PCT_ID), "not one that was asked for"),
        (|l| l["blockNumber"] = json!("0x1"), "not one that was asked for"),
        (|l| l["removed"] = json!(true), "reorganisation"),
    ];
    for (change, why) in changes {
        let (status, error, detail) = refused(altered(DEEP, |c| change(&mut pool_logs_mut(c)[0]))).await;
        assert_eq!((status, error.as_str()), (503, "POOL_PRICE_UNREADABLE"));
        assert!(detail.contains(why), "{detail}");
    }
    // A swap whose data cannot be read is no evidence.
    let i = swap_index(&case(DEEP));
    not_separable(altered(DEEP, |c| pool_logs_mut(c)[i]["data"] = json!("0x")), "the price log could not be read").await;
}

#[tokio::test]
async fn test_the_search_for_a_swap_is_bounded() {
    // ALTERED: no swap in the recorded window, and none in the older ones.
    let quiet = altered(DEEP, |c| pool_logs_mut(c).retain(is_modify));
    let (answer, asked) = verify_with(quiet.clone(), nothing_older()).await;
    let (status, body) = answer.unwrap_err();
    assert_eq!((status.as_u16(), body["error"].as_str()), (422, Some("PRINCIPAL_NOT_SEPARABLE")));
    let detail = body["detail"].as_str().unwrap();
    assert!(detail.contains("no swap of pool") && detail.contains("blocks 65982014 to 66162013"), "{detail}");
    let windows: Vec<_> = asked.iter().map(|f| (hex_of(&f["fromBlock"]), hex_of(&f["toBlock"]))).collect();
    let end = 66_162_013;
    assert_eq!(windows, (0..4).map(|i| (end - 45_000 * (i + 1) + 1, end - 45_000 * i)).collect::<Vec<_>>());

    // ALTERED: the same swap, moved into the window before. It is found there and used.
    let real = case(DEEP);
    let mut swap = real["pool_logs"]["answer"]["result"][swap_index(&real)].clone();
    swap["blockNumber"] = json!(format!("0x{:x}", end - 45_000));
    let (answer, asked) = verify_with(quiet, json!({ "jsonrpc": "2.0", "id": 1, "result": [swap] })).await;
    let v = answer.unwrap();
    assert_eq!((raw_of(&v.transfers, "USDC"), raw_of(&v.transfers, "NOCK")), WITHDRAWALS[5].3);
    assert_eq!(v.principal_evidence.unwrap().swap.unwrap().block_number, end - 45_000);
    assert_eq!(asked.len(), 2);

    // A refusal in an older window is a refusal, not "no swap".
    let quiet = altered(DEEP, |c| pool_logs_mut(c).retain(is_modify));
    let (answer, _) = verify_with(quiet, json!({ "error": { "code": 4444, "message": "pruned history unavailable" } })).await;
    let (status, body) = answer.unwrap_err();
    assert_eq!((status.as_u16(), body["error"].as_str()), (503, Some("POOL_PRICE_UNREADABLE")));
}

#[tokio::test]
async fn test_only_a_swap_before_the_withdrawals_own_event_prices_it() {
    let real = case(DEEP);
    let w = read_v4_withdrawal(&real["receipt"], WALLET).unwrap().unwrap();
    let i = swap_index(&real);
    // ALTERED: a swap in the withdrawal's block, at another price (the pool's first recorded one).
    let at = |log_index: i64| {
        altered(DEEP, |c| {
            let mut other = pool_logs_mut(c).iter().find(|l| !is_modify(l)).unwrap().clone();
            assert_ne!(other, pool_logs_mut(c)[i]);
            other["blockNumber"] = json!(format!("0x{:x}", w.block));
            other["logIndex"] = json!(format!("0x{log_index:x}"));
            pool_logs_mut(c).push(other);
        })
    };
    // After it: not used.
    let v = verify(at(w.modify.log_index + 1)).await.unwrap();
    assert_eq!((raw_of(&v.transfers, "USDC"), raw_of(&v.transfers, "NOCK")), WITHDRAWALS[5].3);
    // Before it: used, and that price does not fit what was paid.
    not_separable(at(w.modify.log_index - 1), "evidence_inconsistent").await;
}

#[tokio::test]
async fn test_principal_above_what_was_received_is_refused() {
    // ALTERED: one raw unit less paid, in either token, on the withdrawal without fees.
    for token in [USDC_BASE_LC, NOCK_BASE_LC] {
        let short = altered(NO_FEES, |c| {
            let data = &mut transfer_mut(c, token)["data"];
            let amount = u128::from_str_radix(data.as_str().unwrap().trim_start_matches("0x"), 16).unwrap();
            *data = json!(format!("0x{:064x}", amount - 1));
        });
        not_separable(short, "more than the").await;
    }
    // ALTERED: the price moved by 0.1% either way, on the withdrawal without fees.
    let i = swap_index(&case(NO_FEES));
    for (up, down) in [(1001, 1000), (999, 1000)] {
        let moved = altered(NO_FEES, |c| {
            let data = pool_logs_mut(c)[i]["data"].as_str().unwrap().to_string();
            let price = Big::from_hex(&data[2 + 2 * 64..2 + 3 * 64]).unwrap().mul_div(&Big::from_u128(up), &Big::from_u128(down));
            let word = format!("{:064x}", price.to_u128().unwrap());
            pool_logs_mut(c)[i]["data"] = json!(format!("{}{word}{}", &data[..2 + 2 * 64], &data[2 + 3 * 64..]));
        });
        not_separable(moved, "more than the").await;
    }
}

// ---------------------------------------------------------------- the receipt: refusals

#[tokio::test]
async fn test_a_withdrawal_that_is_not_alone_in_its_transaction_is_refused() {
    // Every receipt here is ALTERED from the deep rung's.
    let real = case(DEEP);
    let pool_swap = real["pool_logs"]["answer"]["result"][swap_index(&real)].clone();
    let another = |token: &str, from: &str, to: &str| {
        altered(DEEP, |c| {
            let mut t = transfer_mut(c, USDC_BASE_LC).clone();
            t["address"] = json!(token);
            t["topics"][1] = topic_of(from);
            t["topics"][2] = topic_of(to);
            logs_mut(c).push(t);
        })
    };
    not_separable(altered(DEEP, |c| c["receipt"]["from"] = json!(SOMEONE)), "did not send").await;
    not_separable(
        altered(DEEP, |c| {
            let m = modify_mut(c).clone();
            logs_mut(c).push(m);
        }),
        "2 ModifyLiquidity events",
    )
    .await;
    not_separable(altered(DEEP, |c| logs_mut(c).push(pool_swap.clone())), "also swaps").await;
    not_separable(altered(DEEP, |c| modify_mut(c)["topics"][2] = topic_of(SOMEONE)), "not removed through the Uniswap v4 position manager").await;
    not_separable(altered(DEEP, |c| modify_mut(c)["topics"][1] = json!(format!("0x{}", "ab".repeat(32)))), "is not a USDC/NOCK pool NockNock knows").await;
    not_separable(altered(DEEP, |c| modify_mut(c)["data"] = json!("0x")), "could not be read").await;
    // The pool pays someone else, or someone else pays the wallet.
    not_separable(another(USDC_BASE_LC, V4_POOL_MANAGER_BASE, SOMEONE), "address other than the wallet").await;
    not_separable(another(USDC_BASE_LC, SOMEONE, WALLET), "not the pool paying the wallet").await;
    not_separable(another(WETH_BASE, V4_POOL_MANAGER_BASE, WALLET), "not the pool paying the wallet").await;
    // The wallet pays the pool.
    not_separable(another(NOCK_BASE_LC, WALLET, V4_POOL_MANAGER_BASE), "not the pool paying the wallet").await;
    // Paid nothing at all.
    let (status, error, _) = refused(altered(DEEP, |c| logs_mut(c).retain(is_modify))).await;
    assert_eq!((status, error.as_str()), (422, "NO_TRACKED_TRANSFERS"));
    // An amount that does not fit.
    not_separable(altered(DEEP, |c| transfer_mut(c, NOCK_BASE_LC)["data"] = json!(format!("0x{}", "f".repeat(64)))), "could not be read").await;
    // WETH unwrapped by the position manager, which the ledger would book as ETH.
    let unwrap = altered(DEEP, |c| {
        let mut l = transfer_mut(c, USDC_BASE_LC).clone();
        l["address"] = json!(WETH_BASE);
        l["topics"] = json!([WETH_WITHDRAWAL_TOPIC, topic_of(UNISWAP_V4_POSM_BASE)]);
        logs_mut(c).push(l);
    });
    not_separable(unwrap, "not exactly what the pool paid").await;
}

#[tokio::test]
async fn test_a_withdrawal_that_sends_eth_is_not_a_claim() {
    let (status, error, _) = refused(altered(DEEP, |c| c["value"] = json!("0x1"))).await;
    assert_eq!((status, error.as_str()), (422, "NOT_A_CLAIM"));
}

#[tokio::test]
async fn test_a_withdrawal_that_cannot_be_dated_is_refused() {
    for hash in [DEEP, ONLY_USDC] {
        let (status, error, detail) = refused(altered(hash, |c| c["block_timestamp"] = Value::Null)).await;
        assert_eq!((status, error.as_str()), (503, "RPC_UNAVAILABLE"), "{detail}");
        let (answer, asked) = verify_with(altered(hash, |c| c["receipt"]["blockNumber"] = Value::Null), nothing_older()).await;
        let (status, body) = answer.unwrap_err();
        assert_eq!((status.as_u16(), body["error"].as_str()), (503, Some("RPC_UNAVAILABLE")));
        assert!(body["detail"].as_str().unwrap().contains("no block number") && asked.is_empty());
    }
}

#[tokio::test]
async fn test_a_gauges_aero_beside_a_v4_withdrawal_is_still_booked_alone() {
    // ALTERED: the real claim event and AERO mint of another transaction are added.
    let gauges: Value = serde_json::from_str(include_str!("../testdata/harvest/gauge_rewards_2026-12.json")).unwrap();
    let claim = gauges["cases"].as_array().unwrap().iter().find(|c| c["kind"] == "accepted").unwrap();
    let aero = merge_harvest_transfers(parse_harvest_transfers(&claim["receipt"], WALLET)).unwrap();
    let both = altered(DEEP, |c| logs_mut(c).extend(logs_of(&claim["receipt"]).iter().cloned()));
    let v = verify(both).await.unwrap();
    assert_eq!(v.transfers, aero);
    let left = v.left_out.unwrap();
    assert_eq!(left.code, "PRINCIPAL_NOT_SEPARABLE");
    assert!(left.legs.iter().any(|l| l.amount_human.as_deref() == Some("29.681791")), "{:?}", left.legs);
    assert_eq!(v.principal_evidence, None);
}

#[test]
fn test_a_claim_or_a_deposit_is_not_read_as_a_withdrawal() {
    // Real: a v4 fee claim (delta zero) and a v4 mint.
    for (file, delta_is_zero) in [("0x1125481eb9", true), ("0xd959cc8388", false)] {
        let text = std::fs::read_to_string(format!("{}/testdata/records/receipt_{file}.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let receipt: Value = serde_json::from_str(&text).unwrap();
        let m = logs_of(&receipt).iter().find(|l| is_modify(l)).and_then(read_modify).unwrap().unwrap();
        assert_eq!(m.delta == 0, delta_is_zero);
        assert_eq!(read_v4_withdrawal(&receipt, WALLET), Ok(None), "{file}");
    }
}

// The whole route against a real table: `NOCKNOCK_SCRATCH_DATABASE_URL=postgres://…_scratch
// cargo test scratch_database -- --ignored --test-threads=1`.
#[tokio::test]
#[ignore = "needs NOCKNOCK_SCRATCH_DATABASE_URL (a scratch PostgreSQL; the migrations are applied to it)"]
async fn test_a_v4_withdrawal_against_a_scratch_database() {
    let state = super::tests_gauge_reward::scratch_state().await;
    let post = |c: Value| {
        let state = &state;
        async move {
            let req = RecordHarvestRequest { platform: "uniswap-v4".to_string(), tx_hash: c["tx_hash"].as_str().unwrap().to_string() };
            let resp = record_harvest_from(state, &serve(c, nothing_older()).await.0, WALLET, &req).await;
            let status = resp.status().as_u16();
            let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20).await.unwrap();
            (status, serde_json::from_slice::<Value>(&bytes).unwrap())
        }
    };
    let clean = || sqlx::query("DELETE FROM harvest_events WHERE tx_hash = ANY($1)").bind(vec![DEEP.to_string(), NO_FEES.to_string()]).execute(&state.db);
    let rows = || async {
        sqlx::query("SELECT token_symbol, amount_raw, block_number, confirmed_at FROM harvest_events WHERE tx_hash = ANY($1) ORDER BY id")
            .bind(vec![DEEP.to_string(), NO_FEES.to_string()])
            .fetch_all(&state.db)
            .await
            .unwrap()
            .iter()
            .map(|r| (r.get::<String, _>("token_symbol"), r.get::<String, _>("amount_raw"), r.get::<i64, _>("block_number"), r.get::<DateTime<Utc>, _>("confirmed_at").timestamp()))
            .collect::<Vec<_>>()
    };
    clean().await.unwrap();

    // Refused, or principal alone: no row.
    let refusing = altered(DEEP, |c| c["pool_logs"]["answer"] = json!({ "error": { "code": 4444, "message": "pruned history unavailable" } }));
    assert_eq!(post(refusing).await.0, 503);
    let (status, body) = post(case(NO_FEES)).await;
    assert_eq!((status, body["error"].as_str()), (422, Some("PRINCIPAL_ONLY")));
    assert!(rows().await.is_empty());

    // The fees, and nothing of the principal.
    let (status, body) = post(case(DEEP)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["principal_excluded"][0]["evidence"]["swap"]["block_number"], 66152726);
    let at = hex_of(&case(DEEP)["block_timestamp"]);
    let expected = vec![("USDC".to_string(), "498755".to_string(), 66162013, at), ("NOCK".to_string(), "18135693231175600713".to_string(), 66162013, at)];
    assert_eq!(rows().await, expected);

    // Again: nothing changes, and the answer does not say that the principal is in the ledger.
    let (status, body) = post(case(DEEP)).await;
    assert_eq!((status, body["error"].as_str()), (409, Some("ALREADY_RECORDED")));
    assert!(body["detail"].as_str().unwrap().contains("principal") && body["principal_excluded"][0]["amount_human"] == "29.183036", "{body}");
    assert_eq!(rows().await, expected);
    clean().await.unwrap();
}
