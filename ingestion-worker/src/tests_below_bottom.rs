//! Below the ladder bottom (#198): the alert, the doubled LP tranches, the buy with the
//! USDC saved by waiting and the descriptive signals.
//!
//! Real numbers: the operator's wallet as stored at 2026-12-06T05:50:06Z (NOCK $0.009598,
//! under the $0.01 ladder bottom; NOCK LP empty; the rebuild suggested $321.80 into each of
//! two ranges), and every stored snapshot's NOCK spot and ETH price from 2026-12-02 to
//! 2026-12-06 (`testdata/below_bottom/price_rows.json`): NOCK crossed below the bottom at
//! 2026-12-05T18:07:54Z, its low was $0.008962, and it was back above at 15:22:24Z on
//! 12-06. Where a case needs another number (a smaller wallet), the test says so.
//! Nothing here touches the network or needs a database or a config.yaml.
use super::*;
use crate::below_bottom_text::below_bottom_lines;
use crate::tests_gas_lp::{nock, usdc, weth};
use chrono::TimeZone;
use serde_json::Value;

const WALLET: &str = "0xee114cc97ec5adeb34ba5645e315b497d8487a45";
const V4_POOL: &str = "0x064a5df2ecfcb7c05779b147aa38e4b0e91c966267fbdbc8cf16addd83636b13";
const V4_SQRT: &str = "0x00000000000000000000000000000000000f9342cb7c0735154343501b35074e";
const AERO_SQRT: &str = "0x00000000000000000000000000000000000fbfdb86cf4d1c8000000000000000";
const BET_SQRT: &str = "0x00000000000000000000000000000000000000265c02be302f53ea0f837c5622";
const BET_POOL: &str = "0x957256c98d61a714081de2ee70ae3a96c9b40874";

fn at(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}

fn empty_position(id: &str, protocol: &str, nft: u64, pool: &str, sqrt: &str, tick: i32, lo: i32, hi: i32, fee: u32, price_source: bool) -> RawPosition {
    RawPosition {
        position_id: id.to_string(),
        network: "base".to_string(),
        protocol: protocol.to_string(),
        wallet: WALLET.to_string(),
        nft_id: nft,
        pool_id: pool.to_string(),
        npm_address: None,
        fee_tier_bps: fee,
        token0: usdc(),
        token1: nock(),
        liquidity: 0,
        sqrt_price_x96: U256::from_hex_be(sqrt).unwrap(),
        tick,
        tick_lower: lo,
        tick_upper: hi,
        amount0: 0.0,
        amount1: 0.0,
        fee0: 0.0,
        fee1: 0.0,
        in_range: true,
        is_price_source: price_source,
    }
}

fn bet(id: &str, nft: u64, lo: i32, hi: i32, liq: u128, weth_amt: f64, nock_amt: f64, in_range: bool) -> RawPosition {
    RawPosition {
        position_id: id.to_string(),
        network: "base".to_string(),
        protocol: "aerodrome-cl".to_string(),
        wallet: WALLET.to_string(),
        nft_id: nft,
        pool_id: BET_POOL.to_string(),
        npm_address: None,
        fee_tier_bps: 97,
        token0: weth(),
        token1: nock(),
        liquidity: liq,
        sqrt_price_x96: U256::from_hex_be(BET_SQRT).unwrap(),
        tick: 72943,
        tick_lower: lo,
        tick_upper: hi,
        amount0: weth_amt,
        amount1: nock_amt,
        fee0: 0.0,
        fee1: 0.0,
        in_range,
        is_price_source: false,
    }
}

fn balance(sym: &str, addr: &str, amount: &str) -> WalletBalance {
    WalletBalance {
        wallet_address: WALLET.to_string(),
        token_symbol: sym.to_string(),
        token_address: addr.to_string(),
        amount: amount.to_string(),
        amount_usd: "0".to_string(),
        updated_at: "2026-12-06T05:50:06Z".to_string(),
    }
}

/// The wallet as stored at 2026-12-06T05:50:06Z: NOCK LP empty (the v4 3.00% range and the
/// Aero full-range pool), three WETH/NOCK bets, 187264.2333 NOCK and $1115.0346 USDC.
fn raw_2026_12_06(wallet_nock: &str, wallet_usdc: &str) -> RawOnChainData {
    let positions = vec![
        empty_position("uniswap-v4:base:3163450", "uniswap-v4", 3163450, V4_POOL, V4_SQRT, 276734, 262200, 282300, 300, true),
        empty_position("aerodrome:base:0x770fe8fc9248c6382950a86e39a9391b41d59e0a", "aerodrome", 0, "0x770fe8fc9248c6382950a86e39a9391b41d59e0a", AERO_SQRT, 276957, -887272, 887272, 30, false),
        bet("aerodrome-cl:base:6543553", 6543553, 72800, 73600, 26102710080293564378, 0.021968, 716.550062, true),
        bet("aerodrome-cl:base:6556250", 6556250, 71600, 72400, 26599582686539369864, 0.0, 3893.355112, false),
        bet("aerodrome-cl:base:6565296", 6565296, 71000, 71800, 25768196123404702127, 0.0, 3660.201785, false),
    ];
    let mut raw = RawOnChainData {
        spot_price_nock_usd: nock_spot_from_positions(&positions).expect("price source"),
        positions,
        live_eth_price_usd: 1384.55,
        live_gas_cost_usd: 0.004,
        wallet_eth: Some(0.135818),
        wallet_weth: Some(0.005665),
        wallet_balances: vec![balance("NOCK", NOCK_BASE, wallet_nock), balance("USDC", USDC_BASE, wallet_usdc)],
        ..Default::default()
    };
    raw.pool_liquidity.insert("uniswap-v4:base:3163450".to_string(), "126883127189598363".to_string());
    raw.pool_liquidity.insert("aerodrome:base:0x770fe8fc9248c6382950a86e39a9391b41d59e0a".to_string(), "613546063242343".to_string());
    for id in ["aerodrome-cl:base:6543553", "aerodrome-cl:base:6556250", "aerodrome-cl:base:6565296"] {
        raw.pool_liquidity.insert(id.to_string(), "164138446473368672283".to_string());
        raw.bets.insert(id.to_string());
    }
    raw
}

fn real_raw() -> RawOnChainData {
    raw_2026_12_06("187264.2333", "1115.0346")
}

/// The operator's values (the backtest of #198), none of them a default.
fn operator_below_bottom() -> BelowBottomConfig {
    BelowBottomConfig {
        rearm_hours_above: Some(24.0),
        lp_multiplier: Some(2.0),
        reserve_funds_below_bottom: Some(true),
        lookback_hours: Some(72.0),
        knife_new_low_hours: Some(12.0),
        bottom_no_new_low_hours: Some(6.0),
        bottom_market_min_rebound_pct: Some(5.0),
        bottom_market_max_fade_pct: Some(3.0),
        bottom_nock_max_above_low_pct: Some(10.0),
    }
}

