#!/usr/bin/env python3
"""
NockNock MCP Playtesting & Verification Suite
Tests both STDIO and Stateless HTTP transports according to the Model Context Protocol (2024-11-05).
"""

import sys
import json
import subprocess
import urllib.request
import urllib.error
import os

# Worker base URL. Set NOCKNOCK_API_URL to playtest a remote deployment, e.g.
#   NOCKNOCK_API_URL=http://chudmax:8081 make test-mcp
# The stdio server reads the same variable, so both transports hit the same worker.
API_BASE = os.environ.get("NOCKNOCK_API_URL", "http://127.0.0.1:8080").rstrip("/")
API_URL = f"{API_BASE}/v1/mcp"

def ladder_lines(text):
    """The tracked-ladder block of get_portfolio_state (#167), or None without one."""
    if "• Ladders (" not in text:
        return None
    block = text.split("• Ladders (", 1)[1].split("• High-Water Mark", 1)[0]
    return "• Ladders (" + block


def check_ladder_lines(text, transport):
    block = ladder_lines(text)
    if block is None:
        print(f"  ✓ {transport}: no tracked ladder (role: ladder) configured, no ladder lines")
        return None
    rungs = [l for l in block.splitlines() if l.startswith("   – ")]
    assert rungs, f"{transport}: a ladder block with no ladder"
    assert block.count("since deposit") == len(rungs), f"{transport}: every ladder states its since-deposit baseline or why there is none"
    print(f"  ✓ {transport}: {len(rungs)} tracked ladder(s) stated, each with its since-deposit line")
    return block


def exit_block_lines(text):
    """The snapshot-block part of get_exit_preview (2.13.0): from the wallet line to the
    amounts line. None when the worker's snapshot carries no exit block (a worker older
    than 2.13.0). The quotes part is left out: it states an age, which moves between calls."""
    if "• In the wallet: " not in text or "• Amounts a read would quote: " not in text:
        return None
    block = "• In the wallet: " + text.split("• In the wallet: ", 1)[1]
    head, tail = block.split("• Amounts a read would quote: ", 1)
    return head + "• Amounts a read would quote: " + tail.split("\n", 1)[0]


def check_exit_preview(text, transport):
    """get_exit_preview states measurements and reads nothing from the chain. It takes
    no argument, so there is nothing here that could ask for a read."""
    assert text.startswith("🚪 Exit Preview"), f"{transport}: get_exit_preview has its own header"
    if "worker unreachable" in text.split("\n", 1)[0]:
        print(f"  ⚠️ {transport}: get_exit_preview says the worker is unreachable")
        return None
    assert "This tool never reads the chain" in text, f"{transport}: get_exit_preview says it never reads the chain"
    lowered = text.lower()
    for word in ("recommend", "should", "best", "must", "sell now"):
        assert word not in lowered, f"{transport}: get_exit_preview says {word!r}"
    block = exit_block_lines(text)
    if block is None:
        assert "not reported (the snapshot predates 2.13.0)" in text, f"{transport}: without the block, get_exit_preview says the snapshot predates 2.13.0"
        print(f"  ✓ {transport}: get_exit_preview answered; this worker's snapshot predates 2.13.0, so no block is stated")
    else:
        print(f"  ✓ {transport}: get_exit_preview stated where the NOCK is, and read nothing")
    return block


