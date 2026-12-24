//! Range records from receipts (#188), on real receipts and Swap logs of Base
//! (`testdata/records/`, see its README). Expected raw amounts were computed separately, in
//! Python integers, from the same receipts. A receipt a test alters is said to be assembled.
use crate::mint_math::{amounts_for_burn, amounts_for_liquidity, Big};
use crate::records::*;
use crate::records_range::*;
use crate::*;
use std::collections::HashSet;

const WALLET: &str = "0xee114cc97ec5adeb34ba5645e315b497d8487a45";
const POOL: &str = UNISWAP_V4_USDC_NOCK_3PCT_ID;
/// The claim of #3249844 that issue #188's figure leaves out.
const CLAIM: &str = "0x1125481eb9b2397d248f526c2bd2400643b4d7cb2fa7a93bd6ee684f2bc06368";
/// The two-sided withdrawals: (block, hash, index of its evidence in swap_logs.json, window).
const TWO_SIDED: [(i64, &str, usize, &str); 3] = [
    (62_214_452, "0xf3a561a72f674645b204d98b228a89cdaf1dc5b56b616d490271c5bc8f9992e4", 1, "62169453_62214452"),
    (63_626_575, "0x77fbba67cf53ac18902c36799044620dfd2fef283d8a5de4bd76f05168f8e726", 2, "63581576_63626575"),
    (66_162_013, "0x3e392c317c2f9884f90414f037ff9b38566639241234869a0aec1a5a92e824da", 3, "66117014_66162013"),
];
const FIRST_LADDER: [u64; 4] = [3244699, 3244700, 3244701, 3249844];
const SECOND_LADDER: [u64; 3] = [3356084, 3356093, 3356096];