/// The operator's profile on 2026-12-06 (weights 75/20/5, 100000 NOCK floor with 10% tolerated,
/// tax ratio 0.40, $950 reserve, $0.01 ladder bottom).
fn operator_profile(below: Option<BelowBottomConfig>) -> OperatorProfile {
    OperatorProfile {
        treasury_floor_nock: 100_000.0,
        lp_floor_tolerance_bps: 1000,
        tax_reserve_ratio: 0.40,
        target_weights_bps: TargetWeightsBps { treasury: 7500, uniswap_lp: 2000, cash: 500 },
        cash_reserve_usdc: Some(950.0),
        ladder_bottom_usd: Some(0.01),
        below_bottom: below,
        ..OperatorProfile::default()
    }
}

fn metrics(raw: &RawOnChainData, p: &OperatorProfile) -> DerivedMetrics {
    // The stored ledger: $30.40 harvested, so a $12.16 virtual tax reserve.
    let ledger = LedgerAggregate { total_usd: 30.40, harvest_count: 13, last_at: None, unpriced_count: 0 };
    compute_derived_metrics_with_plan(raw, 0.0, p, StructuralChannels { channels: vec![] }, &[], &ledger, &MarketRegime::default(), &PlanContext::none())
}

fn num(s: &str) -> f64 {
    s.parse().unwrap_or_else(|_| panic!("not a number: {s}"))
}

fn usd_sum(m: &DerivedMetrics) -> f64 {
    m.lp_rebuild.suggestions.iter().map(|s| num(&s.add_usd)).sum()
}

#[test]
fn test_the_usual_rebuild_matches_the_stored_snapshot() {
    // Without below_bottom the rebuild is what the worker stored at 05:50:06Z.
    let m = metrics(&real_raw(), &operator_profile(None));
    assert!(m.below_bottom.is_none());
    assert_eq!(m.global_status.total_portfolio_usd, "3218.04");
    assert_eq!(m.lp_rebuild.target_usd, "643.61");
    let s = &m.lp_rebuild.suggestions;
    assert_eq!(s.len(), 2);
    assert_eq!((s[0].add_usd.as_str(), s[0].amount0.as_str(), s[0].amount1.as_str()), ("321.80", "102.93", "22804"));
    assert_eq!((s[1].add_usd.as_str(), s[1].amount0.as_str(), s[1].amount1.as_str()), ("321.80", "159.11", "16951"));
    assert_eq!(m.lp_rebuild.worst_case_nock.as_deref(), Some("147509"));
}

#[test]
fn test_the_settings_parse_with_no_defaults() {
    let yaml = "treasury_floor_nock: 100000\nladder_bottom_usd: 0.01\nbelow_bottom:\n  rearm_hours_above: 24\n  lp_multiplier: 2\n  reserve_funds_below_bottom: true\n  lookback_hours: 72\n  knife_new_low_hours: 12\n  bottom_no_new_low_hours: 6\n  bottom_market_min_rebound_pct: 5\n  bottom_market_max_fade_pct: 3\n  bottom_nock_max_above_low_pct: 10\n";
    let p: OperatorProfile = serde_yaml::from_str(yaml).unwrap();
    assert_eq!(p.below_bottom, Some(operator_below_bottom()));
    let empty: OperatorProfile = serde_yaml::from_str("treasury_floor_nock: 100000\nbelow_bottom: {}\n").unwrap();
    assert_eq!(empty.below_bottom, Some(BelowBottomConfig::default()));
    assert_eq!(OperatorProfile::default().below_bottom, None);
    // The example config documents every key with no value filled in.
    let example = include_str!("../config.yaml.example");
    for k in ["below_bottom:", "rearm_hours_above:", "lp_multiplier:", "reserve_funds_below_bottom:", "lookback_hours:", "knife_new_low_hours:", "bottom_no_new_low_hours:", "bottom_market_min_rebound_pct:", "bottom_market_max_fade_pct:", "bottom_nock_max_above_low_pct:"] {
        let line = example.lines().find(|l| l.trim_start().trim_start_matches('#').trim_start().starts_with(k)).unwrap_or_else(|| panic!("config.yaml.example documents {k}"));
        assert!(line.trim_start().starts_with('#'), "commented out, never a default: {line}");
    }
}

#[test]
fn test_nothing_appears_with_any_setting_missing() {
    let raw = real_raw();
    let usual = metrics(&raw, &operator_profile(None));
    let names = [
        "rearm_hours_above",
        "lp_multiplier",
        "reserve_funds_below_bottom",
        "lookback_hours",
        "knife_new_low_hours",
        "bottom_no_new_low_hours",
        "bottom_market_min_rebound_pct",
        "bottom_market_max_fade_pct",
        "bottom_nock_max_above_low_pct",
    ];
    for name in names {
        let mut cfg = operator_below_bottom();
        match name {
            "rearm_hours_above" => cfg.rearm_hours_above = None,
            "lp_multiplier" => cfg.lp_multiplier = None,
            "reserve_funds_below_bottom" => cfg.reserve_funds_below_bottom = None,
            "lookback_hours" => cfg.lookback_hours = None,
            "knife_new_low_hours" => cfg.knife_new_low_hours = None,
            "bottom_no_new_low_hours" => cfg.bottom_no_new_low_hours = None,
            "bottom_market_min_rebound_pct" => cfg.bottom_market_min_rebound_pct = None,
            "bottom_market_max_fade_pct" => cfg.bottom_market_max_fade_pct = None,
            _ => cfg.bottom_nock_max_above_low_pct = None,
        }
        let m = metrics(&raw, &operator_profile(Some(cfg)));
        let bb = m.below_bottom.as_ref().expect("the block names what is missing");
        let key = format!("operator_profile.below_bottom.{name}");
        let off: Vec<&BelowBottomRule> = bb.rules.iter().filter(|r| r.status == "off").collect();
        assert!(!off.is_empty(), "{name}");
        for r in &off {
            assert_eq!(r.missing, vec![key.clone()], "{name}");
            assert!(r.text.contains(&key), "{}", r.text);
        }
        let signal_setting = SIGNAL_NEEDS.contains(&name);
        // A rule that needs the missing setting shows nothing.
        if !signal_setting {
            assert!(bb.double.is_none() && bb.buy.is_none(), "{name}");
            assert_eq!(m.lp_rebuild.suggestions, usual.lp_rebuild.suggestions, "{name}: the usual suggestion stands");
            assert!(!bb.reserve_released, "{name}");
        } else {
            assert_eq!(off.iter().map(|r| r.rule.as_str()).collect::<Vec<_>>(), vec!["signals"]);
        }
        // The alert needs rearm_hours_above: with it missing no alert is attached and no top
        // event stands.
        let mut data = cycle_snapshot_data(real_raw(), m.clone(), None, "2026-12-06T05:50:06Z").0;
        attach_maintenance_and_events(&mut data, &operator_profile(data_cfg(&m)), None, 3600, at("2026-12-06T05:50:06Z"));
        let alert = data.derived_metrics.below_bottom.as_ref().unwrap().alert.is_some();
        assert_eq!(alert, name != "rearm_hours_above", "{name}");
        let events = data.derived_metrics.events.as_ref().unwrap().as_array().unwrap().clone();
        let setting = events.iter().find(|e| e["id"] == "below_bottom_setting").expect("a quiet line names the setting");
        assert_eq!(setting["tier"], "quiet");
        assert!(setting["text"].as_str().unwrap().contains(&key));
    }
    // The ladder bottom is a setting of every rule but the signals.
    let mut p = operator_profile(Some(operator_below_bottom()));
    p.ladder_bottom_usd = None;
    let m = metrics(&raw, &p);
    let bb = m.below_bottom.unwrap();
    for r in bb.rules.iter().filter(|r| r.rule != "signals") {
        assert_eq!(r.missing, vec!["operator_profile.ladder_bottom_usd".to_string()], "{}", r.rule);
    }
    assert!(!bb.below && bb.double.is_none());
    // An invalid value is named, never replaced.
    let mut cfg = operator_below_bottom();
    cfg.lp_multiplier = Some(0.5);
    let bb = metrics(&raw, &operator_profile(Some(cfg))).below_bottom.unwrap();
    let double = bb.rules.iter().find(|r| r.rule == "double").unwrap();
    assert_eq!(double.status, "invalid");
    assert!(double.text.contains("operator_profile.below_bottom.lp_multiplier must be 1 or more"), "{}", double.text);
    assert!(bb.double.is_none());
}

