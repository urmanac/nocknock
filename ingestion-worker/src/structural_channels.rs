//! The structural channels (issue #200, operator decision 2026-12-15):
//! `derived_metrics.structural_channels`. Pure: hourly closes in, channels out, no I/O.
//!
//! **The series** is NOCK's USD price on hourly closes: the last stored reading of each
//! completed UTC hour (`below_bottom::hourly_closes`), read at most once an hour by
//! `below_bottom::price_history_for_cycle`, the same read the below-bottom signals use. An
//! hour with no stored reading has no close. Each close is stamped with the END of its hour.
//!
//! **A channel** is a moving average of its last 20 closes (`CHANNEL_CLOSES`), or of its
//! closes since it started when it holds fewer, with bands at 1 and 2 standard deviations
//! (population) of the same closes. No regression is fitted; the schema keeps the name
//! `RegressionChannel` for its consumers.
//!
//! **The break rule** is `operator_profile.structural_channels` {`band_sigma`,
//! `closes_outside`}, with no defaults: off until both are set, and then no close is
//! compared with a band. On: a close is outside when it is above `mean + band_sigma × sd`
//! or below `mean − band_sigma × sd` of the 20 closes ending AT that close. `closes_outside`
//! closes in a row outside, on the same side, each one hour after the one before, end the
//! channel at the first of them: `break_point` and `end_time` are that close's time and its
//! lines stop there. It is kept in the list (a ghost) and a new channel starts at that same
//! close, from its closes alone. A channel is not tested until it holds 20 closes.
//!
//! **Stable under a sliding window.** `CHANNEL_LOADED_HOURS` of closes are loaded and the
//! last `CHANNEL_PUBLISHED_HOURS` are published. Whether a run starts at a close (`candidate`)
//! depends only on that close, the 19 before it and the run after it, never on where the
//! loaded window starts. A break is the first candidate at least 19 closes after the break
//! before it. So after 19 closes in a row that start no run, every way of counting agrees:
//! the next break is the first candidate after them, whatever happened before, and the
//! channel they are in holds 20 closes by their end. When such a stretch ends at or before
//! the first published close, every published break and every published line point is the
//! same for any earlier start of the loaded window, so a published break does not vanish or
//! move because the window slid. The first channel of the loaded window has no known start:
//! it is published only where it holds 20 closes, so its points do not depend on the
//! window's start either. `window.settled` is true then, and also when no close left the
//! loaded window in this hour (a young history: the count still starts where it did an hour
//! ago). It is false only when a close left and no such stretch is loaded before the first
//! published close; on the stored prices of 2026-12-02..23 that never happens with these
//! windows, and with much shorter ones it does and a break does move
//! (`tests_structural_channels.rs`).
//!
//! The block is left out of the state hash. It is a measurement: it never changes the
//! directive, an event, a push or an amount, and neither notify.rs nor events.rs reads it.
use crate::*;

/// The closes of one line point: the last 20 of the channel.
pub(crate) const CHANNEL_CLOSES: usize = 20;
/// Hours of stored readings loaded. A measurement window, stated in the block; not a setting.
pub(crate) const CHANNEL_LOADED_HOURS: i64 = 336;
/// Hours published, ending at the last completed UTC hour. Stated in the block; not a setting.
pub(crate) const CHANNEL_PUBLISHED_HOURS: i64 = 168;
pub(crate) const CHANNEL_SERIES: &str = "nock_usd_hourly_close";
/// What a snapshot stored before #200's channels carried: a channel on the stored total
/// portfolio value, one point per stored row.
pub(crate) const CHANNEL_SERIES_BEFORE_200: &str = "total_portfolio_usd_stored_rows";
pub(crate) const CHANNELS_KEY: &str = "operator_profile.structural_channels";

