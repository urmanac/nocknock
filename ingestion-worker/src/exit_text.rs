//! Every sentence of the exit preview, and its MCP text and tool definition.
//!
//! Compiled into both binaries, like quote_text.rs: the worker (`mod exit_text`) and the
//! stdio MCP server (`#[path = "../exit_text.rs"] mod exit_text`), which cannot import from
//! main.rs. One file, one wording, so the dashboard's source (the worker's JSON) and the
//! two MCP transports cannot drift. It depends on serde_json and chrono only: every figure
//! is handed to it as the decimal string the worker already worked out.
//!
//! Wording law (OPERATOR_GUIDANCE.md §7, amendment of 2026-12-06): the preview states
//! measurements. A place is named only by a stated fact ("returns more USDC by X% at block
//! B"). Nothing here says what to do, prints a gain or a loss, a minimum-out, a tolerance,
//! a fraction of the stack, a buy-back or a holder rank. `tests_exit.rs` reads every text
//! this file can produce and fails on the words the law rules out.
#![allow(dead_code)] // each binary uses its own part of this file

use chrono::{DateTime, Utc};
use serde_json::{json, Value};

/// The card's and its quiet event's stable id.
pub const EXIT_PREVIEW_ID: &str = "exit_preview:NOCK";

/// Said at the head of the snapshot block, on every surface.
pub const EXIT_STATEMENT: &str = "This measures where your NOCK is and what one swap could sell from the wallet now; it is a preview, not a plan, and NockNock builds, signs and sends nothing.";

/// Said under every set of exit quotes, on every surface.
pub const EXIT_CAVEAT: &str = "Quotes are contract reads at the stated block: estimates as of that time, not a promise. A pool is shallower once your own liquidity is withdrawn from it. The wallet app's own router may route differently. This compares routes; it is not advice to sell.";

/// Why no holder rank is shown. The date is when the keyless sources were tried.
pub const EXIT_HOLDER_RANK_REASON: &str =
    "no keyless source of the NOCK holder list on Base answered on 2026-12-06; rank is not shown";

/// What GET /v1/exit/quotes/latest says before any read.
pub const EXIT_NOT_READ_DETAIL: &str = "No exit quotes were read since the worker started. A signed-in viewer reads them with one tap on the dashboard; nothing reads them on a schedule.";

/// Said in the cooldown when another read holds the slot and nothing is held yet.
pub const EXIT_READ_UNDER_WAY_DETAIL: &str =
    "A read of the exit quotes was started moments ago and has not answered yet. Nothing is held to show.";

/// The third place of an exit read: the Aerodrome v2 volatile USDC/NOCK pool, asked with
/// its own `getAmountOut`. It is its own place, not "Aero": the Aero app's quoter gives no
/// figure for it and app.aero.xyz did not list it, so a figure filed under "Aero" would sit
/// beside a link that cannot trade it.
pub const EXIT_PLACE_V2_POOL: &str = "Aerodrome v2 pool";

/// Said with that place's figure on every surface, in a fresh read and in an old one: why
/// it has no swap link. The dates are when each fact was observed (ONCHAIN_INTEGRATION.md
/// §8 and §17).
pub const EXIT_NO_LINK_NOTE_V2_POOL: &str = "No swap page is linked for this pool: app.aero.xyz did not list it on 2026-11-14, the Aero app's quoter reverted for it on 2026-12-06, and which app trades it was not established. The figure is the pool's own getAmountOut answer.";

/// The pool whose mid every quote is measured against.
pub const EXIT_REFERENCE_LABEL: &str = "Uniswap v4 USDC/NOCK 3% pool (the price source)";

/// The pool whose reserves are stated as depth.
pub const EXIT_DEPTH_LABEL: &str = "Aerodrome v2 volatile USDC/NOCK pool";

/// After this long a read is old: the text says its age and the swap links are withheld.
pub const EXIT_QUOTES_STALE_SECONDS: i64 = 600;

/// Why a route is marked drained, for each of the two rules.
pub const EXIT_DRAINED_SAME_USDC: &str =
    "drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give";