/// The profile a metrics block was computed with (the tests above vary it).
fn data_cfg(m: &DerivedMetrics) -> Option<BelowBottomConfig> {
    let bb = m.below_bottom.as_ref()?;
    let g = |k: &str| bb.settings.get(&format!("operator_profile.below_bottom.{k}")).cloned().flatten().and_then(|v| v.parse::<f64>().ok());
    Some(BelowBottomConfig {
        rearm_hours_above: g("rearm_hours_above"),
        lp_multiplier: g("lp_multiplier"),
        reserve_funds_below_bottom: bb.settings.get("operator_profile.below_bottom.reserve_funds_below_bottom").cloned().flatten().map(|v| v == "true"),
        lookback_hours: g("lookback_hours"),
        knife_new_low_hours: g("knife_new_low_hours"),
        bottom_no_new_low_hours: g("bottom_no_new_low_hours"),
        bottom_market_min_rebound_pct: g("bottom_market_min_rebound_pct"),
        bottom_market_max_fade_pct: g("bottom_market_max_fade_pct"),
        bottom_nock_max_above_low_pct: g("bottom_nock_max_above_low_pct"),
    })
}

#[test]
fn test_below_the_bottom_with_lp_empty_the_tranches_double() {
    let raw = real_raw();
    let usual = metrics(&raw, &operator_profile(None));
    let m = metrics(&raw, &operator_profile(Some(operator_below_bottom())));
    let bb = m.below_bottom.as_ref().unwrap();
    assert!(bb.below);
    assert_eq!(bb.spot_usd.as_deref(), Some("0.009598"));
    let d = bb.double.as_ref().unwrap();
    assert_eq!(d.status, "applied");
    assert_eq!(d.label.as_deref(), Some("×2 of the usual"));
    assert_eq!(d.limited_by, None);
    assert_eq!(d.applied_multiple.as_deref(), Some("2.00"));
    assert_eq!(d.usual_add_usd.as_deref(), Some("643.60"));
    assert_eq!(d.doubled_add_usd.as_deref(), Some("1287.22"));
    // NOCK strictly above the floor: 187264 − 100000, the 10000 tolerated is not used.
    assert_eq!(d.nock_above_floor.as_deref(), Some("87264"));
    // Wallet USDC $1115.03 less the $160.90 cash target (5% of $3218.04): the reserve is
    // released below the bottom, as set.
    assert_eq!(d.usdc_available.as_deref(), Some("954.13"));
    assert!(bb.reserve_released);
    assert_eq!(bb.reserve_available_usdc.as_deref(), Some("950.00"));
    let s = &m.lp_rebuild.suggestions;
    assert_eq!(s.len(), 2);
    for (dbl, one) in s.iter().zip(usual.lp_rebuild.suggestions.iter()) {
        assert_eq!(dbl.position_id, one.position_id);
        assert!((num(&dbl.add_usd) - 2.0 * num(&one.add_usd)).abs() < 0.011, "{} vs {}", dbl.add_usd, one.add_usd);
        assert!((num(&dbl.amount1) - 2.0 * num(&one.amount1)).abs() <= 1.0, "{} vs {}", dbl.amount1, one.amount1);
        assert_eq!(dbl.limited_by, None);
    }
    assert_eq!(d.usdc_in_tranches.as_deref(), Some(format!("{:.2}", leg_sum(s, "USDC")).as_str()));
    assert!(d.text.contains("In-range USDC/NOCK LP sells its USDC for NOCK as the price keeps falling"), "{}", d.text);
    assert!(d.text.contains("the 87264 NOCK strictly above the 100000 floor (no tolerance band)"), "{}", d.text);
    // The worst case is measured on the doubled deposits.
    let worst = 187264.2333 - leg_sum(s, "NOCK");
    assert_eq!(m.lp_rebuild.worst_case_nock, Some(format!("{:.0}", worst)));
    // The directive title is the rebuild's either way: the double changes amounts, never the title.
    assert_eq!(m.global_status.shot_advice_action, usual.global_status.shot_advice_action);
    assert!(m.global_status.shot_advice_details.contains(&format!("(${})", s[0].add_usd)));
}

#[test]
fn test_the_double_is_limited_by_usdc_by_nock_above_the_floor_and_by_both() {
    // The same wallet with less USDC ($400, not the real $1115.03) and less NOCK (140000,
    // not 187264): the pass-2 scale-down keeps the double within the funds.
    let cfg = Some(operator_below_bottom());
    let usdc = metrics(&raw_2026_12_06("187264.2333", "400"), &operator_profile(cfg.clone()));
    let d = usdc.below_bottom.as_ref().unwrap().double.clone().unwrap();
    assert_eq!(d.status, "applied");
    assert_eq!(d.limited_by.as_deref(), Some("usdc"));
    let k = num(d.doubled_add_usd.as_deref().unwrap()) / num(d.usual_add_usd.as_deref().unwrap());
    assert!(k > 1.0 && k < 2.0, "{k}");
    assert_eq!(d.label.as_deref(), Some(format!("×{}: limited by USDC", multiple_text(k)).as_str()));
    // Every deposit draws USDC, so every one is scaled by the same factor and says why.
    assert!(usdc.lp_rebuild.suggestions.iter().all(|s| s.limited_by.as_deref().unwrap_or("").contains("of wallet USDC is free")));
    assert!((leg_sum(&usdc.lp_rebuild.suggestions, "USDC") - num(d.usdc_available.as_deref().unwrap())).abs() < 0.02);

    let nock_short = metrics(&raw_2026_12_06("140000", "1115.0346"), &operator_profile(cfg.clone()));
    let d = nock_short.below_bottom.as_ref().unwrap().double.clone().unwrap();
    assert_eq!(d.limited_by.as_deref(), Some("nock"));
    assert_eq!(d.nock_above_floor.as_deref(), Some("40000"));
    // Strictly above the floor: no NOCK of the 10000 tolerated band goes in.
    assert!(leg_sum(&nock_short.lp_rebuild.suggestions, "NOCK") <= 40000.5, "{}", leg_sum(&nock_short.lp_rebuild.suggestions, "NOCK"));
    assert!(d.label.as_deref().unwrap().ends_with(": limited by NOCK above the floor"), "{:?}", d.label);
    assert!(nock_short.lp_rebuild.suggestions.iter().all(|s| s.limited_by.as_deref().unwrap_or("").contains("sits above the hard floor")));

    let both = metrics(&raw_2026_12_06("140000", "300"), &operator_profile(cfg));
    let d = both.below_bottom.as_ref().unwrap().double.clone().unwrap();
    assert_eq!(d.limited_by.as_deref(), Some("usdc_and_nock"));
    assert!(d.label.as_deref().unwrap().ends_with(": limited by USDC and NOCK above the floor"), "{:?}", d.label);
}