pub(crate) const CHANNELS_NOTE: &str = "NOCK's USD price on hourly closes: the last stored reading of each completed UTC hour, stamped with the end of that hour. An hour with no stored reading has no close. Each line point is the mean of the channel's last 20 closes (of its closes since it started, when it holds fewer) with bands at 1 and 2 standard deviations of the same closes. No regression is fitted. Descriptive only: it changes no directive, event, push or amount, and it is not a forecast.";

pub(crate) const HISTORY_UNREADABLE: &str = "the stored history could not be read this cycle";
pub(crate) const HISTORY_CARRIED: &str = "the stored history could not be read this cycle; the last hourly closes read are used";

/// The loaded and published windows, in hours. `production()` is what the worker uses; the
/// tests also slide shorter ones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ChannelWindows {
    pub(crate) loaded_hours: i64,
    pub(crate) published_hours: i64,
}

impl ChannelWindows {
    pub(crate) fn production() -> ChannelWindows {
        ChannelWindows { loaded_hours: CHANNEL_LOADED_HOURS, published_hours: CHANNEL_PUBLISHED_HOURS }
    }
}

/// The break rule's two settings, both valid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BreakSettings {
    pub(crate) band_sigma: f64,
    pub(crate) closes_outside: usize,
}

/// One hourly close of NOCK: the end of its UTC hour and the price.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ChannelClose {
    pub(crate) at: DateTime<Utc>,
    pub(crate) usd: f64,
}

/// The rule's state from the operator's settings, and the settings when it is on. No
/// default: a missing key leaves the rule off, an invalid one is named. Pure.
pub(crate) fn break_rule_state(cfg: Option<&StructuralChannelsConfig>) -> (ChannelBreakRule, Option<BreakSettings>) {
    let band_sigma = cfg.and_then(|c| c.band_sigma);
    let closes_outside = cfg.and_then(|c| c.closes_outside);
    let key = |n: &str| format!("{CHANNELS_KEY}.{n}");
    let mut missing = Vec::new();
    let mut invalid = Vec::new();
    match band_sigma {
        None => missing.push(key("band_sigma")),
        Some(s) if !(s.is_finite() && s > 0.0) => invalid.push(format!("{} must be a number above 0", key("band_sigma"))),
        _ => {}
    }
    match closes_outside {
        None => missing.push(key("closes_outside")),
        Some(n) if n < 1 => invalid.push(format!("{} must be a whole number of 1 or more", key("closes_outside"))),
        _ => {}
    }
    let shell = |state: &str, reason: String| ChannelBreakRule {
        state: state.to_string(),
        reason,
        // Echoed as written. A value that is not a finite number has no JSON form.
        band_sigma: band_sigma.filter(|s| s.is_finite()),
        closes_outside,
    };
    if !invalid.is_empty() {
        return (shell("invalid", format!("The break rule is off: {}. No close is compared with a band, so no break is measured.", invalid.join("; "))), None);
    }
    if !missing.is_empty() {
        return (shell("off", format!("The break rule is off until set: {}. There is no default. No close is compared with a band, so no break is measured.", missing.join(", "))), None);
    }
    let (s, n) = (band_sigma.unwrap_or_default(), closes_outside.unwrap_or_default());
    let run = if n == 1 { "1 hourly close is".to_string() } else { format!("{n} hourly closes in a row, each one hour after the one before, are") };
    let text = format!(
        "The break rule is on: a channel ends when {run} outside the {} sigma band of the 20 closes ending at that close, on the same side. It ends at the first of them and a new channel starts there. A channel is not tested until it holds 20 closes.",
        sigma_text(s)
    );
    (shell("on", text), Some(BreakSettings { band_sigma: s, closes_outside: n as usize }))
}

fn sigma_text(s: f64) -> String {
    format!("{s}")
}

