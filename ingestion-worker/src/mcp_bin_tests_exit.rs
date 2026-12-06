//! stdio MCP binary: the exit preview tool (snapshot 2.16.0). Included from src/bin/mcp.rs.
//! Parity is checked against the text the worker's own test pinned
//! (testdata/exit/golden_exit_preview_text.json), from the same block and the same recorded
//! read, through the file both transports compile (src/exit_text.rs).

use super::*;

fn block() -> Value {
    serde_json::from_str(include_str!("../testdata/exit/exit_preview_block.json")).expect("the pinned block parses")
}

fn quotes() -> Value {
    serde_json::from_str(include_str!("../testdata/exit/exit_quotes_payload_block_66880123.json")).expect("the pinned read parses")
}

fn not_read() -> Value {
    serde_json::from_str(include_str!("../testdata/exit/exit_quotes_not_read.json")).expect("the pinned answer parses")
}

fn golden() -> Value {
    serde_json::from_str(include_str!("../testdata/exit/golden_exit_preview_text.json")).expect("the golden file parses")
}

fn at(s: &str) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&chrono::Utc)
}

#[test]
fn test_stdio_prints_the_exit_preview_the_worker_prints() {
    let g = golden();
    let data = json!({ "derived_metrics": { "exit_preview": block() } });
    for (case, held) in [("fresh", quotes()), ("stale", quotes()), ("not_read", not_read())] {
        let now = at(g[case]["now"].as_str().unwrap());
        assert_eq!(exit_text::exit_preview_text(&data, Some(&held), now), g[case]["text"].as_str().unwrap(), "{case}");
    }
    // The read is shown with its age, and an old one without its swap links.
    let stale = g["stale"]["text"].as_str().unwrap();
    assert!(stale.contains("read 14 minutes ago; the swap links are withheld from a read this old"));
    assert!(!stale.contains("https://app.aero.xyz/swap") && !stale.contains("https://app.uniswap.org/swap"));
    let fresh = g["fresh"]["text"].as_str().unwrap();
    assert!(fresh.contains(", read 5 minutes ago:\n"));
    // The place named is the pool that was asked, never the Aero app, and it has no link.
    assert!(fresh.contains("Aerodrome v2 pool returns more USDC by 6.04% ($102.19) for 187,264.2333 NOCK at block 66880123: 1,793.870971 USDC against 1,691.683056 on Uniswap and 452.036896 on Aero."));
    assert!(!fresh.contains("Aero returns more USDC") && !fresh.contains("Aero: 1,793.870971"));
    assert_eq!(fresh.matches(&format!("swap page: none. {}", exit_text::EXIT_NO_LINK_NOTE_V2_POOL)).count(), 2);
    assert!(fresh.contains("swap page: https://app.uniswap.org/swap (enter 95449 NOCK → USDC yourself; nothing is prefilled)."));
}

#[test]
fn test_stdio_takes_the_age_the_worker_states_not_its_own_clock() {
    // GET /v1/exit/quotes/latest states the read's age on the worker's clock. The binary
    // prints that age: a machine whose clock is wrong cannot make an old read look new,
    // nor a new one old.
    let data = json!({ "derived_metrics": { "exit_preview": block() } });
    let mut held = quotes();
    assert!(held["age_seconds"].is_null(), "the pinned read is as the worker holds it, before it is served");
    held["age_seconds"] = json!(840);
    // This machine's clock says the read is from the future.
    let text = exit_text::exit_preview_text(&data, Some(&held), at("2026-12-06T14:00:00Z"));
    assert!(text.contains("read 14 minutes ago; the swap links are withheld from a read this old"), "{text}");
    assert!(!text.contains("https://app."));
    held["age_seconds"] = json!(45);
    // This machine's clock says the read is three days old.
    let text = exit_text::exit_preview_text(&data, Some(&held), at("2026-12-09T14:13:20Z"));
    assert!(text.contains("(2026-12-06T14:13:20+00:00), read 45 seconds ago:\n"), "{text}");
    assert!(text.contains("https://app.uniswap.org/swap"));
    // Hours and days are said as hours and days.
    for (age, words) in [(7_200, "read 2 hours ago"), (93_600, "read 26 hours ago"), (172_800, "read 2 days ago"), (60, "read 1 minute ago")] {
        held["age_seconds"] = json!(age);
        let text = exit_text::exit_preview_text(&data, Some(&held), at("2026-12-06T14:00:00Z"));
        assert!(text.contains(words), "{age}: {text}");
    }
    // A read whose time is not stated at all: no link is shown beside it.
    let mut untimed = quotes();
    untimed["quoted_at"] = Value::Null;
    let text = exit_text::exit_preview_text(&data, Some(&untimed), at("2026-12-06T14:18:20Z"));
    assert!(text.contains("its time was not reported; the swap links are withheld"), "{text}");
    assert!(!text.contains("https://app."));
    assert_eq!(text.matches("swap page: withheld (the read's time was not reported).").count(), 4);
}