#[test]
fn test_the_reserve_funds_the_double_only_below_the_bottom() {
    // reserve_funds_below_bottom: false keeps the $950 reserve out of the double: $954.13
    // free less $950 leaves less than the usual already takes, so the usual stands.
    let mut cfg = operator_below_bottom();
    cfg.reserve_funds_below_bottom = Some(false);
    let raw = real_raw();
    let m = metrics(&raw, &operator_profile(Some(cfg)));
    let bb = m.below_bottom.as_ref().unwrap();
    assert!(!bb.reserve_released && bb.reserve_available_usdc.is_none());
    let d = bb.double.as_ref().unwrap();
    assert_eq!(d.status, "usual_kept");
    assert_eq!(d.usdc_available.as_deref(), Some("4.13"));
    assert_eq!(d.label.as_deref(), Some("×1: limited by USDC"));
    assert_eq!(usd_sum(&m), 643.60);
    // Above the bottom nothing changes: a $0.009 bottom puts the same spot above it.
    let mut above = operator_profile(Some(operator_below_bottom()));
    above.ladder_bottom_usd = Some(0.009);
    let m = metrics(&raw, &above);
    let bb = m.below_bottom.as_ref().unwrap();
    assert!(!bb.below && !bb.reserve_released);
    assert_eq!(bb.double.as_ref().unwrap().status, "not_below");
    assert!(bb.buy.is_none(), "above the bottom the buy never appears");
    assert_eq!(usd_sum(&m), 643.60);
}

fn snapshot_with(raw: RawOnChainData, p: &OperatorProfile, now: &str, prev: Option<&SnapshotEnvelope>) -> SnapshotData {
    let m = metrics(&raw, p);
    let (mut data, _) = cycle_snapshot_data(raw, m, prev.map(|e| &e.data), now);
    attach_maintenance_and_events(&mut data, p, prev, 3600, at(now));
    data
}

fn events_of(data: &SnapshotData) -> Vec<Value> {
    data.derived_metrics.events.as_ref().unwrap().as_array().unwrap().clone()
}

#[test]
fn test_the_reserve_event_is_quiet_below_the_bottom_only() {
    // Wallet USDC $900 (not the real $1115.03): below the $950 reserve.
    let raw_900 = || raw_2026_12_06("187264.2333", "900");
    let below = snapshot_with(raw_900(), &operator_profile(Some(operator_below_bottom())), "2026-12-06T05:50:06Z", None);
    let e = events_of(&below).into_iter().find(|e| e["id"] == "reserve_below").unwrap();
    assert_eq!(e["tier"], "quiet");
    assert_eq!(e["title"], "RESERVE IN USE BELOW THE LADDER BOTTOM");
    assert!(e["text"].as_str().unwrap().starts_with("Reserve in use below the ladder bottom, as set"));
    let mut above = operator_profile(Some(operator_below_bottom()));
    above.ladder_bottom_usd = Some(0.009);
    let e = events_of(&snapshot_with(raw_900(), &above, "2026-12-06T05:50:06Z", None)).into_iter().find(|e| e["id"] == "reserve_below").unwrap();
    assert_eq!(e["tier"], "top");
    assert_eq!(e["title"], "WALLET USDC BELOW THE STANDING RESERVE");
    // Not released: still a breach below the bottom.
    let mut cfg = operator_below_bottom();
    cfg.reserve_funds_below_bottom = Some(false);
    let e = events_of(&snapshot_with(raw_900(), &operator_profile(Some(cfg)), "2026-12-06T05:50:06Z", None)).into_iter().find(|e| e["id"] == "reserve_below").unwrap();
    assert_eq!(e["tier"], "top");
}

/// USDC a concentrated USDC/NOCK range takes for `nock` NOCK at USD price `usd`, by the
/// float formula (L = N / (√P − √Pa), USDC = L (√Pb − √P) / (√P √Pb)): an independent
/// check of the mint_math figures.
fn float_usdc(lo: i32, hi: i32, usd: f64, nock: f64) -> f64 {
    let raw_price = (1.0 / usd) * 1e10; // NOCK raw per USDC raw: 16 − 6 decimals
    let s = raw_price.sqrt();
    let (sa, sb) = (tick_sqrt_price(lo), tick_sqrt_price(hi));
    let l = nock * 1e16 / (s - sa);
    l * (sb - s) / (s * sb) / 1e6
}

#[test]
fn test_saved_usdc_is_the_same_deposits_at_the_bottom_less_at_spot() {
    let raw = real_raw();
    let m = metrics(&raw, &operator_profile(Some(operator_below_bottom())));
    let bb = m.below_bottom.as_ref().unwrap();
    let buy = bb.buy.as_ref().expect("below the bottom with the double sized");
    assert_eq!(buy.status, "stated");
    assert_eq!(buy.ranges.len(), 2);
    let v4 = &buy.ranges[0];
    assert_eq!(v4.method, "mint_math");
    let n = num(&v4.nock);
    assert_eq!(v4.nock, m.lp_rebuild.suggestions[0].amount1);
    // At spot mint_math takes what the suggestion states, to the cent.
    assert!((num(v4.usdc_at_spot.as_deref().unwrap()) - num(&m.lp_rebuild.suggestions[0].amount0)).abs() <= 0.02, "{:?} vs {}", v4.usdc_at_spot, m.lp_rebuild.suggestions[0].amount0);
    let spot = raw.spot_price_nock_usd;
    assert!((num(v4.usdc_at_spot.as_deref().unwrap()) - float_usdc(262200, 282300, spot, n)).abs() < 0.01);
    assert!((num(v4.usdc_at_bottom.as_deref().unwrap()) - float_usdc(262200, 282300, 0.01, n)).abs() < 0.05, "{:?} vs {}", v4.usdc_at_bottom, float_usdc(262200, 282300, 0.01, n));
    // The Aero pool is x*y=k: USDC = NOCK × the price, its own price at spot.
    let aero = &buy.ranges[1];
    assert_eq!(aero.method, "full_range_ratio");
    let na = num(&aero.nock);
    assert_eq!(aero.usdc_at_bottom.as_deref(), Some(format!("{:.2}", na * 0.01).as_str()));
    let saved: f64 = buy.ranges.iter().map(|r| num(r.saved_usdc.as_deref().unwrap())).sum();
    assert!((num(&buy.saved_usdc) - saved).abs() < 0.011);
    assert!(num(&buy.saved_usdc) > 30.0 && num(&buy.saved_usdc) < 80.0, "{}", buy.saved_usdc);
    // Capped by the USDC left after the deposits: $954.13 less what the deposits take.
    let left = 954.13 - num(bb.double.as_ref().unwrap().usdc_in_tranches.as_deref().unwrap());
    assert_eq!(buy.usdc_left_after_tranches, format!("{:.2}", left));
    assert_eq!(buy.buy_usdc, buy.saved_usdc, "the saved USDC fits");
    assert_eq!(buy.nock_at_spot, format!("{:.0}", num(&buy.buy_usdc) / spot));
    assert!(buy.text.contains("A statement of the rule; NockNock signs nothing."), "{}", buy.text);
    assert!(buy.venue.is_none());
    // A cap that binds: $600 of wallet USDC leaves the deposits most of it.
    let short = metrics(&raw_2026_12_06("187264.2333", "600"), &operator_profile(Some(operator_below_bottom())));
    let b = short.below_bottom.unwrap().buy.unwrap();
    assert!(num(&b.buy_usdc) <= num(&b.usdc_left_after_tranches) + 0.005);
    assert!(num(&b.buy_usdc) <= num(&b.saved_usdc) + 0.005);
}

