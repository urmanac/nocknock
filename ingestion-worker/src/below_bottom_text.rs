//! Below the ladder bottom in MCP text (issue #198), shared by both transports: the
//! worker's /v1/mcp (mcp_http.rs) and the stdio binary (bin/mcp.rs, by #[path]). Pure: a
//! snapshot's `data` as JSON, nothing else.
use serde_json::Value;

fn s<'a>(v: &'a Value, ptr: &str) -> Option<&'a str> {
    v.pointer(ptr).and_then(|x| x.as_str())
}

/// get_shot_advice's text with the below-bottom section after it (both transports). Pure.
pub fn with_below_bottom(advice: &str, data: &Value) -> String {
    let lines = below_bottom_lines(data);
    if lines.is_empty() {
        advice.to_string()
    } else {
        format!("{advice}\n{}", lines.trim_end())
    }
}

/// The `• Below the ladder bottom:` section. Empty when the snapshot carries no block
/// (operator_profile.below_bottom not set, or a snapshot stored before 2.15.0). Pure.
pub fn below_bottom_lines(data: &Value) -> String {
    let Some(b) = data.pointer("/derived_metrics/below_bottom").filter(|v| v.is_object()) else {
        return String::new();
    };
    let mut out = String::new();
    let active = b.pointer("/alert/active").and_then(|v| v.as_bool()) == Some(true);
    match b.get("alert").filter(|a| a.is_object()) {
        Some(a) => out.push_str(&format!(
            "• Below the ladder bottom: {}{}\n",
            if active { "ACTIVE. " } else { "" },
            s(a, "/text").unwrap_or("")
        )),
        None => out.push_str(&format!(
            "• Below the ladder bottom: the alert is off{}.\n",
            match (s(b, "/bottom_usd"), s(b, "/spot_usd")) {
                (Some(bt), Some(sp)) => format!(" (spot ${sp}, bottom ${bt})"),
                _ => String::new(),
            }
        )),
    }
    if let Some(d) = b.get("double").filter(|d| d.is_object()) {
        let text = s(d, "/text").unwrap_or("");
        if !text.is_empty() {
            out.push_str(&format!("  LP tranches: {text}\n"));
        }
        // 2.16.0: each concentrated range's room below spot, and a re-anchored range.
        if let Some(ranges) = d.get("ranges").and_then(|r| r.as_array()) {
            for r in ranges {
                if let Some(t) = s(r, "/text").filter(|t| !t.is_empty()) {
                    out.push_str(&format!("    {t}\n"));
                }
                if let Some(url) = s(r, "/reanchor/url") {
                    out.push_str(&format!("      New position: {url}\n"));
                }
            }
        }
    }
    if let Some(buy) = b.get("buy").filter(|v| v.is_object()) {
        out.push_str(&format!("  Buy with the USDC saved: {}\n", s(buy, "/text").unwrap_or("")));
        if let Some(ranges) = buy.get("ranges").and_then(|r| r.as_array()) {
            for r in ranges {
                match (s(r, "/usdc_at_bottom"), s(r, "/usdc_at_spot"), s(r, "/saved_usdc")) {
                    (Some(at_b), Some(at_s), Some(saved)) => out.push_str(&format!(
                        "    {}: {} NOCK needs ${at_b} USDC at the bottom, ${at_s} at spot: ${saved} saved ({}).\n",
                        s(r, "/label").unwrap_or("?"),
                        s(r, "/nock").unwrap_or("?"),
                        s(r, "/method").unwrap_or("?")
                    )),
                    _ => out.push_str(&format!("    {}: not measured: {}.\n", s(r, "/label").unwrap_or("?"), s(r, "/note").unwrap_or("no reason given"))),
                }
            }
        }
        out.push_str(&format!("    Venue: {}\n", s(buy, "/venue_note").unwrap_or("")));
    }
    if let Some(sig) = b.get("signals").filter(|v| v.is_object()) {
        out.push_str(&format!("  Signals: {} {}\n", s(sig, "/line").unwrap_or(""), s(sig, "/note").unwrap_or("")));
    }
    if let Some(rules) = b.get("rules").and_then(|r| r.as_array()) {
        for r in rules.iter().filter(|r| s(r, "/status") != Some("on")) {
            out.push_str(&format!("  {}\n", s(r, "/text").unwrap_or("")));
        }
    }
    out
}