pub const EXIT_DRAINED_UNDER_MID: &str = "drained: the price for this amount is more than 50% under the mid";

/// Refusals of the refresh endpoint, in words.
pub const EXIT_NO_SNAPSHOT_DETAIL: &str =
    "No snapshot yet, so it is not known how much NOCK the wallet holds. Nothing was read.";
pub const EXIT_NO_WALLET_NOCK_DETAIL: &str =
    "The latest snapshot shows no NOCK in the wallet, so there is nothing one swap could sell. Nothing was read.";
pub const EXIT_WALLET_NOCK_UNKNOWN_DETAIL: &str =
    "The latest snapshot's wallet NOCK is not a plain number, so how much NOCK the wallet holds is not known from it. Nothing was read.";

/// Said in the snapshot block when the wallet's NOCK row could not be read as a number:
/// an unknown amount is never stated as zero.
pub const EXIT_WALLET_NOCK_UNKNOWN: &str =
    "The wallet's NOCK is not a plain number in this snapshot, so what one swap could sell is not stated.";

/// Said to the viewer whose read reached no block while an earlier read is still held.
pub const EXIT_EARLIER_READ_KEPT: &str = "The earlier read is still the one held.";

// ------------------------------------------------------------------
// Figures as words (pure)
// ------------------------------------------------------------------

/// "187264.2333" -> "187,264.2333"; "-91815.2" -> "-91,815.2". Anything that is not a
/// plain decimal is returned as it came. Pure.
pub fn grouped(decimal: &str) -> String {
    let t = decimal.trim();
    let (sign, body) = match t.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", t),
    };
    let (whole, frac) = body.split_once('.').unwrap_or((body, ""));
    if whole.is_empty() || !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return decimal.to_string();
    }
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if frac.is_empty() {
        format!("{sign}{out}")
    } else {
        format!("{sign}{out}.{frac}")
    }
}

/// A decimal string cut (not rounded) to at most `places` decimals, trailing zeros
/// dropped: ("187264.23331234", 4) -> "187264.2333"; ("95449.0000", 4) -> "95449". Pure.
pub fn cut_decimals(decimal: &str, places: usize) -> String {
    let t = decimal.trim();
    match t.split_once('.') {
        Some((whole, frac)) => {
            let kept: String = frac.chars().take(places).collect();
            let kept = kept.trim_end_matches('0');
            if kept.is_empty() {
                whole.to_string()
            } else {
                format!("{whole}.{kept}")
            }
        }
        None => t.to_string(),
    }
}

/// A decimal string rounded half up (away from zero) to at most `places` decimals,
/// trailing zeros dropped, by digits and never through a float:
/// ("187264.2332922150918107", 4) -> "187264.2333"; ("95449.0000", 4) -> "95449";
/// ("999.99996", 4) -> "1000". Anything that is not a plain decimal is returned as it
/// came. Pure.
pub fn round_decimals(decimal: &str, places: usize) -> String {
    let t = decimal.trim();
    let (sign, body) = match t.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", t),
    };
    let (whole, frac) = body.split_once('.').unwrap_or((body, ""));
    if whole.is_empty() || !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return decimal.to_string();
    }
    let mut digits: Vec<u8> = whole.bytes().chain(frac.bytes().take(places)).map(|b| b - b'0').collect();
    let kept = frac.len().min(places);
    if frac.as_bytes().get(places).is_some_and(|d| *d >= b'5') {
        let mut carry = true;
        for d in digits.iter_mut().rev() {
            if *d == 9 {
                *d = 0;
            } else {
                *d += 1;
                carry = false;
                break;
            }
        }
        if carry {
            digits.insert(0, 1);
        }
    }
    let text: String = digits.iter().map(|d| char::from(b'0' + d)).collect();
    let (whole, frac) = text.split_at(text.len() - kept);
    let frac = frac.trim_end_matches('0');
    let whole = match whole.trim_start_matches('0') {
        "" => "0",
        w => w,
    };
    let nothing_left = whole == "0" && frac.is_empty();
    let sign = if nothing_left { "" } else { sign };
    if frac.is_empty() {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{frac}")
    }
}