// ============================================================
// The 2026-12-05/06 episode
// ============================================================

fn price_rows() -> Vec<PriceRow> {
    let doc: Value = serde_json::from_str(include_str!("../testdata/below_bottom/price_rows.json")).unwrap();
    doc["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| PriceRow {
            at: at(r["at"].as_str().unwrap()),
            nock: r["nock"].as_str().and_then(|v| v.parse().ok()),
            eth: r["eth"].as_str().and_then(|v| v.parse().ok()),
        })
        .collect()
}

/// A block holding only an alert, as the cycle stores it.
fn block_with(alert: BelowBottomAlert) -> BelowBottom {
    BelowBottom { alert: Some(alert), ..Default::default() }
}

/// Run the alert over (time, spot) cycles from a previous block; every push sent.
fn run_alert(prev: Option<BelowBottom>, cycles: &[(DateTime<Utc>, f64)], gap_limit: i64) -> (Option<BelowBottom>, Vec<(DateTime<Utc>, String)>) {
    let mut prev = prev;
    // Carrying on from a stored block: its cycle ran just before the first one here.
    let mut prev_at: Option<DateTime<Utc>> = if prev.is_some() { cycles.first().map(|c| c.0) } else { None };
    let mut pushes = Vec::new();
    for (t, spot) in cycles {
        let continuous = prev_at.map_or(false, |p| (*t - p).num_seconds() <= gap_limit);
        let a = alert_next(prev.as_ref().and_then(|b| b.alert.as_ref()), continuous, *spot < 0.01, *spot, 0.01, 24.0, *t);
        let next = block_with(a);
        if let Some(text) = below_bottom_push(prev.as_ref(), Some(&next)) {
            pushes.push((*t, text));
        }
        prev = Some(next);
        prev_at = Some(*t);
    }
    (prev, pushes)
}

fn episode_cycles() -> Vec<(DateTime<Utc>, f64)> {
    price_rows().into_iter().filter(|r| r.at >= at("2026-12-05T12:00:00Z")).filter_map(|r| r.nock.map(|n| (r.at, n))).collect()
}

#[test]
fn test_the_alert_fires_once_over_the_episode() {
    let cycles = episode_cycles();
    let (last, pushes) = run_alert(None, &cycles, 3600 * 2);
    assert_eq!(pushes.len(), 1, "{pushes:?}");
    assert_eq!(pushes[0].0, at("2026-12-05T18:07:54.544058Z"));
    assert!(pushes[0].1.starts_with("Below the ladder bottom: NOCK $0.008962 is under your $0.010000 ladder bottom."), "{}", pushes[0].1);
    assert!(pushes[0].1.contains("re-arms after NOCK holds at or above the bottom for 24 h"));
    let a = last.unwrap().alert.unwrap();
    // Back above at 15:22:24Z on 12-06, 5.4 h before the last stored row: not re-armed.
    assert!(!a.active && !a.armed);
    assert_eq!(a.episode_started_at.as_deref(), Some(at("2026-12-05T18:07:54.544058Z").to_rfc3339().as_str()));
    assert_eq!(a.low_usd.as_deref(), Some("0.008962"));
    assert_eq!(a.above_since.as_deref(), Some(at("2026-12-06T15:22:24.933753Z").to_rfc3339().as_str()));
    assert_eq!(a.rearms_at.as_deref(), Some(at("2026-12-07T15:22:24Z").to_rfc3339().replace("+00:00", ".933753+00:00").as_str()));
    // While below, the stretch, the hours and the low are stated.
    let mid: Vec<(DateTime<Utc>, f64)> = cycles.iter().copied().filter(|(t, _)| *t <= at("2026-12-06T05:50:06.667425Z")).collect();
    let a = run_alert(None, &mid, 7200).0.unwrap().alert.unwrap();
    assert!(a.active);
    assert_eq!(a.below_since, a.episode_started_at);
    assert_eq!(a.hours_below.as_deref(), Some("11.7"));
    assert!(a.text.starts_with("NOCK $0.009598 is below your $0.010000 ladder bottom, for 11.7 h (since 2026-12-05 18:07 UTC). Lowest since crossing: $0.008962 (2026-12-05 18:07 UTC)."), "{}", a.text);
}

#[test]
fn test_a_restart_neither_repeats_nor_swallows_the_push() {
    let cycles = episode_cycles();
    let split = cycles.iter().position(|(t, _)| *t >= at("2026-12-06T00:00:00Z")).unwrap();
    let (stored, first) = run_alert(None, &cycles[..split], 7200);
    assert_eq!(first.len(), 1);
    // The worker restarts: the previous block is the stored row, read back from JSON, and
    // the first cycle after it is not continuous (a gap past the schedule).
    let json = serde_json::to_string(&stored.unwrap()).unwrap();
    let read_back: BelowBottom = serde_json::from_str(&json).unwrap();
    let (t, spot) = cycles[split];
    let a = alert_next(read_back.alert.as_ref(), false, spot < 0.01, spot, 0.01, 24.0, t + chrono::Duration::hours(3));
    let next = block_with(a);
    assert_eq!(below_bottom_push(Some(&read_back), Some(&next)), None, "the same episode: never pushed again");
    // A restart with no stored block (the feature's first cycle) while below pushes once.
    let fresh = block_with(alert_next(None, false, true, spot, 0.01, 24.0, t));
    assert!(below_bottom_push(None, Some(&fresh)).is_some(), "never swallowed");
    // Through the cycle's own path: the stored envelope is the previous snapshot.
    let p = operator_profile(Some(operator_below_bottom()));
    let first = snapshot_with(real_raw(), &p, "2026-12-06T05:50:06Z", None);
    assert!(below_bottom_push(None, first.derived_metrics.below_bottom.as_ref()).is_some());
    let env = SnapshotEnvelope {
        meta: SnapshotMeta { generated_at: at("2026-12-06T05:50:06Z"), state_hash: compute_state_hash(&first), version: SNAPSHOT_SPEC_VERSION.to_string(), snapshot_id: Uuid::nil() },
        data: first,
    };
    let stored: SnapshotEnvelope = serde_json::from_str(&serde_json::to_string(&env).unwrap()).unwrap();
    let after_restart = snapshot_with(real_raw(), &p, "2026-12-06T09:00:00Z", Some(&stored));
    assert_eq!(below_bottom_push(stored.data.derived_metrics.below_bottom.as_ref(), after_restart.derived_metrics.below_bottom.as_ref()), None);
    let a = after_restart.derived_metrics.below_bottom.as_ref().unwrap().alert.as_ref().unwrap();
    assert_eq!(a.below_since.as_deref(), Some("2026-12-06T05:50:06+00:00"));
    // The top event carries the stretch's start as its since.
    let e = events_of(&after_restart).into_iter().find(|e| e["id"] == "below_bottom").unwrap();
    assert_eq!(e["tier"], "top");
    assert_eq!(e["since"], "2026-12-06T05:50:06+00:00");
    assert_eq!(e["card"], "accumulation_plan");
    // The directive is unchanged by the alert.
    assert_eq!(after_restart.derived_metrics.global_status.shot_advice_action, metrics(&real_raw(), &operator_profile(None)).global_status.shot_advice_action);
}