#[test]
fn test_stdio_without_the_block_or_the_held_quotes_says_so() {
    // A worker older than 2.16.0, and a worker whose memory read did not answer.
    let text = exit_text::exit_preview_text(&json!({ "derived_metrics": {} }), None, at("2026-12-06T14:18:20Z"));
    assert!(text.starts_with("🚪 Exit Preview (read-only; a preview, not a plan)\n"));
    assert!(text.contains("• Where the NOCK is: not reported (the snapshot predates 2.16.0).\n"));
    assert!(text.contains("• Quotes: the worker's held quotes could not be had. This tool never reads the chain.\n"));
    assert!(!text.contains("USDC at $"));
    // The worker unreachable: the tool's own header, and nothing that was not read.
    let down = zero_db_fallback_text("get_exit_preview", "http://127.0.0.1:8080");
    assert!(down.starts_with("🚪 Exit Preview (worker unreachable)\n"));
    assert!(down.contains("Nothing is reported that the worker has not read"));
    assert!(!down.contains("NOCK in the wallet"));
}

#[test]
fn test_stdio_lists_the_tool_and_can_only_read_the_workers_memory() {
    let tool = exit_text::exit_preview_tool();
    assert_eq!(tool["name"], "get_exit_preview");
    // No argument exists: no amount can be handed to the tool.
    assert_eq!(tool["inputSchema"], json!({ "type": "object", "properties": {}, "required": [] }));
    let description = tool["description"].as_str().unwrap();
    assert!(description.contains("This tool never reads the chain"));
    assert!(description.contains("a measurement and not a plan"));

    let src = include_str!("bin/mcp.rs");
    assert_eq!(src.matches("exit_text::exit_preview_tool()").count(), 1, "listed once, from the shared definition");
    // The one exit path this binary calls is the memory read, with a GET.
    assert_eq!(EXIT_QUOTES_LATEST_PATH, "/v1/exit/quotes/latest");
    assert!(src.contains("/v1/exit/"));
    assert_eq!(src.matches("/v1/exit/").count(), src.matches("/v1/exit/quotes/latest").count(), "the memory read is the only exit path the binary names");
    assert!(src.contains("client.get(format!(\"{}{EXIT_QUOTES_LATEST_PATH}\", api_base()))"));
    // Its only POST is the forward to the worker's own MCP endpoint.
    assert_eq!(src.matches(".post(").count(), 1);
    assert!(src.contains("client.post(format!(\"{}/v1/mcp\", api_base()))"));
    for needle in ["eth_call", "eth_getBlockByNumber", "fetch_exit_quotes"] {
        assert!(!src.contains(needle), "{needle}");
    }
}

#[test]
fn test_stdio_exit_text_states_measurements_only() {
    let g = golden();
    let mut texts: Vec<String> = ["fresh", "stale", "not_read"].iter().map(|c| g[*c]["text"].as_str().unwrap().to_string()).collect();
    texts.push(exit_text::exit_preview_tool().to_string());
    texts.push(zero_db_fallback_text("get_exit_preview", "http://127.0.0.1:8080"));
    texts.push(exit_text::exit_preview_text(&json!({ "derived_metrics": {} }), None, at("2026-12-06T14:18:20Z")));
    for text in &texts {
        let lower = text.to_lowercase();
        for word in ["recommend", "should", "best", "must", "sell now"] {
            assert!(!lower.contains(word), "{word:?} in: {text}");
        }
    }
}