/// NOCK for a sentence: four decimals at most, rounded half up as the snapshot rounds
/// the wallet's balance, grouped. The exact figure stays in `nock_in` and in the amount
/// to enter. Pure.
pub fn nock_words(decimal: &str) -> String {
    grouped(&round_decimals(decimal, 4))
}

/// Raw USDC (6 decimals) to dollars and cents, rounded half up, grouped: 1790534671 ->
/// "1,790.53". Pure.
pub fn usdc_cents(raw: u128) -> String {
    let cents = (raw + 5_000) / 10_000;
    grouped(&format!("{}.{:02}", cents / 100, cents % 100))
}

/// Raw USDC (6 decimals) as the exact figure the place rows show, trailing zeros dropped,
/// grouped: 1793870971 -> "1,793.870971"; 100000000 -> "100". Pure.
pub fn usdc_exact(raw: u128) -> String {
    let frac = format!("{:06}", raw % 1_000_000);
    let frac = frac.trim_end_matches('0');
    let whole = (raw / 1_000_000).to_string();
    grouped(&if frac.is_empty() { whole } else { format!("{whole}.{frac}") })
}

fn magnitude(signed: &str) -> &str {
    signed.trim().trim_start_matches('-')
}

fn is_negative(signed: &str) -> bool {
    let t = signed.trim();
    t.starts_with('-') && t.chars().any(|c| c.is_ascii_digit() && c != '0')
}

fn is_zero(signed: &str) -> bool {
    !signed.chars().any(|c| c.is_ascii_digit() && c != '0')
}

/// "95,449 above it" / "1,200 below it" / "exactly at it". Pure.
fn against(signed: &str, what: &str) -> String {
    if is_zero(signed) {
        format!("exactly at {what}")
    } else if is_negative(signed) {
        format!("{} below {what}", nock_words(magnitude(signed)))
    } else {
        format!("{} above {what}", nock_words(signed))
    }
}

/// The floor line: numbers only. `delta` is the total less the floor and `after_delta` is
/// what would remain after the wallet's NOCK less the floor, both signed decimal strings;
/// `target` None means no floor is set. Pure.
pub fn floor_text(
    target: Option<&str>,
    total: &str,
    delta: Option<&str>,
    wallet: &str,
    after_wallet_sale: &str,
    after_delta: Option<&str>,
) -> String {
    let sale = if is_zero(wallet) {
        "The wallet holds no NOCK, so one swap from it would sell none.".to_string()
    } else {
        format!(
            "With the wallet's {} NOCK sold, {} NOCK would remain",
            nock_words(wallet),
            nock_words(after_wallet_sale)
        )
    };
    match (target, delta) {
        (Some(target), Some(delta)) => {
            let sale = match after_delta {
                Some(a) if !is_zero(wallet) => format!("{sale}, {}.", against(a, "the floor")),
                _ if !is_zero(wallet) => format!("{sale}."),
                _ => sale,
            };
            format!(
                "Your floor is {} NOCK and you hold {} NOCK, {}. {sale} While the floor is set, a total below it brings the DEFENSIVE LOCK directive and a push.",
                nock_words(target),
                nock_words(total),
                against(delta, "it"),
            )
        }
        _ => {
            let sale = if is_zero(wallet) { sale } else { format!("{sale}.") };
            format!(
                "No NOCK floor is set, so nothing here is measured against one. You hold {} NOCK. {sale}",
                nock_words(total)
            )
        }
    }
}