#[test]
fn test_the_alert_rearms_only_after_24_hours_above() {
    let cycles = episode_cycles();
    let (stored, _) = run_alert(None, &cycles, 7200);
    let last_t = cycles.last().unwrap().0;
    // After the last stored row: 30-minute cycles at its $0.011965 (no stored row later).
    let above_from = at("2026-12-06T15:22:24.933753Z");
    let step = |from: DateTime<Utc>, hours: i64, spot: f64| -> Vec<(DateTime<Utc>, f64)> { (1..=hours * 2).map(|i| (from + chrono::Duration::minutes(30 * i), spot)).collect() };
    // A dip below inside the 24 h is the same episode: no push, and the 24 h restart.
    let mut seq = step(last_t, 12, 0.011965);
    let dip_at = seq.last().unwrap().0 + chrono::Duration::minutes(30);
    seq.push((dip_at, 0.0099));
    seq.extend(step(dip_at, 23, 0.0105));
    let (s2, pushes) = run_alert(stored.clone(), &seq, 7200);
    assert!(pushes.is_empty(), "{pushes:?}");
    let a = s2.as_ref().unwrap().alert.as_ref().unwrap();
    assert!(!a.armed, "23 h after the dip: not yet");
    assert_eq!(a.low_usd.as_deref(), Some("0.008962"), "the episode's low is kept");
    // Straight through: armed at 24 h after 15:22:24Z, then a new crossing is pushed.
    let mut seq = step(last_t, 20, 0.011965);
    let (armed, pushes) = run_alert(stored.clone(), &seq, 7200);
    assert!(pushes.is_empty());
    let a = armed.as_ref().unwrap().alert.as_ref().unwrap();
    assert!(a.armed && a.episode_started_at.is_none(), "{a:?}");
    assert!(seq.iter().any(|(t, _)| *t >= above_from + chrono::Duration::hours(24)));
    let before_24 = seq.iter().filter(|(t, _)| *t < above_from + chrono::Duration::hours(24)).count();
    let (pre, _) = run_alert(stored.clone(), &seq[..before_24], 7200);
    assert!(!pre.unwrap().alert.unwrap().armed, "not before 24 h");
    let next_dip = seq.last().unwrap().0 + chrono::Duration::minutes(30);
    seq.push((next_dip, 0.0098));
    let (_, pushes) = run_alert(stored.clone(), &seq, 7200);
    assert_eq!(pushes.len(), 1);
    assert_eq!(pushes[0].0, next_dip);
    // A gap the worker cannot vouch for restarts the 24 h: no early re-arm after an outage.
    let gap = vec![(above_from + chrono::Duration::hours(30), 0.0115)];
    let a = alert_next(stored.as_ref().and_then(|b| b.alert.as_ref()), false, false, 0.0115, 0.01, 24.0, gap[0].0);
    assert!(!a.armed);
    assert_eq!(a.above_since.as_deref(), Some(gap[0].0.to_rfc3339().as_str()));
}

#[test]
fn test_the_push_joins_the_cycle_notification_without_changing_the_directive() {
    let p = operator_profile(Some(operator_below_bottom()));
    let data = snapshot_with(real_raw(), &p, "2026-12-06T05:50:06Z", None);
    let note = below_bottom_push(None, data.derived_metrics.below_bottom.as_ref()).unwrap();
    let action = data.derived_metrics.global_status.shot_advice_action.clone();
    let text = cycle_notification_with_closed(Some(&action), &action, "details", None, None, None, &[note.clone()], None).unwrap();
    assert!(text.contains(&note));
    assert!(text.contains(&format!("Directive unchanged: {action}")), "{text}");
    assert!(note.contains("$950.00 of it may fund the doubled LP tranches and the buy below the bottom, as set"), "{note}");
}

#[test]
fn test_below_the_bottom_every_tick_reads_the_chain() {
    assert_eq!(below_bottom_tick(TickPlan::Probe, true), TickPlan::Full("NOCK is below the ladder bottom: every tick reads the chain"));
    assert_eq!(below_bottom_tick(TickPlan::Probe, false), TickPlan::Probe);
    assert_eq!(below_bottom_tick(TickPlan::Full("the last cycle failed"), true), TickPlan::Full("the last cycle failed"));
    let p = operator_profile(Some(operator_below_bottom()));
    assert!(below_bottom_active(&snapshot_with(real_raw(), &p, "2026-12-06T05:50:06Z", None)));
    let mut above = p.clone();
    above.ladder_bottom_usd = Some(0.009);
    assert!(!below_bottom_active(&snapshot_with(real_raw(), &above, "2026-12-06T05:50:06Z", None)));
    assert!(!below_bottom_active(&snapshot_with(real_raw(), &operator_profile(None), "2026-12-06T05:50:06Z", None)));
}

#[test]
fn test_the_block_is_left_out_of_the_state_hash() {
    let p = operator_profile(Some(operator_below_bottom()));
    let a = snapshot_with(real_raw(), &p, "2026-12-06T05:50:06Z", None);
    let mut b = a.clone();
    let bb = b.derived_metrics.below_bottom.as_mut().unwrap();
    bb.alert.as_mut().unwrap().hours_below = Some("99.0".to_string());
    bb.signals = Some(BelowBottomSignals { line: "different".to_string(), ..Default::default() });
    assert_eq!(compute_state_hash(&a), compute_state_hash(&b));
    // The doubled deposits are in lp_rebuild, which is hashed.
    b.derived_metrics.lp_rebuild.suggestions[0].add_usd = "1.00".to_string();
    assert_ne!(compute_state_hash(&a), compute_state_hash(&b));
    // Without the setting no byte changes: the block is absent.
    let none = snapshot_with(real_raw(), &operator_profile(None), "2026-12-06T05:50:06Z", None);
    assert!(serde_json::to_value(&none).unwrap()["derived_metrics"].get("below_bottom").is_none());
}

#[test]
fn test_the_dip_zone_is_the_ladder_bottom_never_a_hard_coded_line() {
    // No plan, spot $0.009598, wallet USDC above dry-powder dust: DIP ZONE only with a bottom.
    let raw = real_raw();
    let mut p = operator_profile(None);
    p.lp_floor_tolerance_bps = 0;
    let with = metrics(&raw, &p);
    assert!(with.global_status.shot_advice_action.contains("DIP ZONE (No Buy Plan Configured)"), "{}", with.global_status.shot_advice_action);
    assert!(with.global_status.shot_advice_details.contains("is below your $0.0100 ladder bottom"), "{}", with.global_status.shot_advice_details);
    p.ladder_bottom_usd = None;
    let without = metrics(&raw, &p);
    assert!(!without.global_status.shot_advice_action.contains("DIP ZONE"), "{}", without.global_status.shot_advice_action);
    assert!(!without.global_status.shot_advice_details.contains("0.020"), "{}", without.global_status.shot_advice_details);
    // A spot under $0.020 but above the bottom is no dip zone either.
    p.ladder_bottom_usd = Some(0.009);
    assert!(!metrics(&raw, &p).global_status.shot_advice_action.contains("DIP ZONE"));
}

