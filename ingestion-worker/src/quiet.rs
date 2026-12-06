//! Cheap evidence that nothing has moved, checked before a full cycle is paid for.
//!
//! A full cycle is about 170 RPC requests. Most of the time nothing it reads has changed
//! in a way the operator acts on, and two requests can show that:
//!
//! 1. the wallet's transaction count (`eth_getTransactionCount`): unchanged means the
//!    wallet has sent nothing, so it has not minted, withdrawn, collected, staked or
//!    swapped; and
//! 2. the NOCK token's `Transfer` logs since the block of the last full cycle
//!    (`eth_getLogs`): none means no swap in any NOCK pool, so no NOCK price moved, and
//!    no NOCK reached or left any position or the wallet.
//!
//! When both say "nothing", the scheduled tick skips the cycle and the last snapshot
//! stands. Anything else (a change, a failed check, no baseline) runs the full cycle.
//!
//! What this evidence does NOT cover, and so what a standing snapshot may be stale in:
//! the ETH and AERO prices, the gas price, fees earned in pools without a NOCK leg (the
//! ETH/USDC range), rewards that accrue with time, and tokens other than NOCK sent TO the
//! wallet. Those are read by the next full cycle, which is forced once the snapshot is
//! `idle_sync_window_seconds` old while a viewer is present, and
//! `quiet_full_read_seconds` old otherwise. `POST /v1/ingest` always runs a full cycle.

use crate::*;
use std::time::{Duration, Instant};

/// The chain as it was just before the last full cycle's reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ChainBaseline {
    /// The latest block before the cycle's first read. The probe looks at every block
    /// after it, so a change during the cycle itself is seen again: one extra cycle at
    /// worst, never a missed change.
    pub(crate) block: u64,
    pub(crate) wallet_nonce: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ProbeVerdict {
    Quiet,
    /// Something moved; the text says what, for the log.
    Moved(String),
}

/// Pure. `nock_transfer_logs` is the number of NOCK Transfer logs after the baseline block.
pub(crate) fn probe_verdict(baseline: &ChainBaseline, wallet_nonce_now: u64, nock_transfer_logs: usize) -> ProbeVerdict {
    if wallet_nonce_now != baseline.wallet_nonce {
        return ProbeVerdict::Moved(format!("the wallet's transaction count went from {} to {}", baseline.wallet_nonce, wallet_nonce_now));
    }
    if nock_transfer_logs > 0 {
        return ProbeVerdict::Moved(format!("{nock_transfer_logs} NOCK transfer(s) since block {}", baseline.block));
    }
    ProbeVerdict::Quiet
}

/// What a scheduled tick does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TickPlan {
    /// Run the full cycle; the text says why.
    Full(&'static str),
    /// Check the cheap evidence first.
    Probe,
}

/// Pure. `since_last_full` is the time since the last full cycle STARTED.
pub(crate) fn tick_plan(
    since_last_full: Option<Duration>,
    last_cycle_failed: bool,
    has_baseline: bool,
    viewer_present: bool,
    idle_window_seconds: u64,
    quiet_full_read_seconds: u64,
) -> TickPlan {
    let Some(since) = since_last_full else {
        return TickPlan::Full("no cycle has run yet");
    };
    if last_cycle_failed {
        return TickPlan::Full("the last cycle failed");
    }
    if !has_baseline {
        return TickPlan::Full("there is nothing to compare the chain against");
    }
    let limit = max_snapshot_age_seconds(viewer_present, idle_window_seconds, quiet_full_read_seconds);
    if since.as_secs() >= limit {
        return TickPlan::Full("the snapshot has reached the age at which it is read again whatever the evidence says");
    }
    TickPlan::Probe
}

/// While NOCK is below the ladder bottom (#198) every tick reads the chain in full: the ETH
/// price and the signals stay no staler than the tick, and the alert's clocks keep running.
/// A full read already planned stays as it is. Pure.
pub(crate) fn below_bottom_tick(plan: TickPlan, below_bottom_active: bool) -> TickPlan {
    match plan {
        TickPlan::Probe if below_bottom_active => TickPlan::Full("NOCK is below the ladder bottom: every tick reads the chain"),
        other => other,
    }
}

/// The oldest a snapshot may get while the cheap evidence keeps saying nothing moved.
/// Pure. With a viewer present it is the idle window; otherwise `quiet_full_read_seconds`
/// (never shorter than the idle window).
pub(crate) fn max_snapshot_age_seconds(viewer_present: bool, idle_window_seconds: u64, quiet_full_read_seconds: u64) -> u64 {
    if viewer_present {
        idle_window_seconds.max(1)
    } else {
        quiet_full_read_seconds.max(idle_window_seconds).max(1)
    }
}

/// A JSON-RPC quantity ("0x1a") as a number. Pure.
pub(crate) fn parse_hex_quantity(v: Option<&serde_json::Value>) -> Option<u64> {
    let s = v?.as_str()?.strip_prefix("0x")?;
    (!s.is_empty()).then(|| u64::from_str_radix(s, 16).ok()).flatten()
}