/// The floor line when the wallet's NOCK is not known from the snapshot: the floor and the
/// total are stated, and nothing about what a swap would leave. Pure.
pub fn floor_text_wallet_unknown(target: Option<&str>, total: &str, delta: Option<&str>) -> String {
    match (target, delta) {
        (Some(target), Some(delta)) => format!(
            "Your floor is {} NOCK and you hold {} NOCK, {}. {EXIT_WALLET_NOCK_UNKNOWN} While the floor is set, a total below it brings the DEFENSIVE LOCK directive and a push.",
            nock_words(target),
            nock_words(total),
            against(delta, "it"),
        ),
        _ => format!(
            "No NOCK floor is set, so nothing here is measured against one. You hold {} NOCK. {EXIT_WALLET_NOCK_UNKNOWN}",
            nock_words(total)
        ),
    }
}

/// The cost line: what the recorded cost covers, and nothing about proceeds. `uncovered`
/// is held less covered when that is positive. Pure.
pub fn basis_text(covered: Option<&str>, held: Option<&str>, cost_usd: Option<&str>, uncovered: Option<&str>, why_none: &str) -> String {
    match (covered, held, cost_usd) {
        (Some(c), Some(h), Some(cost)) => match uncovered {
            Some(u) => format!(
                "Recorded cost covers {} of the {} NOCK held: ${}. No cost is recorded for the other {} NOCK.",
                nock_words(c),
                nock_words(h),
                grouped(cost),
                nock_words(u)
            ),
            None => format!(
                "Recorded cost covers {} NOCK and {} NOCK is held: ${}.",
                nock_words(c),
                nock_words(h),
                grouped(cost)
            ),
        },
        _ => format!("No whole-stack cost is on record ({why_none}), so no cost is stated for the NOCK held."),
    }
}

/// Which place returns more USDC for one amount, by how much, and the sentence that says
/// so: a fact about contract reads at one block. `places` are the places that were quoted,
/// in display order, each with its raw USDC out (6 decimals). With one place quoted none is
/// named; a tie at the top says so and names none. Returns (place, difference in USD,
/// difference in percent, sentence). The amounts in the sentence are the exact six-decimal
/// figures the place rows show, so the stated difference (taken from the raw amounts, then
/// rounded to cents) follows from the two amounts printed. Pure.
pub fn compare_places(places: &[(String, u128)], nock_in: &str, block: Option<i64>) -> (Option<String>, Option<String>, Option<String>, String) {
    let at_block = block.map(|b| format!(" at block {b}")).unwrap_or_default();
    let nock = nock_words(nock_in);
    // Most USDC first; the earlier place stays first among equals.
    let mut ranked: Vec<&(String, u128)> = places.iter().collect();
    ranked.sort_by_key(|p| std::cmp::Reverse(p.1));
    match ranked.as_slice() {
        [] => (None, None, None, "No place could be quoted, so there is nothing to compare.".to_string()),
        [(only, out)] => (
            None,
            None,
            None,
            format!(
                "Only {only} could be quoted for {nock} NOCK{at_block}: {} USDC. With one place quoted there is nothing to compare.",
                usdc_exact(*out)
            ),
        ),
        [(first, first_out), rest @ ..] => {
            let second_out = &rest[0].1;
            if first_out == second_out {
                let tied: Vec<&str> = ranked.iter().filter(|p| p.1 == *first_out).map(|p| p.0.as_str()).collect();
                let lower: Vec<String> =
                    ranked.iter().filter(|p| p.1 != *first_out).map(|p| format!("{} USDC on {}", usdc_exact(p.1), p.0)).collect();
                let tail = if lower.is_empty() { String::new() } else { format!(" against {}", lower.join(" and ")) };
                return (
                    None,
                    None,
                    None,
                    format!(
                        "{} return the same USDC for {nock} NOCK{at_block}: {} USDC{tail}.",
                        tied.join(" and "),
                        usdc_exact(*first_out)
                    ),
                );
            }
            let pct = (*first_out as f64 / *second_out as f64 - 1.0) * 100.0;
            let pct_text = format!("{pct:.2}");
            let by = if pct_text == "0.00" { "less than 0.01%".to_string() } else { format!("{pct_text}%") };
            let diff = first_out - second_out;
            let others: Vec<String> = rest.iter().map(|p| format!("{} on {}", usdc_exact(p.1), p.0)).collect();
            (
                Some(first.clone()),
                Some(usdc_cents_plain(diff)),
                Some(pct_text),
                format!(
                    "{first} returns more USDC by {by} (${}) for {nock} NOCK{at_block}: {} USDC against {}.",
                    usdc_cents(diff),
                    usdc_exact(*first_out),
                    others.join(" and ")
                ),
            )
        }
    }
}