// ============================================================
// The signals
// ============================================================

fn operator_signals() -> SignalSettings {
    SignalSettings::from_config(&operator_below_bottom()).unwrap()
}

fn signals_at(rows: &[PriceRow], now: DateTime<Utc>) -> BelowBottomSignals {
    let closes = hourly_closes(rows, hour_start(now));
    signals_from_closes(&closes, &operator_signals())
}

#[test]
fn test_hourly_closes_are_the_last_reading_of_each_completed_hour() {
    let rows = vec![
        PriceRow { at: at("2026-12-04T22:04:21Z"), nock: Some(0.0101), eth: Some(1478.71) },
        PriceRow { at: at("2026-12-04T22:49:24Z"), nock: Some(0.010067), eth: Some(1308.53) },
        PriceRow { at: at("2026-12-04T22:54:21Z"), nock: Some(0.010031), eth: Some(1395.51) },
        PriceRow { at: at("2026-12-04T23:09:21Z"), nock: None, eth: Some(1283.92) },
        PriceRow { at: at("2026-12-04T23:59:00Z"), nock: Some(0.010031), eth: None },
        PriceRow { at: at("2026-12-05T00:01:00Z"), nock: Some(0.0099), eth: Some(1400.0) },
    ];
    let c = hourly_closes(&rows, at("2026-12-05T00:00:00Z"));
    assert_eq!(c.len(), 2, "the current hour is not closed");
    // The 22:49 wick to $1308.53 is not the close; the 22:54 reading is.
    assert_eq!(c[0], HourClose { hour: at("2026-12-04T22:00:00Z"), nock: Some(0.010031), eth: Some(1395.51) });
    // Each series keeps its own last reading.
    assert_eq!(c[1], HourClose { hour: at("2026-12-04T23:00:00Z"), nock: Some(0.010031), eth: Some(1283.92) });
}

#[test]
fn test_a_bottom_may_be_in_fires_about_06z_on_12_06_and_not_on_the_12_05_wick() {
    let rows = price_rows();
    // 12-05 05Z to 11Z: no fire on hourly closes.
    for h in 5..=11 {
        let s = signals_at(&rows, at(&format!("2026-12-05T{h:02}:30:00Z")));
        assert_eq!(s.status, "measured");
        assert!(!s.bottom_may_be_in, "12-05 {h:02}Z: {}", s.line);
    }
    // The same window on raw single readings (each reading its own "close") fires: the
    // 22:49Z and 23:09Z ETH wicks ($1308.53, $1283.92) set the ETH low.
    let raw_closes: Vec<HourClose> = rows.iter().map(|r| HourClose { hour: r.at, nock: r.nock, eth: r.eth }).collect();
    let raw_fires = (5..=11).any(|h| {
        let now = at(&format!("2026-12-05T{h:02}:30:00Z"));
        let upto: Vec<HourClose> = raw_closes.iter().filter(|c| c.hour < hour_start(now)).cloned().collect();
        signals_from_closes(&upto, &operator_signals()).bottom_may_be_in
    });
    assert!(raw_fires, "raw minima would have fired on 12-05: the wick case");
    // 12-06: first fires with the 05Z close (the 06Z cycles), 8-9 h before the 14:50Z rally.
    let first = (0..24)
        .map(|h| at(&format!("2026-12-06T{h:02}:30:00Z")))
        .find(|t| signals_at(&rows, *t).bottom_may_be_in)
        .expect("fires on 12-06");
    assert_eq!(first, at("2026-12-06T06:30:00Z"));
    let s = signals_at(&rows, first);
    assert_eq!(s.through_hour.as_deref(), Some("2026-12-06T05:00:00+00:00"));
    assert_eq!(s.nock_low_usd.as_deref(), Some("0.008962"));
    assert_eq!(s.nock_hours_since_low, Some(10));
    assert_eq!(s.eth_low_usd.as_deref(), Some("1278.49"));
    assert_eq!(s.eth_rebound_pct.as_deref(), Some("8.3"));
    assert_eq!(s.eth_fade_pct.as_deref(), Some("0.9"));
    assert_eq!(s.nock_pct_above_low.as_deref(), Some("7.1"));
    assert!(s.falling_knife, "the low is 10 h old, within 12 h");
    // The card's wording: measured numbers, observed and not, a description, no forecast.
    let s = signals_at(&rows, at("2026-12-06T08:30:00Z"));
    assert_eq!(
        s.line,
        "NOCK $0.009412: no new low for 12 h, 5.0% above it; ETH +9.6% off its 72 h low and within 0.0% of its high since (hourly closes through 2026-12-06 07:00 UTC). Observed: a bottom may be in. Not observed: falling knife."
    );
    assert!(s.note.contains("never change an amount or the directive"));
    // At the low itself: a falling knife, no bottom.
    let s = signals_at(&rows, at("2026-12-05T19:30:00Z"));
    assert!(s.falling_knife && !s.bottom_may_be_in);
    assert!(s.line.starts_with("NOCK $0.008962: a new 72 h low this hour;"), "{}", s.line);
    // After the rally NOCK is too far above its low.
    assert!(!signals_at(&rows, at("2026-12-06T20:30:00Z")).bottom_may_be_in);
}

#[test]
fn test_signals_with_too_little_history_say_so() {
    let rows = price_rows();
    let s = signals_at(&rows[..1], at("2026-12-02T05:00:00Z"));
    assert_eq!(s.status, "insufficient");
    assert!(s.line.starts_with("Signals: not measured ("), "{}", s.line);
    assert!(!s.bottom_may_be_in && !s.falling_knife);
    assert_eq!(signals_from_closes(&[], &operator_signals()).status, "insufficient");
    // A NOCK price rebuilt from a stored price-source pool matches floor_breach's spot.
    let v = usd_per_nock_from_pool(V4_SQRT, "USDC", 6, 16).unwrap();
    assert_eq!(format!("{:.6}", v), "0.009598");
    assert!(usd_per_nock_from_pool(V4_SQRT, "WETH", 18, 16).is_none());
}

#[test]
fn test_the_signals_cache_serves_one_utc_hour() {
    let h = at("2026-12-06T06:00:00Z");
    assert!(signals_cache_fresh(h, 72.0, at("2026-12-06T06:59:59Z"), 72.0));
    assert!(!signals_cache_fresh(h, 72.0, at("2026-12-06T07:00:00Z"), 72.0));
    assert!(!signals_cache_fresh(h, 72.0, at("2026-12-06T06:10:00Z"), 48.0));
}

// ============================================================
// MCP text, shared by both transports
// ============================================================