async fn wallet_nonce(client: &Client, url: &str, wallet: &str) -> Result<u64> {
    let payload = json!({ "jsonrpc": "2.0", "id": 91, "method": "eth_getTransactionCount", "params": [wallet, "latest"] });
    let resp = post_rpc_with_retry(client, url, &payload, 1).await.ok_or_else(|| anyhow::anyhow!("eth_getTransactionCount gave no answer"))?;
    parse_hex_quantity(resp.get("result")).ok_or_else(|| anyhow::anyhow!("eth_getTransactionCount answered no number"))
}

/// The baseline for a full cycle that is about to start: two requests.
pub(crate) async fn read_baseline(client: &Client, url: &str, wallet: &str) -> Result<ChainBaseline> {
    let payload = json!({ "jsonrpc": "2.0", "id": 90, "method": "eth_blockNumber", "params": [] });
    let resp = post_rpc_with_retry(client, url, &payload, 1).await.ok_or_else(|| anyhow::anyhow!("eth_blockNumber gave no answer"))?;
    let block = parse_hex_quantity(resp.get("result")).ok_or_else(|| anyhow::anyhow!("eth_blockNumber answered no number"))?;
    Ok(ChainBaseline { block, wallet_nonce: wallet_nonce(client, url, wallet).await? })
}

/// The cheap evidence: two requests. `Err` when either gave no usable answer; the caller
/// then runs the full cycle.
pub(crate) async fn probe(client: &Client, url: &str, wallet: &str, baseline: &ChainBaseline) -> Result<ProbeVerdict> {
    let nonce = wallet_nonce(client, url, wallet).await?;
    if nonce != baseline.wallet_nonce {
        return Ok(probe_verdict(baseline, nonce, 0));
    }
    let payload = json!({
        "jsonrpc": "2.0",
        "id": 92,
        "method": "eth_getLogs",
        "params": [{
            "address": NOCK_BASE,
            "topics": [TRANSFER_EVENT_TOPIC],
            "fromBlock": format!("0x{:x}", baseline.block + 1),
            "toBlock": "latest"
        }]
    });
    let resp = post_rpc_with_retry(client, url, &payload, 1).await.ok_or_else(|| anyhow::anyhow!("eth_getLogs gave no answer"))?;
    let logs = resp.get("result").and_then(|r| r.as_array()).ok_or_else(|| anyhow::anyhow!("eth_getLogs answered no list"))?;
    Ok(probe_verdict(baseline, nonce, logs.len()))
}

/// The wallet and RPC URL the evidence is read with, when both are configured.
fn probe_target(state: &AppState) -> Option<(String, String)> {
    let key = state.config.alchemy_api_keys.first().cloned().unwrap_or_default();
    let wallet = state.config.tracked_wallets.first()?.clone();
    (!key.is_empty() && key != "YOUR_ALCHEMY_API_KEY").then(|| (format!("https://base-mainnet.g.alchemy.com/v2/{key}"), wallet))
}

/// The baseline for the cycle about to start, or None when it cannot be read (the next
/// tick then runs a full cycle instead of trusting a comparison it cannot make).
pub(crate) async fn baseline_for_cycle(state: &Arc<AppState>) -> Option<ChainBaseline> {
    let (url, wallet) = probe_target(state)?;
    match read_baseline(&state.http_client, &url, &wallet).await {
        Ok(b) => Some(b),
        Err(e) => {
            tracing::warn!("no baseline for the quiet check: {e}");
            None
        }
    }
}

/// One scheduled tick: the full cycle, or the cheap check that lets the snapshot stand.
pub(crate) async fn run_scheduled_tick(state: &Arc<AppState>) -> Result<()> {
    let now = Instant::now();
    let failed = state.last_ingest_error.lock().map(|slot| slot.is_some()).unwrap_or(true);
    let baseline = state.presence.baseline();
    let plan = tick_plan(
        state.presence.since_last_full_cycle(now),
        failed,
        baseline.is_some(),
        state.presence.viewer_present(now),
        state.idle_window_seconds(),
        state.config.quiet_full_read_seconds,
    );
    let below = state.latest_snapshot.lock().await.as_ref().map_or(false, |s| below_bottom_active(&s.data));
    let plan = below_bottom_tick(plan, below);
    if let (TickPlan::Probe, Some(baseline), Some((url, wallet))) = (&plan, baseline, probe_target(state)) {
        // The schedule counts from this tick whether or not a cycle follows.
        state.presence.note_tick(now);
        match probe(&state.http_client, &url, &wallet, &baseline).await {
            Ok(ProbeVerdict::Quiet) => {
                state.presence.note_quiet_check(Utc::now());
                tracing::info!("nothing moved since block {}: the snapshot stands", baseline.block);
                return Ok(());
            }
            Ok(ProbeVerdict::Moved(what)) => tracing::info!("running a cycle: {what}"),
            Err(e) => tracing::warn!("the quiet check gave no answer ({e}): running a cycle"),
        }
    } else if let TickPlan::Full(why) = &plan {
        tracing::info!("running a cycle: {why}");
    }
    run_cycle_tracked(state).await
}