/// Raw USDC as a plain two-decimal figure, rounded half up, no grouping: a JSON value.
fn usdc_cents_plain(raw: u128) -> String {
    let cents = (raw + 5_000) / 10_000;
    format!("{}.{:02}", cents / 100, cents % 100)
}

/// The age of a read in words, whole units cut down: "read 40 seconds ago", "read 5
/// minutes ago", from 120 minutes "read 2 hours ago", from 48 hours "read 3 days ago".
/// Pure.
pub fn age_words(age_seconds: i64) -> String {
    let s = age_seconds.max(0);
    let (n, unit) = if s < 60 {
        (s, "second")
    } else if s < 120 * 60 {
        (s / 60, "minute")
    } else if s < 48 * 3600 {
        (s / 3600, "hour")
    } else {
        (s / 86_400, "day")
    };
    format!("read {n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// "read 14 minutes ago" once a read is older than ten minutes; None while it is fresh.
/// Pure.
pub fn stale_note(age_seconds: i64) -> Option<String> {
    (age_seconds > EXIT_QUOTES_STALE_SECONDS).then(|| age_words(age_seconds))
}

/// The age of a read in seconds. The worker's own statement (`age_seconds`, set on its
/// clock when it served the body) is used when the body carries one; otherwise the read's
/// `quoted_at` against `now`. None when it carries neither. Never negative. Pure.
pub fn quotes_age_seconds(quotes: &Value, now: DateTime<Utc>) -> Option<i64> {
    if let Some(age) = quotes.get("age_seconds").and_then(|v| v.as_i64()) {
        return Some(age.max(0));
    }
    let at = quotes.get("quoted_at").and_then(|v| v.as_str())?;
    let at = DateTime::parse_from_rfc3339(at).ok()?.with_timezone(&Utc);
    Some((now - at).num_seconds().max(0))
}

/// "4.41% under the mid" / "1.30% above the mid" / "at the mid", from the signed figure.
/// Pure.
pub fn vs_mid_words(vs_mid_pct: Option<&str>) -> String {
    match vs_mid_pct {
        None => "the mid was not read".to_string(),
        Some(p) if is_zero(p) => "at the mid".to_string(),
        Some(p) if is_negative(p) => format!("{}% under the mid", magnitude(p)),
        Some(p) => format!("{}% above the mid", p.trim().trim_start_matches('+')),
    }
}

/// The quiet event's one line, from the snapshot block. Pure.
pub fn exit_event_line(block: &Value) -> String {
    let s = |k: &str| block.get(k).and_then(|v| v.as_str()).unwrap_or("?");
    let locked: Vec<&Value> = block.get("locked").and_then(|l| l.as_array()).map(|a| a.iter().collect()).unwrap_or_default();
    let elsewhere = match locked.len() {
        0 => "none of it in a position".to_string(),
        1 => "the rest in 1 position".to_string(),
        n => format!("the rest in {n} positions"),
    };
    let Some(wallet) = block.get("wallet_nock").and_then(|v| v.as_str()) else {
        return format!(
            "Exit preview: the wallet's NOCK is not a plain number in this snapshot; {} NOCK held in total. Quotes are read only on a signed-in viewer's tap.",
            nock_words(s("total_nock"))
        );
    };
    format!(
        "Exit preview: {} NOCK in the wallet of {} NOCK held, {elsewhere}. Quotes are read only on a signed-in viewer's tap.",
        nock_words(wallet),
        nock_words(s("total_nock"))
    )
}

// ------------------------------------------------------------------
// MCP: the tool and its text
// ------------------------------------------------------------------

/// The tools/list entry of `get_exit_preview`, one definition for both transports.
pub fn exit_preview_tool() -> Value {
    json!({
        "name": "get_exit_preview",
        "description": "Returns the exit preview, a measurement and not a plan: where the NOCK is (wallet, and each position that holds NOCK with what it sits with), what remains against your floor if the wallet's NOCK were sold, what the recorded cost covers, and the exit quotes a signed-in viewer last read on the dashboard (NOCK in, USDC out, per place at one block, with their age). This tool never reads the chain: quotes are read only on a signed-in viewer's tap. It builds no transaction and gives no advice to sell.",
        "inputSchema": {
            "type": "object",
            "properties": {},
            "required": []
        }
    })
}

fn st<'a>(v: &'a Value, ptr: &str) -> Option<&'a str> {
    v.pointer(ptr).and_then(|x| x.as_str()).filter(|x| !x.is_empty())
}