/// Mean and population standard deviation of a window, measured from its first close so
/// that a flat window has a band of exactly zero width, and how far its last close is
/// from the mean. Pure.
fn window_stats(w: &[ChannelClose]) -> (f64, f64, f64) {
    let base = w[0].usd;
    let n = w.len() as f64;
    let mean = w.iter().map(|c| c.usd - base).sum::<f64>() / n;
    let var = w.iter().map(|c| (c.usd - base - mean).powi(2)).sum::<f64>() / n;
    let last = w[w.len() - 1].usd - base;
    (base + mean, var.sqrt(), last - mean)
}

/// Per close: +1 above the band of the 20 closes ending at it, −1 below, 0 inside or
/// when fewer than 20 closes end at it. A close on the band line is inside. Pure.
pub(crate) fn band_sides(closes: &[ChannelClose], band_sigma: f64) -> Vec<i8> {
    (0..closes.len())
        .map(|i| {
            if i + 1 < CHANNEL_CLOSES {
                return 0;
            }
            let (_, sd, dev) = window_stats(&closes[i + 1 - CHANNEL_CLOSES..=i]);
            let band = band_sigma * sd;
            if dev > band {
                1
            } else if dev < -band {
                -1
            } else {
                0
            }
        })
        .collect()
}

/// Whether a run starts at close `i`: `n` closes from it on are outside on the same side,
/// each one hour after the one before. It reads closes `i − 19` to `i + n − 1` and nothing
/// else. False while the run's last close is not loaded yet. Pure.
pub(crate) fn candidate(closes: &[ChannelClose], sides: &[i8], i: usize, n: usize) -> bool {
    i + 1 >= CHANNEL_CLOSES
        && i + n <= closes.len()
        && sides[i] != 0
        && (i..i + n).all(|j| sides[j] == sides[i])
        && (i..i + n - 1).all(|j| (closes[j + 1].at - closes[j].at).num_seconds() == 3600)
}

/// One channel of the loaded closes: where it starts, the close it broke at and on which
/// side, and whether it started at a break (the first one starts at the window's edge).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ChannelSpan {
    pub(crate) start: usize,
    pub(crate) end: Option<usize>,
    pub(crate) side: i8,
    pub(crate) from_break: bool,
}

/// The channels of the loaded closes, counted from the first one: each break is the first
/// candidate at least 19 closes after the channel's start. Pure.
pub(crate) fn channel_spans(closes: &[ChannelClose], rule: Option<&BreakSettings>) -> Vec<ChannelSpan> {
    let mut spans = Vec::new();
    let (mut start, mut from_break) = (0usize, false);
    if let Some(r) = rule {
        let sides = band_sides(closes, r.band_sigma);
        let mut i = start + CHANNEL_CLOSES - 1;
        while i + r.closes_outside <= closes.len() {
            if candidate(closes, &sides, i, r.closes_outside) {
                spans.push(ChannelSpan { start, end: Some(i), side: sides[i], from_break });
                start = i;
                from_break = true;
                i = start + CHANNEL_CLOSES - 1;
            } else {
                i += 1;
            }
        }
    }
    spans.push(ChannelSpan { start, end: None, side: 0, from_break });
    spans
}