/// The 05:50:06Z snapshot with the signals of its hour, as both transports see it.
fn mcp_case() -> Value {
    let p = operator_profile(Some(operator_below_bottom()));
    let mut data = snapshot_with(real_raw(), &p, "2026-12-06T05:50:06Z", None);
    let mut sig = signals_at(&price_rows(), at("2026-12-06T06:30:00Z"));
    sig.computed_at = Some("2026-12-06T06:30:00+00:00".to_string());
    data.derived_metrics.below_bottom.as_mut().unwrap().signals = Some(sig);
    // The wall-clock fields compute_derived_metrics stamps with now, pinned for the golden.
    let t = "2026-12-06T05:50:06+00:00".to_string();
    let dm = &mut data.derived_metrics;
    dm.global_status.high_water_mark_date = t.clone();
    dm.asset_aggregation_series.time_points = vec![t.clone(); dm.asset_aggregation_series.time_points.len()];
    dm.total_value_vs_baseline.time_points = vec![t.clone(); dm.total_value_vs_baseline.time_points.len()];
    dm.strategy_counterfactual.time_points = vec![t; dm.strategy_counterfactual.time_points.len()];
    serde_json::to_value(&data).unwrap()
}

#[test]
fn test_golden_below_bottom_text() {
    let data = mcp_case();
    let text = below_bottom_lines(&data);
    assert!(text.starts_with("• Below the ladder bottom: ACTIVE. NOCK $0.009598 is below your $0.010000 ladder bottom"), "{text}");
    assert!(text.contains("  LP tranches: ×2 of the usual: $1287.22 of deposits instead of the usual $643.60"), "{text}");
    assert!(text.contains("  Buy with the USDC saved: Waiting for this price saved $"), "{text}");
    assert!(text.contains("(mint_math)") && text.contains("(full_range_ratio)"), "{text}");
    assert!(text.contains("  Signals: NOCK $0.009598: no new low for 10 h"), "{text}");
    // Nothing without the block.
    let none = serde_json::to_value(&snapshot_with(real_raw(), &operator_profile(None), "2026-12-06T05:50:06Z", None)).unwrap();
    assert_eq!(below_bottom_lines(&none), "");
    // The golden file the stdio binary is checked against.
    let doc = serde_json::json!({ "active_2026_12_06_0550": { "data": data, "text": text } });
    let actual = format!("{}\n", serde_json::to_string_pretty(&doc).unwrap());
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/below_bottom/golden_below_bottom_text.json");
    if std::env::var("NOCKNOCK_BLESS_GOLDEN").is_ok() {
        std::fs::write(path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(path).expect("testdata/below_bottom/golden_below_bottom_text.json is checked in");
    assert!(actual == expected, "below-bottom text changed; compare {path} with a fresh NOCKNOCK_BLESS_GOLDEN=1 run and `git diff` it");
}

#[test]
fn test_the_worker_transport_appends_the_section() {
    let data = mcp_case();
    let advice = format_shot_advice_text(&data);
    let full = crate::below_bottom_text::with_below_bottom(&advice, &data);
    assert_eq!(full, format!("{advice}\n{}", below_bottom_lines(&data).trim_end()));
    let src = include_str!("mcp_http.rs");
    assert!(src.contains("&crate::below_bottom_text::with_below_bottom("));
    // The settings a rule still needs are named in the text.
    let mut cfg = operator_below_bottom();
    cfg.lookback_hours = None;
    let d = serde_json::to_value(&snapshot_with(real_raw(), &operator_profile(Some(cfg)), "2026-12-06T05:50:06Z", None)).unwrap();
    assert!(below_bottom_lines(&d).contains("The signals rule is off until set: operator_profile.below_bottom.lookback_hours."));
    let _ = Utc.timestamp_opt(0, 0);
}

// ============================================================
// The price query, run for real against a scratch PostgreSQL
// ============================================================
//   NOCKNOCK_SCRATCH_DATABASE_URL=postgres://…/nocknock_scratch cargo test scratch_database -- --ignored --test-threads=1

#[tokio::test]
#[ignore = "needs NOCKNOCK_SCRATCH_DATABASE_URL (a migrated scratch PostgreSQL)"]
async fn test_below_bottom_price_sql_against_a_scratch_database() {
    let url = std::env::var("NOCKNOCK_SCRATCH_DATABASE_URL").expect("NOCKNOCK_SCRATCH_DATABASE_URL is set");
    let db = PgPool::connect(&url).await.expect("scratch database reachable");
    let name: String = sqlx::query("SELECT current_database() AS n").fetch_one(&db).await.unwrap().get("n");
    assert!(name.ends_with("_scratch"), "refusing to run against database {name:?}: its name must end in _scratch");
    sqlx::migrate!("./migrations").run(&db).await.expect("every migration applies");
    // This test's own rows, in 2099, where no real snapshot is.
    let (since, until) = (at("2099-01-01T00:00:00Z"), at("2099-01-02T00:00:00Z"));
    let cleanup = |db: PgPool| async move {
        sqlx::query("DELETE FROM snapshots WHERE generated_at >= $1 AND generated_at < $2").bind(since).bind(until).execute(&db).await.unwrap();
    };
    cleanup(db.clone()).await;
    // 1: the stored spot and ETH price. 2: no floor_breach, the NOCK price from the stored
    // price-source pool (the real v4 sqrt price of 05:50:06Z). 3: neither.
    let with_spot = serde_json::json!({ "derived_metrics": { "floor_breach": { "spot_price_usd": "0.009598" }, "global_status": { "eth_price_usd": "1384.55" } } });
    let from_pool = serde_json::json!({
        "derived_metrics": { "global_status": { "eth_price_usd": "1390.00" } },
        "positions": [
            { "pool_id": "0xother", "is_price_source": false, "token0": { "symbol": "WETH", "decimals": 18 }, "token1": { "symbol": "NOCK", "decimals": 16 } },
            { "pool_id": V4_POOL, "is_price_source": true, "token0": { "symbol": "USDC", "decimals": 6 }, "token1": { "symbol": "NOCK", "decimals": 16 } }
        ],
        "pool_mechanics": [ { "pool_id": "0xother", "sqrt_price_x96": BET_SQRT }, { "pool_id": V4_POOL, "sqrt_price_x96": V4_SQRT } ]
    });
    let neither = serde_json::json!({ "derived_metrics": { "global_status": {} } });
    for (i, (t, data)) in [("2099-01-01T01:10:00Z", with_spot), ("2099-01-01T02:20:00Z", from_pool), ("2099-01-01T03:30:00Z", neither)].into_iter().enumerate() {
        sqlx::query("INSERT INTO snapshots (snapshot_id, generated_at, state_hash, version, data) VALUES ($1, $2, $3, $4, $5)")
            .bind(Uuid::new_v4())
            .bind(at(t))
            .bind(format!("{:064}", i))
            .bind(SNAPSHOT_SPEC_VERSION)
            .bind(data)
            .execute(&db)
            .await
            .unwrap();
    }
    let rows = fetch_price_rows(&db, since, until).await.unwrap();
    let before_first = fetch_price_rows(&db, since, at("2099-01-01T01:10:00Z")).await.unwrap();
    cleanup(db.clone()).await;
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0], PriceRow { at: at("2099-01-01T01:10:00Z"), nock: Some(0.009598), eth: Some(1384.55) });
    assert_eq!(format!("{:.6}", rows[1].nock.unwrap()), "0.009598");
    assert_eq!(rows[1].eth, Some(1390.0));
    assert_eq!(rows[2], PriceRow { at: at("2099-01-01T03:30:00Z"), nock: None, eth: None });
    // The window's upper end is open.
    assert!(before_first.is_empty());
}