fn load(name: &str) -> serde_json::Value {
    let path = format!("{}/testdata/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn receipt(prefix: &str) -> serde_json::Value {
    load(&format!("records/receipt_{prefix}.json"))
}

fn read(r: serde_json::Value) -> RecordReceipt {
    RecordReceipt::read(r).unwrap()
}

/// Every receipt file, by name.
fn all_files() -> Vec<(String, RecordReceipt)> {
    let dir = format!("{}/testdata/records", env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with("receipt_"))
        .collect();
    names.sort();
    names.into_iter().map(|n| (n.clone(), read(load(&format!("records/{n}"))))).collect()
}

fn all() -> Vec<RecordReceipt> {
    all_files().into_iter().map(|(_, r)| r).collect()
}

fn swaps() -> Vec<serde_json::Value> {
    load("records/swap_logs.json").as_array().unwrap().clone()
}

/// The three price logs, each held for the withdrawal it prices.
fn evidence() -> PriceEvidence {
    let s = swaps();
    TWO_SIDED.iter().map(|(_, tx, i, _)| (tx.to_string(), Ok(s[*i].clone()))).collect()
}

/// `cost_basis.opening.as_of` of the plan (#188).
fn as_of() -> DateTime<Utc> {
    "2026-11-21T02:30:00Z".parse().unwrap()
}

fn build_with(receipts: &[RecordReceipt], evidence: &PriceEvidence, plan: &HashSet<String>) -> Records {
    build(receipts, &RecordInputs { wallet: WALLET, opening_as_of: Some(as_of()), plan_hashes: plan, evidence })
}

fn records() -> Records {
    build_with(&all(), &evidence(), &HashSet::new())
}

fn of(r: &Records, id: u64) -> &RangeRecord {
    r.ranges.iter().find(|x| x.nft_id == id).unwrap_or_else(|| panic!("no record of #{id}"))
}

fn legs(usdc: i128, nock: i128) -> Legs {
    Legs { usdc, nock }
}

fn totals_of(r: &Records, ids: &[u64]) -> RangeTotals {
    range_totals(&r.ranges.iter().filter(|x| ids.contains(&x.nft_id)).cloned().collect::<Vec<_>>())
}

fn sum(t: &RangeTotal) -> (i128, i128, &str) {
    let n = t.net.unwrap();
    (n.usdc, n.nock, t.avg_usd.as_deref().unwrap())
}

/// #3163450's mint, block 53,008,241, from the position scan's recorded answers.
fn mint_3163450() -> RecordReceipt {
    let f = load("position_detect/chain_fixture.json");
    let responses = f["operator"]["responses"].as_object().unwrap();
    let r = responses.values().find(|v| v["result"]["blockNumber"] == "0x328d771" && v["result"]["logs"].is_array());
    read(r.expect("the mint of #3163450")["result"].clone())
}

/// The one ModifyLiquidity log of a receipt.
fn modify_log(r: &mut serde_json::Value) -> &mut serde_json::Value {
    r["logs"].as_array_mut().unwrap().iter_mut().find(|l| l["topics"][0] == V4_MODIFY_LIQUIDITY_TOPIC).unwrap()
}

#[test]
fn test_the_record_fixtures_are_the_receipts_their_names_say() {
    let files = all_files();
    assert_eq!(files.len(), 97);
    for (name, r) in &files {
        assert_eq!(name, &format!("receipt_{}.json", &r.tx_hash[..12]));
        assert!(logs_of(&r.receipt).iter().all(|l| l["transactionHash"] == r.tx_hash.as_str()), "{name}");
    }
    assert_eq!(files.iter().filter(|(_, r)| r.receipt["from"] == WALLET).count(), 90);
    let places: Vec<_> = swaps().iter().map(|l| (hex_field(l, "blockNumber").unwrap(), hex_field(l, "logIndex").unwrap())).collect();
    assert_eq!(places, [(61459096, 30), (62213722, 16), (63601273, 76), (66152726, 16), (70885401, 35), (71260970, 89)]);
}

#[test]
fn test_the_receipts_state_their_own_block_time() {
    // The oldest ladder mint's block header is not served by the public node any more.
    let mint = read(receipt("0xd959cc8388"));
    assert_eq!(mint.at.unwrap().to_rfc3339(), "2026-11-21T15:29:14+00:00");
    assert!(all().iter().all(|r| r.at.is_some()));
    // Assembled: one log without a time, one that disagrees, and no log at all.
    let mut missing = mint.receipt.clone();
    missing["logs"][1].as_object_mut().unwrap().remove("blockTimestamp");
    assert_eq!(receipt_log_time(&missing), None);
    let mut differs = mint.receipt.clone();
    differs["logs"][1]["blockTimestamp"] = json!("0x6b01b8cb");
    assert_eq!(receipt_log_time(&differs), None);
    let mut empty = mint.receipt.clone();
    empty["logs"] = json!([]);
    assert_eq!(receipt_log_time(&empty), None);
    // A record whose first time is unknown is listed and not counted.
    let mut set: Vec<RecordReceipt> = all().into_iter().filter(|r| r.tx_hash != mint.tx_hash).collect();
    set.push(read(missing));
    let r = build_with(&set, &evidence(), &HashSet::new());
    let cap = of(&r, 3244699);
    assert!(!cap.with_fees.counted && cap.not_counted[0].starts_with("the time of its first receipt is not known"), "{:?}", cap.not_counted);
}

#[test]
fn test_the_seven_rungs_to_the_raw_unit() {
    let r = records();
    // NFT, USDC and NOCK with fees, average, USDC and NOCK principal only, average.
    let rows: [(u64, i128, i128, &str, i128, i128, &str); 6] = [
        (3244699, 19_054_933, 15_082_353_238_921_644_651, "0.012634", 19_312_286, 14_441_184_629_629_341_249, "0.013373"),
        (3244701, 599_838_209, 589_461_404_616_853_634_541, "0.010176", 600_336_964, 571_325_711_385_678_033_828, "0.010508"),
        (3249844, 45_434_586, 33_292_371_307_937_504_581, "0.013647", 47_140_894, 31_123_584_157_257_894_777, "0.015146"),
        (3356084, 36_330_000, 31_136_197_611_317_322_336, "0.011668", 36_330_000, 30_202_111_682_977_802_666, "0.012029"),
        (3356093, 36_330_000, 32_645_508_443_103_066_612, "0.011129", 36_330_000, 31_666_143_189_809_974_614, "0.011473"),
        (3356096, 205_920_000, 202_460_878_916_496_990_727, "0.010171", 205_920_000, 196_387_052_549_002_081_005, "0.010485"),
    ];
    for (id, fu, fn_, favg, pu, pn, pavg) in rows {
        let x = of(&r, id);
        assert!(x.closed && x.complete && x.not_counted.is_empty(), "#{id}: {:?}", x.not_counted);
        for (got, u, n, avg) in [(&x.with_fees, fu, fn_, favg), (&x.principal_only, pu, pn, pavg)] {
            assert_eq!(got.net, Some(legs(u, n)), "#{id}");
            assert_eq!(format!("{:.6}", got.avg_usd.as_deref().unwrap().parse::<f64>().unwrap()), avg, "#{id}");
            assert!(got.counted && got.reason.is_none(), "#{id}");
        }
    }
    // #3244700 came back as USDC, one raw unit short: it bought nothing and is not counted.
    let near = of(&r, 3244700);
    assert!(near.closed && near.complete && near.not_counted.is_empty());
    for got in [&near.with_fees, &near.principal_only] {
        assert_eq!(got.net, Some(legs(1, 0)));
        assert!(!got.counted && got.avg_usd.is_none());
        assert_eq!(got.reason.as_deref(), Some("it did not spend USDC to buy NOCK"));
    }
}

#[test]
fn test_a_withdrawn_range_that_sold_is_closed_and_not_counted() {
    // #3372643 went in with USDC and NOCK and came back as USDC alone in block 71,454,846.
    let r = records();
    let x = of(&r, 3372643);
    assert!(x.closed && x.complete && x.not_counted.is_empty(), "{:?}", x.not_counted);
    assert_eq!((x.paid_in, x.withdrawn, x.claimed), (legs(517_832, 2_737_796_627_158_856_090), legs(3_484_131, 0), legs(0, 0)));
    // One-sided, so the principal needs no price: 3.395142 of the 3.484131 USDC.
    for (got, usdc) in [(&x.with_fees, -2_966_299), (&x.principal_only, -2_877_310)] {
        assert_eq!(got.net, Some(legs(usdc, -2_737_796_627_158_856_090)));
        assert!(!got.counted && got.avg_usd.is_none());
        assert_eq!(got.reason.as_deref(), Some("it did not spend USDC to buy NOCK"));
    }
    // It enters no total: they are the same without its receipts.
    let own: HashSet<&str> = x.receipts.iter().map(|y| y.tx_hash.as_str()).collect();
    let without: Vec<RecordReceipt> = all().into_iter().filter(|y| !own.contains(y.tx_hash.as_str())).collect();
    assert_eq!((own.len(), &build_with(&without, &evidence(), &HashSet::new()).range_totals), (2, &r.range_totals));
}

#[test]
fn test_the_ladder_totals_with_fees_and_principal_only() {
    let r = records();
    let first = totals_of(&r, &FIRST_LADDER);
    assert_eq!(sum(&first.with_fees), (664_327_728, 637_836_129_163_712_783_773, "0.01041534"));
    assert_eq!(sum(&first.principal_only), (666_790_144, 616_890_480_172_565_269_854, "0.01080889"));
    assert_eq!(first.with_fees.counted, [3244699, 3244701, 3249844]);
    let second = totals_of(&r, &SECOND_LADDER);
    assert_eq!(sum(&second.with_fees), (278_580_000, 266_242_584_970_917_379_675, "0.01046339"));
    assert_eq!(sum(&second.principal_only), (278_580_000, 258_255_307_421_789_858_285, "0.01078700"));
    // The totals of the whole wallet are those two: nothing else in the receipts counts.
    assert_eq!(sum(&r.range_totals.with_fees), (942_907_728, 904_078_714_134_630_163_448, "0.01042949"));
    assert_eq!(sum(&r.range_totals.principal_only), (945_370_144, 875_145_787_594_355_128_139, "0.01080243"));
    assert_eq!(r.range_totals.with_fees.counted, r.range_totals.principal_only.counted);
    assert_eq!(r.range_totals.with_fees.counted.len(), 6);
}

#[test]
fn test_issue_188s_figure_is_the_set_without_one_claim() {
    // The claim of block 61,780,622 is on the chain and not in the issue's 664.45 USDC for
    // 63,664.90 NOCK. Every receipt of the NFT counts.
    let without: Vec<RecordReceipt> = all().into_iter().filter(|r| r.tx_hash != CLAIM).collect();
    let r = build_with(&without, &evidence(), &HashSet::new());
    let t = totals_of(&r, &FIRST_LADDER);
    let n = t.with_fees.net.unwrap();
    assert_eq!((n.usdc, n.nock), (664_445_986, 636_649_048_642_218_854_044));
    // Claims are no part of the principal: that reading does not move.
    assert_eq!(t.principal_only, totals_of(&records(), &FIRST_LADDER).principal_only);
}

#[test]
fn test_a_burn_rounds_down_and_a_mint_rounds_up() {
    // #3244700: 111.090000 USDC paid for the liquidity, 111.089999 returned for the same.
    let l = Big::from_u128(1_126_422_639_810_375);
    let above = (273_599, Big::zero()); // under the lower tick: all USDC
    let up = amounts_for_liquidity(above.0, &above.1, 273_600, 275_400, &l).unwrap();
    let down = amounts_for_burn(above.0, &above.1, 273_600, 275_400, &l).unwrap();
    assert_eq!((up.0.to_u128(), up.1.to_u128()), (Some(111_090_000), Some(0)));
    assert_eq!((down.0.to_u128(), down.1.to_u128()), (Some(111_089_999), Some(0)));
    // #3249844 in range: rounded up, the principal is one unit of each token more than the
    // withdrawal paid; rounded down, it is what it paid.
    let l = Big::from_u128(1_029_477_410_647_347);
    let sqrt_p = Big::from_u128(65_584_989_778_190_584_403_902_892_465_561_600);
    let up = amounts_for_liquidity(272_544, &sqrt_p, 271_800, 273_600, &l).unwrap();
    let down = amounts_for_burn(272_544, &sqrt_p, 271_800, 273_600, &l).unwrap();
    assert_eq!((up.0.to_u128(), up.1.to_u128()), (Some(63_949_107), Some(31_123_584_157_257_894_778)));
    assert_eq!((down.0.to_u128(), down.1.to_u128()), (Some(63_949_106), Some(31_123_584_157_257_894_777)));
    assert_eq!(of(&records(), 3249844).withdrawn, legs(63_949_106, 31_123_584_157_257_894_777));
}

#[test]
fn test_a_one_sided_withdrawal_needs_no_price() {
    // With no price log at all the one-sided rungs read as before; the three two-sided ones
    // are blank with the reason, and so is a principal-only total that would omit them.
    let (none, full) = (build_with(&all(), &PriceEvidence::new(), &HashSet::new()), records());
    for id in [3244700, 3356084, 3356093, 3356096] {
        assert_eq!(of(&none, id), of(&full, id), "#{id}");
    }
    for (id, block) in [(3249844, 62_214_452), (3244699, 63_626_575), (3244701, 66_162_013)] {
        let p = &of(&none, id).principal_only;
        assert_eq!((p.net, p.avg_usd.as_deref(), p.counted), (None, None, false));
        assert_eq!(p.reason, Some(format!("pool price before block {block} not read yet")));
        assert_eq!(of(&none, id).with_fees, of(&full, id).with_fees);
    }
    assert_eq!(none.range_totals.with_fees, full.range_totals.with_fees);
    let t = &none.range_totals.principal_only;
    assert!(t.net.is_none() && t.counted.is_empty());
    assert!(t.blank_reason.as_deref().unwrap().contains("#3249844: pool price before block 62214452 not read yet"));
    // The rule agrees with the pool's real price before each of the four.
    let s = swaps();
    for (id, i) in [(3244700, 0), (3356084, 4), (3356093, 4), (3356096, 5)] {
        let x = of(&full, id);
        let w = words_of(&s[i]);
        let (tick, sqrt_p) = (parse_hex_word_i32(&w[4]).unwrap(), Big::from_hex(&w[2]).unwrap());
        let l = Big::from_u128(x.receipts.last().unwrap().liquidity_delta.unsigned_abs());
        let (u, n) = amounts_for_burn(tick, &sqrt_p, x.tick_lower, x.tick_upper, &l).unwrap();
        let back = legs(u.to_u128().unwrap() as i128, n.to_u128().unwrap() as i128);
        let net = x.principal_only.net.unwrap();
        assert_eq!((x.paid_in.usdc - back.usdc, back.nock - x.paid_in.nock), (net.usdc, net.nock), "#{id}");
    }
}

#[test]
fn test_the_price_log_is_the_pools_last_swap_in_the_recorded_windows() {
    let s = swaps();
    for (block, tx, i, window) in TWO_SIDED {
        let logs = load(&format!("records/eth_getLogs_swaps_{window}.json"))["result"].as_array().unwrap().clone();
        let r = receipt(&tx[..12]);
        let at = logs_of(&r).iter().find(|l| l["topics"][0] == V4_MODIFY_LIQUIDITY_TOPIC).map(|l| hex_field(l, "logIndex").unwrap()).unwrap();
        assert_eq!(last_swap_before(&logs, POOL, (block, at)), Some(&s[i]), "{window}");
        assert_eq!(last_swap_before(&logs, UNISWAP_V4_USDC_NOCK_15PCT_ID, (block, at)), None);
    }
    // The place is (block, log index): the log itself is not before itself, and one index on it is.
    let (block, index) = (62_213_722, 16);
    assert_eq!(last_swap_before(&s[1..2], POOL, (block, index)), None);
    assert_eq!(last_swap_before(&s[1..2], POOL, (block, index + 1)), Some(&s[1]));
}

#[test]
fn test_price_evidence_that_does_not_fit_blanks_the_reading() {
    let s = swaps();
    let deep = TWO_SIDED[2].1;
    let reason = |log: std::result::Result<serde_json::Value, String>| {
        let mut e = evidence();
        e.insert(deep.to_string(), log);
        let r = build_with(&all(), &e, &HashSet::new());
        let x = of(&r, 3244701).clone();
        assert!(x.principal_only.net.is_none() && !x.principal_only.counted);
        assert!(x.with_fees.counted, "with fees needs no price");
        assert!(r.range_totals.principal_only.net.is_none());
        x.principal_only.reason.unwrap()
    };
    // An older swap of the same pool, from when the range was still all USDC.
    assert!(reason(Ok(s[2].clone())).starts_with("evidence_inconsistent: the liquidity withdrawn in block 66162013 was worth 629.5"));
    // A swap after the withdrawal.
    assert_eq!(reason(Ok(s[4].clone())), "evidence_inconsistent: the price log is not before the withdrawal");
    // Assembled: the right log with another pool's id.
    let mut other = s[3].clone();
    other["topics"][1] = json!(UNISWAP_V4_USDC_NOCK_15PCT_ID);
    assert_eq!(reason(Ok(other)), "evidence_inconsistent: the price log is not a swap of this range's pool");
    // The node's refusal, in its words.
    let words = "Archive requests require a personal token";
    assert_eq!(reason(Err(words.to_string())), format!("pool price before block 66162013 not read: {words}"));
}

#[test]
fn test_a_receipt_that_is_not_the_ranges_alone_is_not_separable() {
    // Real: a mint that swaps in the same transaction, sent by another address.
    let f = load("ladder/receipt_v4_zap_mint_swap_0x11347d28.json");
    let zap = read(f.get("result").unwrap_or(&f).clone());
    let sender = zap.receipt["from"].as_str().unwrap().to_string();
    let r = build(&[zap], &RecordInputs { wallet: &sender, opening_as_of: None, plan_hashes: &HashSet::new(), evidence: &PriceEvidence::new() });
    let x = of(&r, 3233880);
    assert!(x.receipts[0].not_separable.as_deref().unwrap().starts_with("the transaction also swaps"));
    assert!(x.receipts[0].received.is_none() && x.with_fees.net.is_none() && !x.with_fees.counted);

    // Assembled: the cap's withdrawal also carries the near rung's ModifyLiquidity, from
    // that rung's real receipt. Neither range's transfers can be told apart.
    let near = receipt("0xf0841e9078");
    let mut cap = receipt("0x77fbba67cf");
    let event = logs_of(&near).iter().find(|l| l["topics"][0] == V4_MODIFY_LIQUIDITY_TOPIC).unwrap().clone();
    cap["logs"].as_array_mut().unwrap().push(event);
    let swapped = [near["transactionHash"].as_str().unwrap().to_string(), cap["transactionHash"].as_str().unwrap().to_string()];
    let mut set: Vec<RecordReceipt> = all().into_iter().filter(|r| !swapped.contains(&r.tx_hash)).collect();
    set.push(read(cap));
    let r = build_with(&set, &evidence(), &HashSet::new());
    for id in [3244699, 3244700] {
        let x = of(&r, id);
        assert!(x.closed && x.complete, "the liquidity is still read from the event");
        assert!(x.with_fees.net.is_none() && x.principal_only.net.is_none() && !x.with_fees.counted);
        assert!(x.not_counted.iter().any(|w| w.starts_with("not_separable: 0x77fbba67") && w.contains("2 ModifyLiquidity events")), "{:?}", x.not_counted);
    }
    assert_eq!(totals_of(&r, &FIRST_LADDER).with_fees.counted, [3244701, 3249844]);
}

#[test]
fn test_a_receipt_that_pays_another_address_is_not_separable() {
    // Assembled: real receipts of the deep rung #3244701 and of #3249844, with one transfer
    // between the PoolManager and the wallet given another address on the wallet's side. What
    // is left is not all the range paid or cost, in either reading.
    let (wallet, other) = (format!("0x{}", addr_word(WALLET)), format!("0x{}", addr_word(&format!("0x{}", "11".repeat(20)))));
    let cases = [
        (3244701, TWO_SIDED[2].1, USDC_BASE_LC, 2),
        (3244701, TWO_SIDED[2].1, NOCK_BASE_LC, 2),
        (3249844, CLAIM, NOCK_BASE_LC, 2),
        (3249844, "0xd7ca4ee3", USDC_BASE_LC, 1),
    ];
    for (id, tx, token, side) in cases {
        let (mut set, mut changed) = (all(), 0);
        let r = set.iter_mut().find(|r| r.tx_hash.starts_with(tx)).unwrap();
        for l in r.receipt["logs"].as_array_mut().unwrap() {
            if log_address(l) == token && l["topics"][0] == TRANSFER_EVENT_TOPIC && l["topics"][side] == wallet.as_str() {
                l["topics"][side] = json!(other);
                changed += 1;
            }
        }
        assert_eq!(changed, 1, "{tx}");
        let built = build_with(&set, &evidence(), &HashSet::new());
        let x = of(&built, id);
        assert!(x.closed && x.complete, "the liquidity is still read from the event");
        assert!(x.with_fees.net.is_none() && x.principal_only.net.is_none(), "{tx} {token}: {:?}", x.with_fees);
        assert!(!x.with_fees.counted && !x.principal_only.counted);
        assert!(x.not_counted.iter().any(|w| w.starts_with(&format!("not_separable: {tx}")) && w.contains("an address other than the wallet")), "{:?}", x.not_counted);
        assert!(!built.range_totals.with_fees.counted.contains(&id));
    }
}

#[test]
fn test_a_receipt_belongs_to_the_nft_its_salt_names() {
    // Assembled: the cap's withdrawal with the salt of an NFT that does not exist here.
    let mut other = receipt("0x77fbba67cf");
    let log = modify_log(&mut other);
    let data = log["data"].as_str().unwrap().to_string();
    log["data"] = json!(format!("{}{:064x}", &data[..data.len() - 64], 3244698));
    let mut set: Vec<RecordReceipt> = all().into_iter().filter(|r| r.tx_hash != TWO_SIDED[1].1).collect();
    set.push(read(other));
    let r = build_with(&set, &evidence(), &HashSet::new());
    let cap = of(&r, 3244699);
    assert!(!cap.closed && cap.receipts.len() == 1 && cap.with_fees.net.is_none());
    assert_eq!(cap.not_counted, ["the receipts on record leave 1595712642669859 liquidity in the range"]);
    let stranger = of(&r, 3244698);
    assert!(!stranger.closed && !stranger.complete && !stranger.with_fees.counted);

    // Assembled: the same event made by another address than the position manager is no
    // position of the wallet's.
    let mut router = receipt("0x77fbba67cf");
    modify_log(&mut router)["topics"][2] = json!(format!("0x{}", addr_word(WALLET)));
    let r = build_with(&[read(router)], &evidence(), &HashSet::new());
    assert!(r.ranges.is_empty() && r.counts.position == 0);
}

#[test]
fn test_the_full_range_position_from_before_the_opening_is_listed_and_not_counted() {
    let mut set = all();
    set.push(mint_3163450());
    let r = build_with(&set, &evidence(), &HashSet::new());
    let x = of(&r, 3163450);
    assert_eq!((x.complete, x.closed, x.receipts[0].block), (true, false, 53_008_241));
    assert!(x.not_counted.iter().any(|w| w.contains("is not after the opening basis (2026-11-21T02:30:00+00:00)")), "{:?}", x.not_counted);
    assert!(!x.with_fees.counted && !x.principal_only.counted);
    assert_eq!(r.range_totals, records().range_totals, "it enters no sum");
    // Without its mint it is incomplete.
    let without = records();
    assert!(!of(&without, 3163450).complete);
    assert!(of(&without, 3163450).not_counted[0].contains("mints the NFT is not on record"));
}

#[test]
fn test_fees_netted_into_a_top_up_blank_the_principal() {
    // Real: block 62,215,393 added 27,463,143,319,629 to the open #3163450. At the pool's
    // price the liquidity costs 12.806146 USDC; the wallet paid 12.368536, because the pool
    // paid the range's fees into it.
    let w = words_of(&swaps()[1]);
    let (tick, sqrt_p) = (parse_hex_word_i32(&w[4]).unwrap(), Big::from_hex(&w[2]).unwrap());
    let cost = amounts_for_liquidity(tick, &sqrt_p, 262_200, 282_300, &Big::from_u128(27_463_143_319_629)).unwrap();
    let r = records();
    let top_up = of(&r, 3163450).receipts.iter().find(|x| x.block == 62_215_393).unwrap();
    assert_eq!((cost.0.to_u128(), top_up.received.unwrap().usdc), (Some(12_806_146), -12_368_536));

    // Assembled: that mint and top-up, closed by #3244701's withdrawal receipt with this
    // range's salt, ticks and liquidity.
    let close_with = |prefix: &str| {
        let mut close = receipt(prefix);
        let delta = -(48_295_502_692_597i128 + 27_463_143_319_629);
        modify_log(&mut close)["data"] = json!(format!("0x{:064x}{:064x}{}{delta:032x}{:064x}", 262_200, 282_300, "f".repeat(32), 3163450));
        let set = [mint_3163450(), read(receipt("0xfabebe9cdc")), read(close)];
        let inputs = RecordInputs { wallet: WALLET, opening_as_of: None, plan_hashes: &HashSet::new(), evidence: &evidence() };
        of(&build(&set, &inputs), 3163450).clone()
    };
    let x = close_with("0x3e392c317c");
    assert!(x.closed && x.complete && x.not_counted.is_empty());
    assert!(x.with_fees.net.is_some(), "with fees needs no split");
    assert!(x.principal_only.net.is_none());
    assert!(x.principal_only.net.is_none());
    assert!(x.principal_only.reason.as_deref().unwrap().starts_with("liquidity was added to the open range in block 62215393"));

    // The same withdrawal placed before the top-up takes out more than was deposited: a
    // receipt is missing, and a sum of zero does not hide it.
    let x = close_with("0xf3a561a72f");
    assert!(x.closed && x.complete && x.with_fees.net.is_none() && x.principal_only.net.is_none());
    assert_eq!(x.not_counted, ["block 62214452 withdraws more liquidity than the receipts on record had deposited, so one is missing"]);
}

#[test]
fn test_a_range_is_counted_only_after_the_opening_basis() {
    let set = all();
    let at = |t: Option<DateTime<Utc>>| {
        build(&set, &RecordInputs { wallet: WALLET, opening_as_of: t, plan_hashes: &HashSet::new(), evidence: &evidence() })
            .range_totals
            .with_fees
            .counted
    };
    // The cap's mint, to the second: at it is not after it.
    let mint: DateTime<Utc> = "2026-11-21T15:29:14Z".parse().unwrap();
    assert!(!at(Some(mint)).contains(&3244699));
    assert!(at(Some(mint - chrono::Duration::seconds(1))).contains(&3244699));
    assert_eq!(at(Some("2027-01-01T00:00:00Z".parse().unwrap())), Vec::<u64>::new());
    assert_eq!(at(None).len(), 6);
}

#[test]
fn test_a_ledger_buy_and_a_range_never_share_a_transaction() {
    // The deep rung's withdrawal, held by the ledger as a buy: a conflict, counted in neither.
    let deep = TWO_SIDED[2].1;
    let plan: HashSet<String> = [deep.to_string()].into();
    let r = build_with(&all(), &evidence(), &plan);
    assert_eq!(r.conflicts, [deep]);
    assert_eq!(r.counts.plan_buy, 0);
    let x = of(&r, 3244701);
    assert!(x.with_fees.net.is_some() && !x.with_fees.counted && !x.principal_only.counted);
    assert!(x.not_counted[0].ends_with("is also in the accumulation ledger as a buy"));
    // What feeds the average is disjoint: no counted range holds a ledger hash.
    let fed: HashSet<&str> =
        r.ranges.iter().filter(|x| x.with_fees.counted).flat_map(|x| x.receipts.iter().map(|y| y.tx_hash.as_str())).collect();
    assert!(!fed.is_empty() && plan.iter().all(|h| !fed.contains(h.as_str())));
}

#[test]
fn test_every_receipt_gets_one_class() {
    let r = records();
    assert_eq!((r.counts.position, r.counts.sale, r.counts.plan_buy, r.counts.no_record), (90, 0, 0, 7));
    assert!(r.counts.other.is_empty() && r.conflicts.is_empty() && r.not_read.is_empty(), "{:?}", r.not_read);

    // Real swaps of NOCK by other addresses, each read as its own sender's.
    let none = HashSet::new();
    for p in ["0xf692e0069f", "0x6810bf2a45", "0x3256068d16", "0xdb61f465ae", "0xadfd50462c"] {
        let x = receipt(p);
        let sender = x["from"].as_str().unwrap().to_string();
        assert_eq!(classify(&x, &sender, &none), Some(RecordClass::Sale), "{p}");
        assert_eq!(classify(&x, WALLET, &none), None, "{p}: the wallet did not send it");
    }
    // The bet and cap mints pay NOCK out and are positions, never sales.
    for p in ["0x450db03c67", "0xaf6d32469a"] {
        assert!(wallet_net(&receipt(p), NOCK_BASE_LC, WALLET).unwrap() < 0);
        assert_eq!(classify(&receipt(p), WALLET, &none), Some(RecordClass::Position), "{p}");
    }
    // A real buy is a plan buy when the ledger holds it, and a swap when it does not.
    let buy = load("fills/receipt_0x5d0c02d992.json");
    let hash = buy["transactionHash"].as_str().unwrap().to_string();
    assert_eq!(classify(&buy, WALLET, &[hash].into()), Some(RecordClass::PlanBuy));
    assert_eq!(classify(&buy, WALLET, &none), Some(RecordClass::Other("swap")));
    // Assembled: the same receipt, failed.
    let mut failed = buy.clone();
    failed["status"] = json!("0x0");
    assert_eq!(classify(&failed, WALLET, &none), None);
}

#[test]
fn test_a_pool_is_usdc_nock_when_a_receipt_shows_both_tokens() {
    // Real mints of 2026: #3163431 in the 0.75% USDC/NOCK pool, which no constant names,
    // paid both tokens; #3163432 in an ETH/NOCK pool paid only NOCK in ERC-20 transfers.
    let f = load("position_detect/chain_fixture.json");
    let set: Vec<RecordReceipt> = f["operator"]["responses"]
        .as_object()
        .unwrap()
        .values()
        .filter(|v| v["result"]["logs"].is_array() && v["result"]["transactionHash"].is_string())
        .map(|v| read(v["result"].clone()))
        .collect();
    let r = build_with(&set, &PriceEvidence::new(), &HashSet::new());
    let ids: Vec<u64> = r.ranges.iter().map(|x| x.nft_id).collect();
    assert!(ids.contains(&3163431) && !ids.contains(&3163432), "{ids:?}");
    assert!(r.not_read.iter().any(|w| w.starts_with("uniswap-v4:base:3163432: no receipt shows that its pool 0xd316")), "{:?}", r.not_read);
}

#[test]
fn test_records_do_not_depend_on_the_order_or_on_a_receipt_given_twice() {
    let mut set = all();
    set.reverse();
    set.extend(all());
    assert_eq!(build_with(&set, &evidence(), &HashSet::new()), records());
}

#[test]
fn test_an_average_is_rounded_from_the_raw_integers() {
    assert_eq!(avg_usd(legs(1_000_000, 10_000_000_000_000_000)).as_deref(), Some("1.00000000"));
    // 2 USDC for 3 NOCK rounds up in the last place.
    assert_eq!(avg_usd(legs(2_000_000, 30_000_000_000_000_000)).as_deref(), Some("0.66666667"));
    assert_eq!(avg_usd(legs(0, 1)), None);
    assert_eq!(avg_usd(legs(1, 0)), None);
    assert_eq!(avg_usd(legs(-517_832, -1)), None);
}

/// Every range record the fixtures prove, as the records will serve them. #3163450 reads as
/// open because its withdrawals are not among the fixtures; it is never counted, being older
/// than the opening basis.
/// Regenerate only for an intended change:
///   NOCKNOCK_BLESS_GOLDEN=1 cargo test test_golden_range_records
#[test]
fn test_golden_range_records() {
    let mut set = all();
    set.push(mint_3163450());
    let r = build_with(&set, &evidence(), &HashSet::new());
    let actual = serde_json::to_string_pretty(&r).unwrap() + "\n";
    let path = format!("{}/testdata/records/golden_range_records.json", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("NOCKNOCK_BLESS_GOLDEN").is_ok() {
        std::fs::write(&path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(actual == expected, "range records changed; compare {path} with a fresh NOCKNOCK_BLESS_GOLDEN=1 run and `git diff` it");
}