def test_stdio_mcp():
    print("==================================================")
    print("1. Playtesting STDIO MCP Server (`nocknock-mcp`)")
    print("==================================================")

    binary_path = "./ingestion-worker/target/release/nocknock-mcp"
    try:
        proc = subprocess.Popen(
            [binary_path],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True
        )
    except FileNotFoundError:
        print(f"❌ Binary not found at {binary_path}. Run `make build-worker` first.")
        return False

    requests = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}},
        {"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "get_portfolio_state"}},
        {"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "get_shot_advice"}},
        {"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "simulate_claim_fees"}},
        # 2.13.0. A binary older than that answers this one with an error; see below.
        {"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {"name": "get_exit_preview"}},
    ]

    input_payload = "\n".join(json.dumps(r) for r in requests) + "\n"
    stdout, stderr = proc.communicate(input=input_payload, timeout=10)

    lines = [l.strip() for l in stdout.strip().split("\n") if l.strip()]
    if len(lines) < len(requests):
        print(f"❌ Expected {len(requests)} responses, got {len(lines)}")
        if stderr:
            print("STDERR:", stderr)
        return False

    responses = [json.loads(l) for l in lines]

    # Verify initialize
    init_res = responses[0].get("result", {})
    assert init_res.get("protocolVersion") == "2024-11-05", "Protocol version mismatch"
    assert init_res.get("serverInfo", {}).get("name") == "nocknock-mcp", "Server name mismatch"
    print("  ✓ STDIO initialize handshake passed")

    # Verify tools/list
    tools = responses[1].get("result", {}).get("tools", [])
    tool_names = [t["name"] for t in tools]
    assert "get_portfolio_state" in tool_names, "Missing get_portfolio_state"
    assert "get_shot_advice" in tool_names, "Missing get_shot_advice"
    assert "simulate_claim_fees" in tool_names, "Missing simulate_claim_fees"
    print(f"  ✓ STDIO tools/list returned {len(tools)} tools: {', '.join(tool_names)}")

    # Verify tool calls
    state_text = responses[2]["result"]["content"][0]["text"]
    assert "NockNock Sovereign Portfolio State" in state_text or "NockNock Sovereign State" in state_text
    print("  ✓ STDIO get_portfolio_state call passed")
    global STDIO_LADDERS
    STDIO_LADDERS = check_ladder_lines(state_text, "STDIO")

    advice_text = responses[3]["result"]["content"][0]["text"]
    assert "Tactical Shot Advice Engine" in advice_text
    print("  ✓ STDIO get_shot_advice call passed")

    fees_text = responses[4]["result"]["content"][0]["text"]
    assert "Fee Claim Simulation" in fees_text
    print("  ✓ STDIO simulate_claim_fees call passed")

    # The exit preview (2.13.0), only when this binary lists the tool.
    global STDIO_EXIT
    if "get_exit_preview" in tool_names:
        STDIO_EXIT = check_exit_preview(responses[5]["result"]["content"][0]["text"], "STDIO")
    else:
        print("  ✓ STDIO: this binary does not list get_exit_preview (older than 2.13.0); not called")

    return True

def test_http_mcp():
    print("\n==================================================")
    print("2. Playtesting Stateless HTTP MCP (`/v1/mcp`)")
    print("==================================================")

    def post_mcp(method, params=None, id_val=1):
        payload = {"jsonrpc": "2.0", "id": id_val, "method": method}
        if params:
            payload["params"] = params
        req = urllib.request.Request(
            API_URL,
            data=json.dumps(payload).encode("utf-8"),
            headers={"Content-Type": "application/json"}
        )
        try:
            with urllib.request.urlopen(req, timeout=5) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except urllib.error.URLError as e:
            print(f"  ⚠️ HTTP request failed: {e}. Is the worker reachable at {API_BASE}? (set NOCKNOCK_API_URL)")
            return None

    init_res = post_mcp("initialize")
    if not init_res:
        return False
    assert init_res.get("result", {}).get("serverInfo", {}).get("name") == "nocknock-mcp"
    print("  ✓ HTTP /v1/mcp initialize handshake passed")

    tools_res = post_mcp("tools/list")
    tools = tools_res.get("result", {}).get("tools", [])
    assert len(tools) >= 3
    print(f"  ✓ HTTP /v1/mcp tools/list returned {len(tools)} tools")

    state_res = post_mcp("tools/call", {"name": "get_portfolio_state"})
    assert "NockNock Sovereign" in state_res["result"]["content"][0]["text"]
    print("  ✓ HTTP /v1/mcp get_portfolio_state passed")
    http_ladders = check_ladder_lines(state_res["result"]["content"][0]["text"], "HTTP")
    if STDIO_LADDERS is not None or http_ladders is not None:
        # Both transports print the same ladder lines (ladder_track_text.rs).
        assert STDIO_LADDERS == http_ladders, "the two transports state the ladders differently"
        print("  ✓ STDIO and HTTP state the same ladder lines")

    advice_res = post_mcp("tools/call", {"name": "get_shot_advice"})
    assert "Tactical Shot Advice" in advice_res["result"]["content"][0]["text"]
    print("  ✓ HTTP /v1/mcp get_shot_advice passed")

    claim_res = post_mcp("tools/call", {"name": "simulate_claim_fees"})
    claim_text = claim_res["result"]["content"][0]["text"]
    assert "Fee Claim Simulation" in claim_text
    print("  ✓ HTTP /v1/mcp simulate_claim_fees passed")

    # The exit preview (2.13.0), only when this worker lists the tool: a 2.12.0 worker
    # does not, and that is not a failure. The call takes no argument and reads no chain.
    if any(t.get("name") == "get_exit_preview" for t in tools):
        exit_res = post_mcp("tools/call", {"name": "get_exit_preview"})
        http_exit = check_exit_preview(exit_res["result"]["content"][0]["text"], "HTTP")
        if STDIO_EXIT is not None and http_exit is not None:
            # Both transports print the block through the same file (exit_text.rs).
            assert STDIO_EXIT == http_exit, "the two transports state the exit preview's block differently"
            print("  ✓ STDIO and HTTP state the same exit preview block")
    else:
        print("  ✓ HTTP: this worker does not list get_exit_preview (older than 2.13.0); not called")

    return True

STDIO_LADDERS = None
STDIO_EXIT = None


def main():
    stdio_ok = test_stdio_mcp()
    http_ok = test_http_mcp()

    print("\n==================================================")
    if stdio_ok and http_ok:
        print("🎉 ALL MCP PLAYTEST CHECKS PASSED (STDIO & HTTP)")
        print("==================================================")
        sys.exit(0)
    else:
        print("⚠️ SOME MCP CHECKS FAILED OR SKIPPED")
        print("==================================================")
        sys.exit(1)

if __name__ == "__main__":
    main()