/// The lines of the snapshot block. Pure.
fn block_lines(block: &Value) -> String {
    let mut out = String::new();
    out.push_str(&format!("• {}\n", st(block, "/statement").unwrap_or(EXIT_STATEMENT)));
    let total = st(block, "/total_nock").unwrap_or("?");
    let wallet_known = st(block, "/wallet_nock");
    match wallet_known {
        Some(wallet) => out.push_str(&format!(
            "• In the wallet: {} NOCK of {} NOCK held. One swap sells only what is in the wallet.\n",
            nock_words(wallet),
            nock_words(total)
        )),
        None => out.push_str(&format!("• In the wallet: not stated. {EXIT_WALLET_NOCK_UNKNOWN} {} NOCK held in total.\n", nock_words(total))),
    }
    let locked: Vec<&Value> = block.get("locked").and_then(|l| l.as_array()).map(|a| a.iter().collect()).unwrap_or_default();
    if locked.is_empty() {
        out.push_str("• Not in the wallet: no tracked position holds NOCK.\n");
    } else {
        out.push_str(&format!(
            "• Not in the wallet ({} position{}; NOCK in a position is not swappable until it is withdrawn in its venue's app):\n",
            locked.len(),
            if locked.len() == 1 { "" } else { "s" }
        ));
        for l in locked {
            let staked = if l.get("staked_in_gauge").and_then(|v| v.as_bool()) == Some(true) { ", staked in a gauge" } else { "" };
            let page = st(l, "/page_url").map(|u| format!(" · {u}")).unwrap_or_default();
            out.push_str(&format!(
                "   – {}: {} NOCK with {}{staked}{page}\n",
                st(l, "/label").unwrap_or("a position"),
                nock_words(st(l, "/nock").unwrap_or("?")),
                st(l, "/other_token").unwrap_or("another token"),
            ));
        }
    }
    if let Some(t) = st(block, "/floor/text") {
        out.push_str(&format!("• Floor: {t}\n"));
    }
    if let Some(t) = st(block, "/basis/text") {
        out.push_str(&format!("• Cost: {t}\n"));
    }
    let sizes: Vec<String> = block
        .get("sizes")
        .and_then(|s| s.as_array())
        .into_iter()
        .flatten()
        .map(|s| format!("{} NOCK ({})", nock_words(st(s, "/nock").unwrap_or("?")), size_words(st(s, "/id").unwrap_or("?"))))
        .collect();
    if wallet_known.is_none() {
        out.push_str("• Amounts a read would quote: none (the wallet's NOCK is not known from this snapshot).\n");
    } else if sizes.is_empty() {
        out.push_str("• Amounts a read would quote: none (the wallet holds no NOCK).\n");
    } else {
        out.push_str(&format!("• Amounts a read would quote: {}.\n", sizes.join("; ")));
    }
    out
}

fn size_words(id: &str) -> &str {
    match id {
        "wallet" => "the wallet's NOCK",
        "above_floor" => "the NOCK above your floor",
        other => other,
    }
}

