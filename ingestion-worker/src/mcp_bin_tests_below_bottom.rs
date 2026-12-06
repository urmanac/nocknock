//! stdio MCP binary: the below-the-ladder-bottom section (issue #198) in get_shot_advice.
//! Included from src/bin/mcp.rs. Parity is checked against the text the worker's own golden
//! test wrote (testdata/below_bottom/golden_below_bottom_text.json), through the stdio's own
//! format_shot_advice path.

use super::*;

fn golden() -> Value {
    serde_json::from_str(include_str!("../testdata/below_bottom/golden_below_bottom_text.json")).expect("the golden file parses")
}

#[test]
fn test_stdio_prints_the_below_bottom_section_the_worker_prints() {
    let g = golden();
    for (case, v) in g.as_object().unwrap() {
        let data = &v["data"];
        let expected = v["text"].as_str().unwrap();
        assert_eq!(below_bottom_text::below_bottom_lines(data), expected, "{case}");
        let advice = format_shot_advice(data);
        let full = below_bottom_text::with_below_bottom(&advice, data);
        assert_eq!(full, format!("{advice}\n{}", expected.trim_end()), "{case}");
    }
    let text = g["active_2026_12_06_0550"]["text"].as_str().unwrap();
    assert!(text.contains("LP tranches: ×2 of the usual"));
    assert!(text.contains("Signals: "));
}

#[test]
fn test_stdio_without_the_block_prints_nothing_more() {
    let data = json!({ "derived_metrics": {} });
    assert_eq!(below_bottom_text::below_bottom_lines(&data), "");
    let advice = format_shot_advice(&data);
    assert_eq!(below_bottom_text::with_below_bottom(&advice, &data), advice);
}