/// The first close that ends 19 closes in a row at which no run starts, each of them with
/// 19 closes before it and its run's closes loaded. From it on, the breaks and the line
/// points are the same wherever the loaded window starts. Pure.
pub(crate) fn settle_index(closes: &[ChannelClose], rule: &BreakSettings) -> Option<usize> {
    let sides = band_sides(closes, rule.band_sigma);
    let mut quiet = 0usize;
    let mut i = CHANNEL_CLOSES - 1;
    while i + rule.closes_outside <= closes.len() {
        if candidate(closes, &sides, i, rule.closes_outside) {
            quiet = 0;
        } else {
            quiet += 1;
            if quiet >= CHANNEL_CLOSES - 1 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn usd(v: f64) -> String {
    format!("{:.8}", v)
}

/// The block for a history that could not be read, with nothing carried: no channel and
/// no close, and the reason. Nothing is invented. Pure.
pub(crate) fn channels_unavailable(cfg: Option<&StructuralChannelsConfig>, windows: ChannelWindows) -> StructuralChannels {
    let (break_rule, _) = break_rule_state(cfg);
    StructuralChannels {
        channels: Vec::new(),
        series: CHANNEL_SERIES.to_string(),
        status: Some("unavailable".to_string()),
        reason: Some(HISTORY_UNREADABLE.to_string()),
        break_rule: Some(break_rule),
        window: Some(ChannelWindow {
            loaded_hours: windows.loaded_hours,
            published_hours: windows.published_hours,
            from: None,
            through: None,
            closes_loaded: 0,
            closes_published: 0,
            settled: None,
        }),
        closes: Vec::new(),
        computed_at: None,
        note: Some(CHANNELS_NOTE.to_string()),
        detail_note: None,
    }
}

/// The channels from hourly closes of completed hours. `through` is the start of the
/// current UTC hour, which is the end of the last completed one: closes of the
/// `loaded_hours` before it are used and those of the last `published_hours` are
/// published. Closes in any order; one without a NOCK price is no close. Pure.
pub(crate) fn channels_from_closes(
    hourly: &[HourClose],
    cfg: Option<&StructuralChannelsConfig>,
    through: DateTime<Utc>,
    windows: ChannelWindows,
) -> StructuralChannels {
    let (break_rule, rule) = break_rule_state(cfg);
    let hour = chrono::Duration::hours(1);
    let loaded_from = through - chrono::Duration::hours(windows.loaded_hours);
    let mut closes: Vec<ChannelClose> = hourly
        .iter()
        .filter(|c| c.hour >= loaded_from && c.hour < through)
        .filter_map(|c| c.nock.filter(|v| v.is_finite() && *v > 0.0).map(|v| ChannelClose { at: c.hour + hour, usd: v }))
        .collect();
    closes.sort_by_key(|c| c.at);
    closes.dedup_by_key(|c| c.at);
    // The first close time that is published, and the last.
    let from = through - chrono::Duration::hours(windows.published_hours) + hour;
    let first = closes.iter().position(|c| c.at >= from);
    let spans = channel_spans(&closes, rule.as_ref());
    // Whether a close left the loaded window in this hour: the hour just before it has one.
    let left = hourly.iter().any(|c| c.hour == loaded_from - hour && c.nock.is_some_and(|v| v.is_finite() && v > 0.0));
    let settled = rule.as_ref().map(|r| match (settle_index(&closes, r), first) {
        (Some(p), Some(f)) if p <= f => true,
        _ => !left,
    });

    let mut channels = Vec::new();
    if let Some(f) = first {
        for span in &spans {
            // The first channel has no known start: only where it holds 20 closes.
            let full_at = span.start + CHANNEL_CLOSES - 1;
            let lo = if span.from_break { span.start } else { full_at }.max(f);
            let hi = span.end.unwrap_or(closes.len().saturating_sub(1));
            if closes.is_empty() || lo > hi {
                continue;
            }
            let mut ch = RegressionChannel {
                start_time: closes[lo].at.to_rfc3339(),
                end_time: span.end.map(|e| closes[e].at.to_rfc3339()),
                center_line: Vec::new(),
                upper_1sd: Vec::new(),
                lower_1sd: Vec::new(),
                upper_2sd: Vec::new(),
                lower_2sd: Vec::new(),
                is_active: span.end.is_none(),
                break_point: span.end.map(|e| closes[e].at.to_rfc3339()),
                started_by: Some(if span.from_break && span.start >= f { "break" } else { "window" }.to_string()),
                tested_from: (full_at.max(lo) <= hi).then(|| closes[full_at.max(lo)].at.to_rfc3339()),
                break_side: match span.side {
                    1 => Some("above".to_string()),
                    -1 => Some("below".to_string()),
                    _ => None,
                },
            };
            for i in lo..=hi {
                let a = span.start.max((i + 1).saturating_sub(CHANNEL_CLOSES));
                let (mean, sd, _) = window_stats(&closes[a..=i]);
                let t = closes[i].at.to_rfc3339();
                let point = |v: f64| LinePoint { time: t.clone(), value: usd(v) };
                ch.center_line.push(point(mean));
                ch.upper_1sd.push(point(mean + sd));
                ch.lower_1sd.push(point(mean - sd));
                ch.upper_2sd.push(point(mean + 2.0 * sd));
                ch.lower_2sd.push(point(mean - 2.0 * sd));
            }
            channels.push(ch);
        }
    }
    let published: Vec<LinePoint> = match first {
        Some(f) => closes[f..].iter().map(|c| LinePoint { time: c.at.to_rfc3339(), value: usd(c.usd) }).collect(),
        None => Vec::new(),
    };
    let (status, reason) = if !channels.is_empty() {
        ("measured", None)
    } else if closes.len() < CHANNEL_CLOSES {
        ("insufficient", Some(format!("{} hourly closes in the {} hours loaded; {CHANNEL_CLOSES} are needed", closes.len(), windows.loaded_hours)))
    } else {
        ("insufficient", Some(format!("no hourly close in the {} hours published", windows.published_hours)))
    };
    StructuralChannels {
        channels,
        series: CHANNEL_SERIES.to_string(),
        status: Some(status.to_string()),
        reason,
        break_rule: Some(break_rule),
        window: Some(ChannelWindow {
            loaded_hours: windows.loaded_hours,
            published_hours: windows.published_hours,
            from: Some(from.to_rfc3339()),
            through: Some(through.to_rfc3339()),
            closes_loaded: closes.len(),
            closes_published: published.len(),
            settled,
        }),
        closes: published,
        computed_at: None,
        note: Some(CHANNELS_NOTE.to_string()),
        detail_note: None,
    }
}

/// This cycle's block from the hourly read shared with the below-bottom signals
/// (`below_bottom::price_history_for_cycle`): `None` is a history that could not be read
/// with nothing to carry forward, and the block says so. A carried history is measured as
/// of the hour it was read for, and says that too. Pure.
pub(crate) fn channels_for_cycle(history: Option<&PriceHistory>, profile: &OperatorProfile) -> StructuralChannels {
    let cfg = profile.structural_channels.as_ref();
    let windows = ChannelWindows::production();
    let Some(h) = history else { return channels_unavailable(cfg, windows) };
    let closes = hourly_closes(&h.rows, h.hour);
    let mut out = channels_from_closes(&closes, cfg, h.hour, windows);
    out.computed_at = Some(h.computed_at.to_rfc3339());
    if h.carried {
        out.reason = Some(match out.reason.take() {
            Some(r) => format!("{HISTORY_CARRIED}; {r}"),
            None => HISTORY_CARRIED.to_string(),
        });
    }
    out
}

/// What a stored row keeps of the block (`ingest::slim_stored_data`): the rule, the window
/// and each channel's times, without the line points and the closes. The worker's memory
/// carries them and the next cycle measures them again. Pure.
pub(crate) fn slim_stored_channels(data: &mut serde_json::Value) {
    let Some(block) = data.pointer_mut("/derived_metrics/structural_channels").and_then(|v| v.as_object_mut()) else {
        return;
    };
    // A row stored before #200's channels has no window: it is left as it was.
    if !block.get("window").is_some_and(|w| w.is_object()) {
        return;
    }
    if let Some(channels) = block.get_mut("channels").and_then(|c| c.as_array_mut()) {
        for ch in channels {
            for line in ["center_line", "upper_1sd", "lower_1sd", "upper_2sd", "lower_2sd"] {
                if let Some(o) = ch.as_object_mut() {
                    o.insert(line.to_string(), serde_json::json!([]));
                }
            }
        }
    }
    block.insert("closes".to_string(), serde_json::json!([]));
    block.insert("detail_note".to_string(), serde_json::json!(format!("the line points and the closes are {STORED_DETAIL_NOTE}")));
}