/// The lines of the held quotes, with their age. Swap links are withheld from an old
/// read. Pure.
fn quote_lines(q: &Value, now: DateTime<Utc>) -> String {
    let status = st(q, "/status").unwrap_or("not_read");
    if status == "not_read" {
        return format!("• Quotes: not read. {}\n", st(q, "/detail").unwrap_or(EXIT_NOT_READ_DETAIL));
    }
    let block = q.get("block_number").and_then(|b| b.as_i64());
    let age = quotes_age_seconds(q, now);
    // A read with no time cannot be shown to be recent: its links are withheld too.
    let withheld: Option<&str> = match age {
        Some(age) if age > EXIT_QUOTES_STALE_SECONDS => Some("the read is more than 10 minutes old"),
        Some(_) => None,
        None => Some("the read's time was not reported"),
    };
    let at = match (block, st(q, "/quoted_at")) {
        (Some(block), Some(time)) => format!("block {block} ({time})"),
        (Some(block), None) => format!("block {block}"),
        _ => "no block (nothing was read)".to_string(),
    };
    let age_part = match (block, age) {
        (None, _) => String::new(),
        (Some(_), Some(age)) if withheld.is_some() => format!(", {}; the swap links are withheld from a read this old", age_words(age)),
        (Some(_), Some(age)) => format!(", {}", age_words(age)),
        (Some(_), None) => ", its time was not reported; the swap links are withheld".to_string(),
    };
    let mut out = format!("• Quotes ({status}) at {at}{age_part}:\n");
    if let Some(d) = st(q, "/detail") {
        out.push_str(&format!("   Detail: {d}\n"));
    }
    if let Some(w) = st(q, "/wallet_nock_at_block") {
        out.push_str(&format!("   Wallet NOCK at that block: {}.\n", nock_words(w)));
    }
    match (st(q, "/reference/mid_usd"), st(q, "/reference/label")) {
        (Some(mid), label) => out.push_str(&format!("   Mid: ${mid} per NOCK on the {}.\n", label.unwrap_or(EXIT_REFERENCE_LABEL))),
        _ => out.push_str("   Mid: not read, so no figure is given against it.\n"),
    }
    for size in q.get("sizes").and_then(|s| s.as_array()).into_iter().flatten() {
        let nock_in = st(size, "/nock_in").unwrap_or("?");
        out.push_str(&format!("   For {} NOCK ({}):\n", nock_words(nock_in), size_words(st(size, "/id").unwrap_or("?"))));
        for v in size.get("venues").and_then(|v| v.as_array()).into_iter().flatten() {
            let venue = st(v, "/venue").unwrap_or("place n/a");
            if st(v, "/status") != Some("ok") {
                out.push_str(&format!("     {venue}: unavailable ({})\n", st(v, "/reason").unwrap_or("no reason given")));
            } else {
                let drained = if v.get("drained").and_then(|d| d.as_bool()) == Some(true) {
                    format!(" [{}]", st(v, "/reason").unwrap_or("drained"))
                } else {
                    String::new()
                };
                out.push_str(&format!(
                    "     {venue}: {} USDC at ${} per NOCK ({}) via {} [{}]{drained}\n",
                    grouped(st(v, "/usdc_out").unwrap_or("?")),
                    st(v, "/effective_price_usd").unwrap_or("?"),
                    vs_mid_words(st(v, "/vs_mid_pct")),
                    st(v, "/route/label").unwrap_or("route n/a"),
                    st(v, "/route/id").unwrap_or("?"),
                ));
                for h in v.pointer("/route/hops").and_then(|h| h.as_array()).into_iter().flatten() {
                    out.push_str(&format!(
                        "        {} {} fee {}\n",
                        st(h, "/kind").unwrap_or("pool"),
                        st(h, "/pool").unwrap_or("n/a"),
                        st(h, "/fee_pct").map(|f| format!("{f}%")).unwrap_or_else(|| "not read".to_string()),
                    ));
                }
                // A place with no link says why in every read, old ones too: the note is
                // about the place, not about the link's freshness.
                let note = st(v, "/swap_url_note");
                match (st(v, "/swap_url"), withheld) {
                    (Some(url), None) => {
                        let note = note.map(|n| format!(" {n}")).unwrap_or_default();
                        out.push_str(&format!(
                            "        swap page: {url} (enter {nock_in} NOCK → USDC yourself; nothing is prefilled).{note}\n"
                        ));
                    }
                    (Some(_), Some(why)) => {
                        let note = note.map(|n| format!(" {n}")).unwrap_or_default();
                        out.push_str(&format!("        swap page: withheld ({why}).{note}\n"));
                    }
                    (None, _) => {
                        if let Some(n) = note {
                            out.push_str(&format!("        swap page: none. {n}\n"));
                        }
                    }
                }
            }
            for r in v.get("routes_tried").and_then(|r| r.as_array()).into_iter().flatten() {
                if st(r, "/id") == st(v, "/route/id") && st(v, "/status") == Some("ok") {
                    continue;
                }
                let what = match st(r, "/usdc_out") {
                    Some(out_usdc) if r.get("drained").and_then(|d| d.as_bool()) == Some(true) => {
                        format!("{} USDC ({})", grouped(out_usdc), st(r, "/reason").unwrap_or("drained"))
                    }
                    Some(out_usdc) => format!("{} USDC", grouped(out_usdc)),
                    None => format!("unavailable ({})", st(r, "/reason").unwrap_or("no reason given")),
                };
                out.push_str(&format!(
                    "        also read: {} [{}]: {what}\n",
                    st(r, "/label").unwrap_or("route n/a"),
                    st(r, "/id").unwrap_or("?")
                ));
            }
        }
        if let Some(c) = st(size, "/comparison") {
            out.push_str(&format!("     {c}\n"));
        }
    }
    if let (Some(total), Some(share)) = (st(q, "/supply/total_nock"), st(q, "/supply/wallet_share_pct")) {
        out.push_str(&format!("   Supply: the wallet's NOCK is {share}% of {} NOCK on Base.\n", nock_words(total)));
    }
    if let Some(d) = q.get("depth").filter(|d| d.is_object()) {
        out.push_str(&format!(
            "   Depth: the {} ({}) holds {} NOCK and {} USDC; the wallet's NOCK is {}% of its NOCK reserve.\n",
            st(d, "/label").unwrap_or(EXIT_DEPTH_LABEL),
            st(d, "/pool").unwrap_or("n/a"),
            nock_words(st(d, "/nock_reserve").unwrap_or("?")),
            grouped(&cut_decimals(st(d, "/usdc_reserve").unwrap_or("?"), 2)),
            st(d, "/sale_share_of_nock_reserve_pct").unwrap_or("?"),
        ));
    }
    out.push_str(&format!(
        "   Holder rank: not read ({}).\n",
        st(q, "/holder_rank/reason").unwrap_or(EXIT_HOLDER_RANK_REASON)
    ));
    out.push_str(&format!("   {}\n", st(q, "/caveat").unwrap_or(EXIT_CAVEAT)));
    out
}

/// The whole text of `get_exit_preview`: the snapshot block, then the quotes the worker
/// holds (or that none were read). `data` is a snapshot's `data`; `quotes` is the body of
/// GET /v1/exit/quotes/latest, or None when it could not be had. Nothing here reads the
/// chain or asks for a read. Pure.
pub fn exit_preview_text(data: &Value, quotes: Option<&Value>, now: DateTime<Utc>) -> String {
    let mut out = "🚪 Exit Preview (read-only; a preview, not a plan)\n=========================================\n".to_string();
    match data.pointer("/derived_metrics/exit_preview").filter(|b| b.is_object()) {
        Some(block) => out.push_str(&block_lines(block)),
        None => out.push_str("• Where the NOCK is: not reported (the snapshot predates 2.13.0).\n"),
    }
    match quotes {
        Some(q) => out.push_str(&quote_lines(q, now)),
        None => out.push_str("• Quotes: the worker's held quotes could not be had. This tool never reads the chain.\n"),
    }
    out.push_str("• This tool never reads the chain: exit quotes are read only on a signed-in viewer's tap on the dashboard.");
    out
}
