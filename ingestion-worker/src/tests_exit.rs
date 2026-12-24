//! The exit preview (snapshot 2.16.0): the snapshot block, the on-demand exit quotes, the
//! two routes, the quiet event, the MCP tool and the wording.
//!
//! Fixtures (testdata/exit), none of them invented:
//!   - live_snapshot_2026-12-06.json: GET /v1/snapshot/latest of the deployed worker, whole.
//!   - ladder_suggestion_3_withdrawn.json: that snapshot's `derived_metrics.ladder_suggestion`.
//!   - sell_quotes_block_<N>.json: every request one exit read made, and the node's answer
//!     to each, recorded through the worker's own read path by `test_record_exit_quotes_fixture`.
//!   - exit_preview_block.json, exit_preview_event.json, exit_quotes_payload_block_<N>.json,
//!     exit_quotes_partial_block_<N>.json (the same recorded answers with some taken away
//!     by the replay server), exit_quotes_not_read.json: what the worker emits from those,
//!     pinned byte for byte; the dashboard's exit.fixture.ts copies each of them.
//!   - golden_exit_preview_text.json: the MCP text for the block and the pinned read; the
//!     stdio binary's test prints the same from the same inputs.
//!
//! Arithmetic and wording tests use small literal inputs.

use super::*;
use crate::exit_text as xt;

/// The block the checked-in exit read was recorded at.
const EXIT_BLOCK: i64 = 66880123;

fn exit_dir() -> String {
    format!("{}/testdata/exit", env!("CARGO_MANIFEST_DIR"))
}

fn read_json(name: &str) -> serde_json::Value {
    let path = format!("{}/{name}", exit_dir());
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{path} is checked in"))).unwrap_or_else(|_| panic!("{path} parses"))
}

/// Compare with a pinned file; `NOCKNOCK_BLESS_EXIT=1` rewrites it for an intended change.
fn assert_pinned(name: &str, value: &serde_json::Value) {
    let actual = format!("{}\n", serde_json::to_string_pretty(value).unwrap());
    let path = format!("{}/{name}", exit_dir());
    if std::env::var("NOCKNOCK_BLESS_EXIT").is_ok() {
        std::fs::write(&path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{path} is checked in"));
    assert!(actual == expected, "{name} changed; compare {path} with a NOCKNOCK_BLESS_EXIT=1 run");
}

/// The deployed worker's snapshot of 2026-12-06 (2.12.0: it carries no exit preview yet).
fn live_envelope() -> SnapshotEnvelope {
    serde_json::from_value(read_json("live_snapshot_2026-12-06.json")).expect("the live snapshot is a SnapshotEnvelope")
}

fn live_wallet() -> String {
    live_envelope().data.wallet_balances[0].wallet_address.clone()
}

fn live_inputs() -> ExitReadInputs {
    exit_read_inputs(&live_envelope(), &live_wallet())
}

fn sell_fixture() -> serde_json::Value {
    read_json(&format!("sell_quotes_block_{EXIT_BLOCK}.json"))
}

/// One read with the default budgets, as the refresh makes it.
async fn fetch_exit_quotes(client: &Client, rpc_url: &str, inputs: &ExitReadInputs) -> ExitQuotes {
    fetch_exit_quotes_within(client, rpc_url, inputs, &ExitBudgets::default()).await
}

// ---------------- Recording one exit read (needs a live RPC) ----------------
// Run once per fixture, against the keyless public endpoint the repo documents (the
// recorder refuses any other host, so the file's "rpc" line is what was asked):
//   NOCKNOCK_LIVE_RPC_URL=https://base-rpc.publicnode.com SQLX_OFFLINE=true \
//     cargo test test_record_exit_quotes_fixture -- --ignored --nocapture
// A new block is a new file name: set EXIT_BLOCK to it, then write the pinned payloads
// again, one test at a time because the MCP golden is built from the payload file:
//   NOCKNOCK_BLESS_EXIT=1 SQLX_OFFLINE=true cargo test tests_exit -- --test-threads=1
// and copy the pinned files into frontend/src/exit.fixture.ts (its test compares them).
// The worker's own read path (`fetch_exit_quotes`) runs against a local proxy that hands
// every request to the node and writes down the request and the node's answer. The header
// asked for as "latest" is answered with the header of one block twenty behind the head
// (NOCKNOCK_RECORD_BLOCK pins another), so the whole read sits at one block that the node
// has settled. Every call is an eth_call or that one header read. Nothing is sent.

/// One JSON-RPC request to the node, tried a few times. A transport error's own text is
/// never printed (it can carry the endpoint's URL).
async fn ask_node(http: &Client, upstream: &str, body: &serde_json::Value) -> serde_json::Value {
    for attempt in 0..6u64 {
        if let Ok(resp) = http.post(upstream).timeout(std::time::Duration::from_secs(10)).json(body).send().await {
            if resp.status().is_success() {
                if let Ok(v) = resp.json::<serde_json::Value>().await {
                    return v;
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(400 * (attempt + 1))).await;
    }
    panic!("the node did not answer a request after six tries");
}

/// The host of the recorder's endpoint when it is the keyless public one with nothing
/// else in the URL; None for any other URL.
fn recorder_rpc_host(url: &str) -> Option<&'static str> {
    const HOST: &str = "base-rpc.publicnode.com";
    let rest = url.strip_prefix("https://")?;
    (rest == HOST || rest == format!("{HOST}/")).then_some(HOST)
}

#[test]
fn test_the_recorder_names_its_endpoint_only_when_it_is_the_keyless_public_one() {
    assert_eq!(recorder_rpc_host("https://base-rpc.publicnode.com"), Some("base-rpc.publicnode.com"));
    assert_eq!(recorder_rpc_host("https://base-rpc.publicnode.com/"), Some("base-rpc.publicnode.com"));
    // Anything that could carry a key, or is another host, is refused.
    for other in [
        "https://base-mainnet.g.alchemy.com/v2/SECRETKEY",
        "https://base-rpc.publicnode.com/SECRETKEY",
        "https://base-rpc.publicnode.com?key=SECRETKEY",
        "https://user:SECRETKEY@base-rpc.publicnode.com",
        "http://base-rpc.publicnode.com",
        "https://base-rpc.publicnode.com.example.org",
        "",
    ] {
        assert_eq!(recorder_rpc_host(other), None, "{}", other.replace("SECRETKEY", "…"));
    }
}

/// The `result` or `error` of a node's answer, and nothing else.
fn answer_of(v: &serde_json::Value) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    for k in ["result", "error"] {
        if let Some(x) = v.get(k) {
            out.insert(k.to_string(), x.clone());
        }
    }
    serde_json::Value::Object(out)
}

/// `getAmountsOut(uint256, (address from, address to, bool stable, address factory)[])` on
/// the Aerodrome Router, for one hop NOCK → USDC through the v2 factory. Used only to
/// record what the Router answers; the worker never calls it.
fn router_get_amounts_out_calldata(amount_in: u128) -> String {
    format!(
        "0x5509a1ac{}{}{}{}{}{}{}",
        abi_word(amount_in),
        abi_word(0x40),
        abi_word(1),
        abi_address(NOCK_BASE),
        abi_address(USDC_BASE),
        abi_word(0),
        abi_address(AERODROME_V2_POOL_FACTORY),
    )
}

const AERODROME_ROUTER: &str = "0xcF77a3Ba9A5CA399B7c97c74d54e5b1Beb874E43";

#[tokio::test]
#[ignore = "needs NOCKNOCK_LIVE_RPC_URL (a keyless Base mainnet JSON-RPC endpoint); writes testdata/exit/sell_quotes_block_<N>.json"]
async fn test_record_exit_quotes_fixture() {
    let upstream = std::env::var("NOCKNOCK_LIVE_RPC_URL").expect("NOCKNOCK_LIVE_RPC_URL is set");
    // The file names its endpoint, so the endpoint is checked, not assumed: the keyless
    // public host and nothing after it (a path or a query could be a key). The URL itself
    // is never printed.
    let rpc_host = recorder_rpc_host(&upstream).expect("NOCKNOCK_LIVE_RPC_URL is https://base-rpc.publicnode.com with no path, query or credentials");
    let http = Client::new();
    let block: u64 = match std::env::var("NOCKNOCK_RECORD_BLOCK").ok().and_then(|b| b.parse().ok()) {
        Some(b) => b,
        None => {
            let head = ask_node(&http, &upstream, &json!({ "jsonrpc": "2.0", "id": 1, "method": "eth_blockNumber", "params": [] })).await;
            u64::from_str_radix(head["result"].as_str().unwrap().trim_start_matches("0x"), 16).unwrap() - 20
        }
    };
    let block_hex = format!("0x{block:x}");
    let full_header = ask_node(&http, &upstream, &json!({ "jsonrpc": "2.0", "id": 1, "method": "eth_getBlockByNumber", "params": [block_hex, false] })).await;
    // The four fields that say which block this is; the rest of a header (bloom, roots,
    // the transaction hashes) is left out of the file.
    let mut header = serde_json::Map::new();
    for k in ["number", "hash", "parentHash", "timestamp"] {
        header.insert(k.to_string(), full_header["result"][k].clone());
    }
    let header = json!({ "result": header });
    assert_eq!(header["result"]["number"], json!(block_hex));

    let recorded: Arc<std::sync::Mutex<Vec<serde_json::Value>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let proxy_url = format!("http://{}", listener.local_addr().unwrap());
    let handler = {
        let (recorded, http, upstream, block_hex, header) = (recorded.clone(), http.clone(), upstream.clone(), block_hex.clone(), header.clone());
        move |Json(req): Json<serde_json::Value>| {
            let (recorded, http, upstream, block_hex, header) = (recorded.clone(), http.clone(), upstream.clone(), block_hex.clone(), header.clone());
            async move {
                let method = req["method"].as_str().unwrap_or_default().to_string();
                let (entry, answer) = match method.as_str() {
                    "eth_getBlockByNumber" => {
                        assert_eq!(req["params"], json!(["latest", false]), "the read asks for the latest header only");
                        (json!({ "method": method, "params": req["params"], "answered_with_block": block_hex }), header.clone())
                    }
                    "eth_call" => {
                        // The read names the block it was just given; nothing reads "latest".
                        assert_eq!(req["params"][1], json!(block_hex), "every eth_call of the read names its one block");
                        let call = req["params"][0].as_object().expect("an eth_call has a call object");
                        assert!(call.keys().all(|k| k == "to" || k == "data"), "a read sends to and data only: no from, no value, no gas");
                        let answer = answer_of(&ask_node(&http, &upstream, &req).await);
                        (json!({ "method": method, "to": req["params"][0]["to"], "data": req["params"][0]["data"], "block": block_hex }), answer)
                    }
                    other => panic!("the exit read made an unexpected call: {other}"),
                };
                let mut entry = entry;
                entry["response"] = answer.clone();
                recorded.lock().unwrap().push(entry);
                let mut body = json!({ "jsonrpc": "2.0", "id": req["id"] });
                for (k, v) in answer.as_object().unwrap() {
                    body[k] = v.clone();
                }
                Json(body)
            }
        }
    };
    let app = axum::Router::new().route("/", axum::routing::post(handler));
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let inputs = live_inputs();
    let quotes = fetch_exit_quotes(&Client::new(), &proxy_url, &inputs).await;
    println!("{}", serde_json::to_string_pretty(&quotes).unwrap());
    assert_eq!(quotes.block_number, Some(block as i64), "{:?}", quotes.detail);
    let wallet_raw = units_to_raw(quotes.wallet_nock_at_block.as_deref().unwrap(), 16).unwrap();

    let requests = recorded.lock().unwrap().clone();
    // An error the node gives must be a revert (the contract's answer). Anything else is
    // the node's own trouble (a rate limit) and would be a poor recording: run it again.
    for r in &requests {
        if let Some(msg) = r["response"]["error"]["message"].as_str() {
            assert!(msg.contains("revert"), "the node answered a request with an error that is not a revert; record again");
        }
    }

    // What the fixture also states about the Aerodrome v2 pool, asked at the same block.
    // The worker's read path makes none of these calls.
    let mut verification = Vec::new();
    for (what, to, data) in [
        ("the Aero Metaquoter asked for the v2 pool: quoteExactInput([pool], NOCK, wallet NOCK)", AERO_METAQUOTER, metaquoter_exact_input_calldata(&[AERODROME_V2_USDC_NOCK], NOCK_BASE, wallet_raw)),
        ("pool.factory()", AERODROME_V2_USDC_NOCK, "0xc45a0155".to_string()),
        ("pool.stable()", AERODROME_V2_USDC_NOCK, "0x22be3de1".to_string()),
        ("pool.token0()", AERODROME_V2_USDC_NOCK, "0x0dfe1681".to_string()),
        ("pool.token1()", AERODROME_V2_USDC_NOCK, "0xd21220a7".to_string()),
        ("factory.isPool(pool)", AERODROME_V2_POOL_FACTORY, format!("0x5b16ebb7{}", abi_address(AERODROME_V2_USDC_NOCK))),
        ("Aerodrome Router getAmountsOut(wallet NOCK, [NOCK → USDC, volatile, the v2 factory])", AERODROME_ROUTER, router_get_amounts_out_calldata(wallet_raw)),
    ] {
        let req = json!({ "jsonrpc": "2.0", "id": 1, "method": "eth_call", "params": [{ "to": to, "data": data }, block_hex] });
        let answer = answer_of(&ask_node(&http, &upstream, &req).await);
        verification.push(json!({ "what": what, "to": to, "data": data, "block": block_hex, "response": answer }));
    }

    let out = json!({
        "note": "One whole exit read (NOCK in, USDC out) on Base mainnet, recorded through the worker's own fetch_exit_quotes by test_record_exit_quotes_fixture: every request it made, in the order the node was asked, and the node's answer to each. The read asked for the latest header and was given this block's; every eth_call names this block. 'verification' holds further read-only calls at the same block that the worker's read path does not make.",
        "chain": "Base mainnet (8453)",
        "rpc": format!("the keyless public endpoint {rpc_host}"),
        "block": block,
        "block_hex": block_hex,
        "wallet": inputs.wallet,
        "inputs": {
            "from": "testdata/exit/live_snapshot_2026-12-06.json",
            "snapshot_generated_at": inputs.snapshot_generated_at,
            "snapshot_wallet_nock_raw": inputs.snapshot_wallet_raw.map(|w| w.to_string()),
            "snapshot_positions_nock_raw": inputs.positions_nock_raw.map(|p| p.to_string()),
            "floor_nock_raw": inputs.floor_raw.map(|f| f.to_string()),
        },
        "request_count": requests.len(),
        "requests": requests,
        "verification": verification,
    });
    let path = format!("{}/sell_quotes_block_{block}.json", exit_dir());
    std::fs::write(&path, format!("{}\n", serde_json::to_string_pretty(&out).unwrap())).unwrap();
    println!("recorded {} requests at block {block} into {path}", out["request_count"]);
}

// ---------------- The recorded read, as data ----------------

fn recorded_requests() -> Vec<serde_json::Value> {
    sell_fixture()["requests"].as_array().expect("the fixture lists its requests").clone()
}

/// The node's recorded answer to one call, as the read path's classifier takes it.
fn recorded_answer(to: &str, data: &str) -> Option<serde_json::Value> {
    recorded_requests()
        .into_iter()
        .find(|r| {
            r["to"].as_str().is_some_and(|t| t.eq_ignore_ascii_case(to)) && r["data"].as_str().is_some_and(|d| d.eq_ignore_ascii_case(data))
        })
        .map(|r| r["response"].clone())
}

/// The wallet's NOCK at the fixture's block, from the recorded balanceOf answer.
fn wallet_raw() -> u128 {
    let answer = recorded_answer(NOCK_BASE, &balance_of_calldata(&live_wallet())).expect("the read asked for the wallet's NOCK");
    decode_small_word(answer["result"].as_str().unwrap()).unwrap()
}

/// 95,449 NOCK: the NOCK above the 100,000 floor in the live snapshot.
const ABOVE_FLOOR_RAW: u128 = 95_449 * 10_000_000_000_000_000;

fn route(id: &str) -> ExitRoute {
    exit_route_table().into_iter().find(|r| r.id == id).unwrap_or_else(|| panic!("{id} is in the exit table"))
}

/// What the recorded answer to one route at one amount comes to.
fn recorded_outcome(id: &str, nock_in_raw: u128) -> ExitOutcome {
    let r = route(id);
    let (to, data) = exit_quote_request(&r, nock_in_raw);
    let answer = recorded_answer(to, &data).unwrap_or_else(|| panic!("the fixture holds the call of {id}"));
    exit_outcome(&r, classify_quote_call(&answer))
}

fn verification(what_starts_with: &str) -> serde_json::Value {
    sell_fixture()["verification"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["what"].as_str().unwrap().starts_with(what_starts_with))
        .unwrap_or_else(|| panic!("the fixture verifies {what_starts_with}"))
        .clone()
}

// ---------------- The routes ----------------

#[test]
fn test_the_exit_table_is_the_buy_table_reversed_plus_two_pools() {
    let buy = route_table();
    let exit = exit_route_table();
    assert_eq!(exit.len(), buy.len() + 2);
    for (b, e) in buy.iter().zip(&exit) {
        // Same route, same place, same pools; the other way round.
        assert_eq!((e.id, e.venue), (b.id, b.venue));
        let pools_back: Vec<&str> = b.hops.iter().rev().map(|h| h.pool).collect();
        assert_eq!(e.hops.iter().map(|h| h.pool).collect::<Vec<_>>(), pools_back, "{}", e.id);
        for (eh, bh) in e.hops.iter().zip(b.hops.iter().rev()) {
            assert_eq!((eh.token_in, eh.token_out, eh.kind), (bh.token_out, bh.token_in, bh.kind), "{}", e.id);
            assert_eq!(eh.fee, ExitFee::Table(bh.fee), "{}", e.id);
        }
        // It is a reversal, not a second table: turning it round again gives the buy route.
        assert_eq!(&reversed(&reversed(b)), b, "{}", b.id);
        assert_eq!(e.call, ExitCall::Quoter(reversed(b).call), "{}", e.id);
    }
    // Every route sells NOCK for USDC and nothing else.
    for e in &exit {
        assert_eq!(e.hops.first().unwrap().token_in, "NOCK", "{}", e.id);
        assert_eq!(e.hops.last().unwrap().token_out, "USDC", "{}", e.id);
        assert!(EXIT_PLACES.contains(&e.venue), "{}", e.id);
    }
    let ids: Vec<&str> = exit.iter().map(|e| e.id).collect();
    assert_eq!(
        ids,
        ["aero-basic-direct", "aero-cl50-weth", "aero-cl100-weth", "aero-usdt-weth", "uniswap-v4-direct", "uniswap-v3-weth", "uniswap-v4-eth", "aerodrome-v2-direct", "uniswap-v4-direct-150"]
    );
    // Aero is the four routes its own quoter answers; the v2 pool is a place by itself.
    assert_eq!(EXIT_PLACES, ["Aero", "Uniswap", "Aerodrome v2 pool"]);
    assert_eq!(QUOTE_VENUES, ["Aero", "Uniswap"], "the buy quotes still compare the two apps only");
    assert_eq!(exit.iter().filter(|e| e.venue == VENUE_AERO).count(), 4);
    assert!(exit.iter().filter(|e| e.venue == VENUE_AERO).all(|e| e.call == ExitCall::Quoter(QuoteCall::AeroMetaquoter)), "every Aero route is asked through the Aero app's quoter");
    assert_eq!(exit.iter().filter(|e| e.venue == VENUE_UNISWAP).count(), 4);
    assert_eq!(exit.iter().filter(|e| e.venue == VENUE_AERODROME_V2).map(|e| e.id).collect::<Vec<_>>(), ["aerodrome-v2-direct"]);
    assert_eq!(route("aero-cl50-weth").label(), "NOCK → WETH → USDC");
    assert_eq!(route("aero-usdt-weth").label(), "NOCK → WETH → USDT → USDC");
    assert_eq!(route("uniswap-v4-eth").label(), "NOCK → ETH → USDC");

    // The two pools the buy table does not hold.
    let v2 = route("aerodrome-v2-direct");
    assert_eq!(v2.venue, VENUE_AERODROME_V2);
    assert_eq!(v2.call, ExitCall::PoolGetAmountOut);
    assert_eq!(v2.hops.len(), 1);
    assert_eq!(v2.hops[0].pool, AERODROME_V2_USDC_NOCK);
    assert_eq!(v2.hops[0].fee, ExitFee::AerodromeV2Factory);
    let second = route("uniswap-v4-direct-150");
    assert_eq!(second.venue, VENUE_UNISWAP);
    assert_eq!(
        second.call,
        ExitCall::Quoter(QuoteCall::UniswapV4Single { currency0: USDC_BASE, currency1: NOCK_BASE, fee: 15_000, tick_spacing: 150, zero_for_one: false })
    );
    // The 3% pool is asked the same way, the other direction from the buy.
    assert!(matches!(route("uniswap-v4-direct").call, ExitCall::Quoter(QuoteCall::UniswapV4Single { zero_for_one: false, fee: 30_000, .. })));
    // The multi-pool v4 path starts from NOCK and ends in USDC.
    match route("uniswap-v4-eth").call {
        ExitCall::Quoter(QuoteCall::UniswapV4Path { currency_in, hops }) => {
            assert_eq!(currency_in, NOCK_BASE);
            assert_eq!(hops.last().unwrap().0, USDC_BASE);
        }
        other => panic!("{other:?}"),
    }
    // The buy table itself is untouched: seven routes, USDC in.
    assert_eq!(buy.len(), 7);
    assert!(buy.iter().all(|b| b.hops[0].token_in == "USDC"));
}

/// keccak256 of a Uniswap v4 pool key with no hooks.
fn v4_pool_id(currency0: &str, currency1: &str, fee: u32, tick_spacing: u32) -> String {
    use sha3::Keccak256;
    let key = format!("{}{}{}{}{}", abi_address(currency0), abi_address(currency1), abi_word(fee as u128), abi_word(tick_spacing as u128), abi_word(0));
    format!("0x{}", hex::encode(Keccak256::digest(hex::decode(key).unwrap())))
}

#[test]
fn test_the_second_uniswap_v4_pool_id_is_the_hash_of_its_key() {
    assert_eq!(v4_pool_id(USDC_BASE, NOCK_BASE, 15_000, 150), UNISWAP_V4_USDC_NOCK_15PCT_ID);
    // The same arithmetic gives the price-source pool's known id from the buy table's key.
    let Some(QuoteCall::UniswapV4Single { currency0, currency1, fee, tick_spacing, .. }) =
        route_table().into_iter().find(|r| r.id == "uniswap-v4-direct").map(|r| r.call)
    else {
        panic!("the buy table holds the 3% pool")
    };
    assert_eq!(v4_pool_id(currency0, currency1, fee, tick_spacing), UNISWAP_V4_USDC_NOCK_3PCT_ID);
    assert_eq!(route("uniswap-v4-direct-150").hops[0].pool, UNISWAP_V4_USDC_NOCK_15PCT_ID);
}

#[test]
fn test_every_sell_route_sends_exactly_the_call_recorded_on_chain() {
    let fx = sell_fixture();
    assert_eq!(fx["block"].as_i64(), Some(EXIT_BLOCK));
    let block_hex = format!("0x{EXIT_BLOCK:x}");
    let requests = recorded_requests();
    // One read: the header, four side reads, nine routes at two amounts, and three fee
    // reads (the v2 pool's, and the two that give the Aero basic pool's).
    assert_eq!(fx["rpc"], "the keyless public endpoint base-rpc.publicnode.com");
    assert_eq!(fx["request_count"].as_u64(), Some(26));
    assert_eq!(requests.len(), 26);
    assert_eq!(requests.iter().filter(|r| r["method"] == "eth_getBlockByNumber").count(), 1);
    assert_eq!(requests[0]["params"], json!(["latest", false]));
    let calls: Vec<&serde_json::Value> = requests.iter().filter(|r| r["method"] == "eth_call").collect();
    assert_eq!(calls.len(), 25);
    assert!(calls.iter().all(|c| c["block"] == json!(block_hex)), "every call names the one block");
    assert!(requests.iter().all(|r| r["method"] == "eth_call" || r["method"] == "eth_getBlockByNumber"));

    // Each route's calldata, built now, is byte for byte a call the node answered.
    let mut expected: Vec<(String, String)> = Vec::new();
    for nock_in in [wallet_raw(), ABOVE_FLOOR_RAW] {
        for r in exit_route_table() {
            let (to, data) = exit_quote_request(&r, nock_in);
            assert!(recorded_answer(to, &data).is_some(), "{} at {nock_in}", r.id);
            expected.push((to.to_lowercase(), data.to_lowercase()));
        }
    }
    expected.push((NOCK_BASE.to_lowercase(), balance_of_calldata(&live_wallet())));
    expected.push((UNISWAP_V4_STATE_VIEW_BASE.to_lowercase(), state_view_slot0_calldata(UNISWAP_V4_USDC_NOCK_3PCT_ID)));
    expected.push((NOCK_BASE.to_lowercase(), ERC20_TOTAL_SUPPLY.to_string()));
    expected.push((AERODROME_V2_USDC_NOCK.to_lowercase(), POOL_GET_RESERVES.to_string()));
    expected.push((AERODROME_V2_POOL_FACTORY.to_lowercase(), factory_get_fee_calldata(AERODROME_V2_USDC_NOCK)));
    // Aero's reported route at both amounts is its basic pool: its fee is read as the
    // buy quotes read it (the fee module's customFee, then the factory's defaultFee).
    expected.push((AERO_VOLATILE_FEE_MODULE.to_lowercase(), format!("{AERO_CUSTOM_FEE}{}", abi_address(AERO_BASIC_USDC_NOCK))));
    expected.push((AERO_VOLATILE_POOL_FACTORY.to_lowercase(), AERO_DEFAULT_FEE.to_string()));
    let mut made: Vec<(String, String)> =
        calls.iter().map(|c| (c["to"].as_str().unwrap().to_lowercase(), c["data"].as_str().unwrap().to_lowercase())).collect();
    expected.sort();
    made.sort();
    // And the read made no call besides these: nothing with a value, a sender or a swap.
    assert_eq!(made, expected);

    // The pool's own getAmountOut(uint256,address): selector, amount, NOCK as the input.
    assert_eq!(
        pool_get_amount_out_calldata(NOCK_BASE, ABOVE_FLOOR_RAW),
        "0xf140a35a000000000000000000000000000000000000000000000033be35ade52e9900000000000000000000000000009b5e262cf9bb04869ab40b19af91d2dc85761722"
    );
    assert_eq!(exit_quote_request(&route("aerodrome-v2-direct"), ABOVE_FLOOR_RAW).0, AERODROME_V2_USDC_NOCK);
    // The Metaquoter is handed NOCK as the input token and the pools from the NOCK end.
    let (to, data) = exit_quote_request(&route("aero-cl50-weth"), ABOVE_FLOOR_RAW);
    assert_eq!(to, AERO_METAQUOTER);
    assert!(data.starts_with("0x76278b93"));
    assert_eq!(&data[10 + 64..10 + 128], abi_address(NOCK_BASE));
    assert!(exit_quote_request(&route("uniswap-v3-weth"), 1).1.starts_with("0xcdca1753"));
    assert!(exit_quote_request(&route("uniswap-v4-direct"), 1).1.starts_with("0xaa9d21cb"));
    assert!(exit_quote_request(&route("uniswap-v4-eth"), 1).1.starts_with("0xca253dc9"));
    // The amount is the only thing that changes between the two sizes.
    let a = exit_quote_request(&route("uniswap-v4-direct-150"), wallet_raw()).1;
    let b = exit_quote_request(&route("uniswap-v4-direct-150"), ABOVE_FLOOR_RAW).1;
    assert_eq!(a.len(), b.len());
    assert_eq!(a.replace(&abi_word(wallet_raw()), "X"), b.replace(&abi_word(ABOVE_FLOOR_RAW), "X"));
}

#[test]
fn test_recorded_answers_decode_to_the_amounts_read_on_chain() {
    let w = wallet_raw();
    assert_eq!(format_units(w, 16), "187264.2332922150918107");
    // The v2 pool's getAmountOut: one word, the USDC out.
    assert_eq!(recorded_outcome("aerodrome-v2-direct", w), ExitOutcome::Quoted(1_793_870_971));
    assert_eq!(recorded_outcome("aerodrome-v2-direct", ABOVE_FLOOR_RAW), ExitOutcome::Quoted(916_846_548));
    assert_eq!(recorded_outcome("uniswap-v4-direct", w), ExitOutcome::Quoted(1_691_683_056));
    assert_eq!(recorded_outcome("uniswap-v4-direct", ABOVE_FLOOR_RAW), ExitOutcome::Quoted(868_041_289));
    assert_eq!(recorded_outcome("uniswap-v4-direct-150", w), ExitOutcome::Quoted(1_687_028_455));
    assert_eq!(recorded_outcome("uniswap-v4-direct-150", ABOVE_FLOOR_RAW), ExitOutcome::Quoted(879_723_192));
    assert_eq!(recorded_outcome("aero-cl50-weth", w), ExitOutcome::Quoted(295_447_292));
    assert_eq!(recorded_outcome("aero-cl50-weth", ABOVE_FLOOR_RAW), ExitOutcome::Quoted(295_438_223));
    assert_eq!(recorded_outcome("uniswap-v4-eth", w), ExitOutcome::Quoted(211_404_980));
    // The side reads.
    let slot0 = recorded_answer(UNISWAP_V4_STATE_VIEW_BASE, &state_view_slot0_calldata(UNISWAP_V4_USDC_NOCK_3PCT_ID)).unwrap();
    let mid = mid_from_slot0(slot0["result"].as_str().unwrap()).unwrap();
    assert_eq!(format!("{mid:.8}"), "0.00945088");
    let supply = recorded_answer(NOCK_BASE, ERC20_TOTAL_SUPPLY).unwrap();
    assert_eq!(format_units(decode_small_word(supply["result"].as_str().unwrap()).unwrap(), 16), "1597440086.02886962890625");
    let fee = recorded_answer(AERODROME_V2_POOL_FACTORY, &factory_get_fee_calldata(AERODROME_V2_USDC_NOCK)).unwrap();
    assert_eq!(decode_small_word(fee["result"].as_str().unwrap()).map(fee_pct_from_bps).as_deref(), Some("0.3"));
}

#[test]
fn test_a_quoterv2_partial_fill_is_unavailable_not_a_quote() {
    // At the wallet's amount the Uniswap v3 route's pool runs out: QuoterV2 answers with
    // an amount and no error. Read as a quote it would be 0x…-many USDC for NOCK that was
    // not all swapped. It is unavailable, with the reason.
    let w = wallet_raw();
    let r = route("uniswap-v3-weth");
    let (to, data) = exit_quote_request(&r, w);
    let answer = recorded_answer(to, &data).unwrap();
    let hex = answer["result"].as_str().expect("the quoter answered without an error");
    assert!(decode_amount_out(hex).is_ok(), "the answer does carry an amount");
    assert_eq!(pool_exhausted(hex.trim_start_matches("0x")), Some(true));
    assert_eq!(
        recorded_outcome("uniswap-v3-weth", w),
        ExitOutcome::Unavailable("a pool on this route ran out of liquidity before the whole amount was swapped".to_string())
    );
    // The same route fills the smaller amount.
    assert_eq!(recorded_outcome("uniswap-v3-weth", ABOVE_FLOOR_RAW), ExitOutcome::Quoted(830_422_761));
    // The V4Quoter's answers carry no price words and are never read for them.
    assert!(matches!(recorded_outcome("uniswap-v4-eth", w), ExitOutcome::Quoted(_)));
}

#[test]
fn test_the_metaquoter_reverts_for_the_v2_pool_so_the_pool_is_asked_itself() {
    // Recorded at the fixture's block: the Aero Metaquoter, asked for the Aerodrome v2
    // pool, reverts "IP". That is why this one route asks the pool.
    let v = verification("the Aero Metaquoter asked for the v2 pool");
    assert_eq!(v["to"].as_str(), Some(AERO_METAQUOTER));
    assert_eq!(v["data"].as_str().unwrap(), metaquoter_exact_input_calldata(&[AERODROME_V2_USDC_NOCK], NOCK_BASE, wallet_raw()));
    let failure = classify_quote_call(&v["response"]);
    assert_eq!(failure, Err(QuoteCallFailure::Reverted(Some("IP".to_string()))));
    // A route asked through the Metaquoter would say so, in words, and quote nothing.
    assert_eq!(
        exit_outcome(&route("aero-basic-direct"), failure),
        ExitOutcome::Unavailable("the quoter reverted (IP): this route cannot fill the amount at this block".to_string())
    );
    assert_eq!(
        exit_outcome(&route("aerodrome-v2-direct"), Err(QuoteCallFailure::Reverted(None))),
        ExitOutcome::Unavailable("the pool reverted: this route cannot fill the amount at this block".to_string())
    );

    // What the pool is, read at the same block.
    let word = |what: &str| verification(what)["response"]["result"].as_str().unwrap().trim_start_matches("0x").to_string();
    assert_eq!(word("pool.factory()"), abi_address(AERODROME_V2_POOL_FACTORY));
    assert_eq!(word("pool.stable()"), abi_word(0));
    assert_eq!(word("pool.token0()"), abi_address(USDC_BASE));
    assert_eq!(word("pool.token1()"), abi_address(NOCK_BASE));
    assert_eq!(word("factory.isPool(pool)"), abi_word(1));
    // The Aerodrome Router's getAmountsOut for the same hop is the pool's own answer.
    let router = word("Aerodrome Router getAmountsOut");
    assert_eq!(&router[64 * 2..64 * 3], abi_word(wallet_raw()));
    assert_eq!(decode_small_word(&router[64 * 3..64 * 4]), Some(1_793_870_971));
    assert_eq!(recorded_outcome("aerodrome-v2-direct", wallet_raw()), ExitOutcome::Quoted(1_793_870_971));
    // So the pool is a place of its own, not "Aero": the Aero app's quoter gives no figure
    // for it. It carries no link, and its note states what was and was not observed.
    assert_eq!(route("aerodrome-v2-direct").venue, VENUE_AERODROME_V2);
    assert_eq!(VENUE_AERODROME_V2, "Aerodrome v2 pool");
    assert_eq!(exit_swap_url(VENUE_AERODROME_V2), None);
    assert_eq!(exit_swap_url(VENUE_AERO), Some("https://app.aero.xyz/swap"));
    assert_eq!(exit_swap_url(VENUE_UNISWAP), Some("https://app.uniswap.org/swap"));
    assert_eq!(exit_swap_url("a place nobody listed"), None, "an unknown place gets no link, never the default one");
    assert_eq!(
        xt::EXIT_NO_LINK_NOTE_V2_POOL,
        "No swap page is linked for this pool: app.aero.xyz did not list it on 2026-11-14, the Aero app's quoter reverted for it on 2026-12-06, and which app trades it was not established. The figure is the pool's own getAmountOut answer."
    );
}

#[test]
fn test_answers_that_are_not_an_amount_are_unavailable_in_the_sell_words() {
    let zero = Ok(abi_word(0));
    assert_eq!(exit_outcome(&route("aerodrome-v2-direct"), zero.clone()), ExitOutcome::Unavailable("the pool returned zero USDC".to_string()));
    assert_eq!(exit_outcome(&route("uniswap-v4-direct"), zero), ExitOutcome::Unavailable("the quoter returned zero USDC".to_string()));
    assert!(matches!(exit_outcome(&route("uniswap-v4-direct"), Ok(String::new())), ExitOutcome::Unavailable(_)));
    assert_eq!(
        exit_outcome(&route("uniswap-v4-direct"), Err(QuoteCallFailure::NoAnswer("the quote request timed out".to_string()))),
        ExitOutcome::Unavailable("the quote request timed out".to_string())
    );
    // A Metaquoter answer too short to carry its price words is not understood, not a quote.
    assert_eq!(
        exit_outcome(&route("aero-cl50-weth"), Ok(abi_word(5))),
        ExitOutcome::Unavailable("the quoter's answer was not understood".to_string())
    );
}

// ---------------- Prices, the mid and the drained rule (pure) ----------------

#[test]
fn test_vs_mid_is_signed_and_negative_means_under_the_mid() {
    // 1,000 NOCK for 0.09 USDC.
    assert_eq!(exit_effective_price(10_000_000_000_000_000_000, 90_000).map(|p| format!("{p:.8}")).as_deref(), Some("0.00009000"));
    assert_eq!(exit_effective_price(0, 5), None);
    assert_eq!(exit_effective_price(5, 0), None);
    assert_eq!(vs_mid_pct(0.009, Some(0.01)).map(signed_pct).as_deref(), Some("-10.00"));
    assert_eq!(vs_mid_pct(0.0102, Some(0.01)).map(signed_pct).as_deref(), Some("2.00"));
    assert_eq!(vs_mid_pct(0.01, Some(0.01)).map(signed_pct).as_deref(), Some("0.00"));
    assert_eq!(vs_mid_pct(0.009, None), None);
    assert_eq!(vs_mid_pct(0.009, Some(0.0)), None);
    assert_eq!(signed_pct(-0.001), "0.00");
    assert_eq!(signed_pct(-4.414), "-4.41");
    assert_eq!(xt::vs_mid_words(Some("-4.41")), "4.41% under the mid");
    assert_eq!(xt::vs_mid_words(Some("1.36")), "1.36% above the mid");
    assert_eq!(xt::vs_mid_words(Some("0.00")), "at the mid");
    assert_eq!(xt::vs_mid_words(None), "the mid was not read");
    assert_eq!(mid_from_slot0("0x"), None);
    assert_eq!(mid_from_slot0(&abi_word(0)), None);
}

#[test]
fn test_the_drained_rule_at_two_sizes_and_at_one() {
    // Two amounts: at least 1.9 times the NOCK in, less than 1.05 times the USDC out.
    assert!(drained_by_pair(100, 1_000, 190, 1_049));
    assert!(!drained_by_pair(100, 1_000, 190, 1_050), "1.05 times the USDC is not drained");
    assert!(!drained_by_pair(100, 1_000, 189, 1_000), "under 1.9 times the NOCK the pair says nothing");
    assert!(!drained_by_pair(100, 0, 190, 0));
    // One amount: more than 50% under the mid.
    assert!(drained_by_mid(Some(-50.01)));
    assert!(!drained_by_mid(Some(-50.0)));
    assert!(!drained_by_mid(Some(3.0)));
    assert!(!drained_by_mid(None));

    let nock = |n: u128| n * 10_000_000_000_000_000;
    // One size, mid $0.01: 1,000 NOCK is $10 at the mid.
    let one = |out: u128| mark_drained(&[(nock(1_000), vec![ExitOutcome::Quoted(out)])], Some(0.01));
    assert_eq!(one(4_000_000), vec![vec![Some(xt::EXIT_DRAINED_UNDER_MID)]]);
    assert_eq!(one(6_000_000), vec![vec![None]]);
    // One size and no mid: nothing can be said, so nothing is marked.
    assert_eq!(mark_drained(&[(nock(1_000), vec![ExitOutcome::Quoted(1)])], None), vec![vec![None]]);
    // Two sizes, no mid: the larger is marked by the pair; the smaller is not.
    let two = mark_drained(
        &[
            (nock(2_000), vec![ExitOutcome::Quoted(10_100_000), ExitOutcome::Quoted(19_000_000), ExitOutcome::Unavailable("x".to_string())]),
            (nock(1_000), vec![ExitOutcome::Quoted(10_000_000), ExitOutcome::Quoted(9_800_000), ExitOutcome::Quoted(9_000_000)]),
        ],
        None,
    );
    assert_eq!(two, vec![vec![Some(xt::EXIT_DRAINED_SAME_USDC), None, None], vec![None, None, None]]);
    // Two sizes less than 1.9 times apart: the pair says nothing.
    let near = mark_drained(
        &[(nock(1_800), vec![ExitOutcome::Quoted(10_100_000)]), (nock(1_000), vec![ExitOutcome::Quoted(10_000_000)])],
        None,
    );
    assert_eq!(near, vec![vec![None], vec![None]]);
}

#[test]
fn test_drained_recorded_routes_stay_listed_and_say_why_at_both_sizes() {
    let q = pinned_quotes();
    let tried = |size: usize, venue: usize, id: &str| {
        q["sizes"][size]["venues"][venue]["routes_tried"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap().clone()
    };
    // The Aero concentrated pools return the same ~295 USDC for 187,264 NOCK as for 95,449.
    for id in ["aero-cl50-weth", "aero-cl100-weth", "aero-usdt-weth"] {
        let (large, small) = (tried(0, 0, id), tried(1, 0, id));
        assert_eq!(large["status"], "ok", "{id}");
        assert_eq!(large["drained"], true, "{id}");
        assert_eq!(large["reason"].as_str(), Some(xt::EXIT_DRAINED_SAME_USDC), "{id}");
        assert!(large["usdc_out"].as_str().unwrap().starts_with("295."), "{id}");
        // At the smaller amount there is no smaller one to compare with; the mid says it.
        assert_eq!(small["drained"], true, "{id}");
        assert_eq!(small["reason"].as_str(), Some(xt::EXIT_DRAINED_UNDER_MID), "{id}");
    }
    assert_eq!(tried(0, 1, "uniswap-v4-eth")["reason"].as_str(), Some(xt::EXIT_DRAINED_SAME_USDC));
    assert_eq!(tried(1, 1, "uniswap-v4-eth")["usdc_out"], "211.404971");
    // A route that was not quoted is not "drained": it is unavailable, with its reason.
    let v3 = tried(0, 1, "uniswap-v3-weth");
    assert_eq!((v3["status"].as_str(), v3["drained"].as_bool(), v3["usdc_out"].is_null()), (Some("unavailable"), Some(false), true));
    // Uniswap's and the v2 pool's reported routes here are not drained, and say so.
    for (s, v) in [(0, 1), (0, 2), (1, 1), (1, 2)] {
        let venue = &q["sizes"][s]["venues"][v];
        assert_eq!(venue["drained"], false);
        assert!(venue["reason"].is_null());
        let id = venue["route"]["id"].as_str().unwrap();
        assert_eq!(tried(s, v, id)["drained"], false);
        // Every route asked is listed, drained or not.
        assert_eq!(venue["routes_tried"].as_array().unwrap().len(), if v == 1 { 4 } else { 1 });
    }
    // Aero's most-USDC route is its basic pool, and that one is drained at both amounts:
    // the place says so itself, with the figure the contract gave.
    for (s, out, vs_mid) in [(0, "452.036896", "-74.46"), (1, "364.249885", "-59.62")] {
        let aero = &q["sizes"][s]["venues"][0];
        assert_eq!((aero["venue"].as_str(), aero["status"].as_str()), (Some("Aero"), Some("ok")));
        assert_eq!(aero["route"]["id"], "aero-basic-direct");
        assert_eq!(aero["usdc_out"], out);
        assert_eq!(aero["vs_mid_pct"], vs_mid);
        assert_eq!(aero["drained"], true);
        assert_eq!(aero["reason"].as_str(), Some(xt::EXIT_DRAINED_UNDER_MID));
        assert_eq!(tried(s, 0, "aero-basic-direct")["drained"], true);
        assert_eq!(aero["routes_tried"].as_array().unwrap().len(), 4);
        // 452.04 USDC for 187,264 NOCK against 364.25 for 95,449: more than 1.05 times,
        // so the pair rule does not fire; the price against the mid does.
        assert!(aero["routes_tried"].as_array().unwrap().iter().all(|r| r["drained"] == true));
    }
}

#[test]
fn test_a_place_whose_only_quoted_route_is_drained_says_so() {
    let table = exit_route_table();
    let nock_in = 1_000 * 10_000_000_000_000_000u128;
    let mut outcomes = vec![ExitOutcome::Unavailable("the quote request timed out".to_string()); table.len()];
    let cl = table.iter().position(|r| r.id == "aero-cl50-weth").unwrap();
    outcomes[cl] = ExitOutcome::Quoted(3_000_000);
    let marks = mark_drained(&[(nock_in, outcomes.clone())], Some(0.01)).remove(0);
    let aero = build_exit_venue(VENUE_AERO, &table, &outcomes, &marks, &HashMap::new(), nock_in, Some(0.01));
    // Still quoted, still its most-USDC route, and labelled.
    assert_eq!(aero.status, "ok");
    assert!(aero.drained);
    assert_eq!(aero.reason.as_deref(), Some(xt::EXIT_DRAINED_UNDER_MID));
    assert_eq!(aero.usdc_out.as_deref(), Some("3"));
    assert_eq!(aero.vs_mid_pct.as_deref(), Some("-70.00"));
    assert_eq!(aero.route.as_ref().unwrap().id, "aero-cl50-weth");
    // The fees of this route were not read here: null, never a default.
    assert!(aero.route.as_ref().unwrap().hops.iter().all(|h| h.fee_pct.is_none()));
    assert_eq!(aero.swap_url.as_deref(), Some("https://app.aero.xyz/swap"));
    assert_eq!(aero.swap_url_note, None, "the note belongs to the v2 pool only");
    assert_eq!(aero.routes_tried.len(), 4);

    // A place with nothing quoted: unavailable, no figure, no link.
    let uni = build_exit_venue(VENUE_UNISWAP, &table, &outcomes, &marks, &HashMap::new(), nock_in, Some(0.01));
    assert_eq!(uni.status, "unavailable");
    assert_eq!(uni.reason.as_deref(), Some("none of its 4 routes could be quoted: the quote request timed out"));
    assert!(uni.usdc_out.is_none() && uni.effective_price_usd.is_none() && uni.vs_mid_pct.is_none() && uni.route.is_none());
    assert!(uni.swap_url.is_none() && uni.swap_url_note.is_none());
    assert!(!uni.drained);
    assert_eq!(uni.routes_tried.len(), 4);

    // The most USDC wins; the earlier route wins a tie.
    let basic = table.iter().position(|r| r.id == "aero-basic-direct").unwrap();
    let usdt = table.iter().position(|r| r.id == "aero-usdt-weth").unwrap();
    let v2 = table.iter().position(|r| r.id == "aerodrome-v2-direct").unwrap();
    outcomes[basic] = ExitOutcome::Quoted(3_000_000);
    assert_eq!(most_usdc_route(&table, &outcomes, VENUE_AERO), Some(basic));
    outcomes[usdt] = ExitOutcome::Quoted(3_000_001);
    assert_eq!(most_usdc_route(&table, &outcomes, VENUE_AERO), Some(usdt));
    assert_eq!(most_usdc_route(&table, &outcomes, VENUE_UNISWAP), None);
    // The v2 pool's figure never counts for Aero, however large: it is another place.
    outcomes[v2] = ExitOutcome::Quoted(9_000_000);
    assert_eq!(most_usdc_route(&table, &outcomes, VENUE_AERO), Some(usdt));
    assert_eq!(most_usdc_route(&table, &outcomes, VENUE_AERODROME_V2), Some(v2));
    let aero = build_exit_venue(VENUE_AERO, &table, &outcomes, &marks, &HashMap::new(), nock_in, None);
    assert_eq!((aero.usdc_out.as_deref(), aero.swap_url_note.as_deref()), (Some("3.000001"), None));
    assert_eq!(aero.vs_mid_pct, None, "without a mid no figure is given against it");
    // The v2 pool: its figure, no link, and the note that says why, drained or not.
    let pool = build_exit_venue(VENUE_AERODROME_V2, &table, &outcomes, &marks, &HashMap::new(), nock_in, Some(0.01));
    assert_eq!((pool.status.as_str(), pool.usdc_out.as_deref()), ("ok", Some("9")));
    assert_eq!(pool.swap_url, None);
    assert_eq!(pool.swap_url_note.as_deref(), Some(xt::EXIT_NO_LINK_NOTE_V2_POOL));
    assert_eq!(pool.routes_tried.len(), 1);
    // Unavailable, it has no figure and nothing to explain.
    outcomes[v2] = ExitOutcome::Unavailable("the pool reverted: this route cannot fill the amount at this block".to_string());
    let pool = build_exit_venue(VENUE_AERODROME_V2, &table, &outcomes, &marks, &HashMap::new(), nock_in, Some(0.01));
    assert_eq!((pool.status.as_str(), pool.swap_url.as_deref(), pool.swap_url_note.as_deref()), ("unavailable", None, None));
    assert_eq!(pool.reason.as_deref(), Some("its one route could not be quoted: the pool reverted: this route cannot fill the amount at this block"));
}

// ---------------- Sizes, floor, cost, comparison, age (pure) ----------------

#[test]
fn test_the_amounts_quoted_are_the_wallet_and_the_nock_above_a_floor() {
    let n = |x: u128| x * 10_000_000_000_000_000;
    // No floor: the wallet's NOCK only.
    assert_eq!(exit_sizes(n(100), None), vec![(SIZE_WALLET, n(100))]);
    // A floor, and less NOCK above it than the wallet holds: both.
    assert_eq!(exit_sizes(n(100), Some(n(40) as i128)), vec![(SIZE_WALLET, n(100)), (SIZE_ABOVE_FLOOR, n(40))]);
    // At or under the floor: the wallet only.
    assert_eq!(exit_sizes(n(100), Some(0)), vec![(SIZE_WALLET, n(100))]);
    assert_eq!(exit_sizes(n(100), Some(-(n(5) as i128))), vec![(SIZE_WALLET, n(100))]);
    // As much above the floor as the wallet holds, or more: the wallet only.
    assert_eq!(exit_sizes(n(100), Some(n(100) as i128)), vec![(SIZE_WALLET, n(100))]);
    assert_eq!(exit_sizes(n(100), Some(n(900) as i128)), vec![(SIZE_WALLET, n(100))]);
    // No NOCK in the wallet: nothing to quote.
    assert!(exit_sizes(0, Some(n(40) as i128)).is_empty());

    // At the quote's block the above-floor amount follows the wallet, in whole NOCK.
    let inputs = |floor: Option<u128>, positions: Option<u128>| ExitReadInputs {
        wallet: "0x0".to_string(),
        snapshot_generated_at: None,
        snapshot_wallet_raw: Some(n(100)),
        floor_raw: floor,
        positions_nock_raw: positions,
    };
    // No floor: no such amount. A floor of 70 with 10 NOCK in positions: 100 + 10 - 70.
    assert_eq!(floor_delta_at_block(&inputs(None, Some(n(10))), n(100)), None);
    assert_eq!(floor_delta_at_block(&inputs(Some(n(70)), Some(n(10))), n(100)), Some(n(40) as i128));
    assert_eq!(floor_delta_at_block(&inputs(Some(n(70)), Some(n(10))), n(90)), Some(n(30) as i128));
    assert_eq!(floor_delta_at_block(&inputs(Some(n(70)), Some(n(10))), n(20)), Some(-(n(40) as i128)));
    // Rounded DOWN to a whole NOCK, never to the nearest: a sliver under 40 is 39, and
    // 40.9 is 40. Selling the amount quoted cannot leave the total under the floor.
    assert_eq!(floor_delta_at_block(&inputs(Some(n(70)), Some(n(10))), n(100) - 7), Some(n(39) as i128));
    assert_eq!(floor_delta_at_block(&inputs(Some(n(70)), Some(n(10))), n(100) + n(9) / 10), Some(n(40) as i128));
    assert_eq!(floor_delta_at_block(&inputs(Some(n(70)), Some(n(10))), n(20) + 1), Some(-(n(40) as i128)), "below the floor it rounds down too");
    // The positions' NOCK not known: no above-floor amount is quoted (never a guess).
    assert_eq!(floor_delta_at_block(&inputs(Some(n(70)), None), n(100)), None);
    // Figures too large to add give no amount, in debug and release builds alike.
    assert_eq!(floor_delta_at_block(&inputs(Some(n(70)), Some(u128::MAX)), n(100)), None);
    assert_eq!(floor_delta_at_block(&inputs(Some(n(70)), Some(1 << 126)), 1 << 126), None);
    assert_eq!(floor_delta_at_block(&inputs(Some(u128::MAX), Some(0)), n(100)), None);
    assert_eq!(above_floor_raw(n(100), Some(n(10)), Some(n(70))), Some(n(40) as i128));

    // The reviewer's case: a true total of 196,182.6 NOCK prints as 196,183 in the
    // snapshot. From that rounded total the amount would be 96,183, and selling it would
    // leave 99,999.6, under the 100,000 floor. From the parts, rounded down, it is 96,182.
    let tenth = n(1) / 10;
    let (wallet, positions, floor) = (n(187_264) + 6 * tenth, n(8_918), n(100_000));
    let quoted = above_floor_raw(wallet, Some(positions), Some(floor)).unwrap() as u128;
    assert_eq!(quoted, n(96_182));
    assert!(wallet + positions - quoted >= floor, "what remains is at or above the floor");
    assert!(wallet + positions - n(96_183) < floor, "the rounded total's figure would cross it");

    // The live snapshot: 95,449 above the floor, and the recorded read quoted exactly that.
    let live = live_inputs();
    assert_eq!(live.floor_raw, Some(n(100_000)));
    assert_eq!(live.positions_nock_raw.map(|p| format_units(p, 16)).as_deref(), Some("8185.180034"));
    assert_eq!(live.snapshot_wallet_raw.map(|w| format_units(w, 16)).as_deref(), Some("187264.2333"));
    assert_eq!(floor_delta_at_block(&live_inputs(), wallet_raw()), Some(ABOVE_FLOOR_RAW as i128));
    assert_eq!(exit_sizes(wallet_raw(), floor_delta_at_block(&live_inputs(), wallet_raw())), vec![(SIZE_WALLET, wallet_raw()), (SIZE_ABOVE_FLOOR, ABOVE_FLOOR_RAW)]);
}

#[test]
fn test_the_floor_line_states_numbers_and_what_follows_a_set_floor() {
    assert_eq!(
        xt::floor_text(Some("100000"), "195449", Some("95449"), "187264.2333", "8185", Some("-91815")),
        "Your floor is 100,000 NOCK and you hold 195,449 NOCK, 95,449 above it. With the wallet's 187,264.2333 NOCK sold, 8,185 NOCK would remain, 91,815 below the floor. While the floor is set, a total below it brings the DEFENSIVE LOCK directive and a push."
    );
    assert_eq!(
        xt::floor_text(Some("5000"), "195449", Some("190449"), "187264.2333", "8185", Some("3185")),
        "Your floor is 5,000 NOCK and you hold 195,449 NOCK, 190,449 above it. With the wallet's 187,264.2333 NOCK sold, 8,185 NOCK would remain, 3,185 above the floor. While the floor is set, a total below it brings the DEFENSIVE LOCK directive and a push."
    );
    assert_eq!(
        xt::floor_text(Some("8185"), "8185", Some("0"), "0", "8185", Some("0")),
        "Your floor is 8,185 NOCK and you hold 8,185 NOCK, exactly at it. The wallet holds no NOCK, so one swap from it would sell none. While the floor is set, a total below it brings the DEFENSIVE LOCK directive and a push."
    );
    // No floor: nothing is measured against one, and the directive is not mentioned.
    let unset = xt::floor_text(None, "195449", None, "187264.2333", "8185", None);
    assert_eq!(unset, "No NOCK floor is set, so nothing here is measured against one. You hold 195,449 NOCK. With the wallet's 187,264.2333 NOCK sold, 8,185 NOCK would remain.");
    assert!(!unset.contains("DEFENSIVE LOCK"));
}

#[test]
fn test_the_cost_line_states_coverage_and_never_a_result() {
    let part = xt::basis_text(Some("90086.7900"), Some("195449.4133"), Some("1525.05"), Some("105362.6233"), "unused");
    assert_eq!(part, "Recorded cost covers 90,086.79 of the 195,449.4133 NOCK held: $1,525.05. No cost is recorded for the other 105,362.6233 NOCK.");
    let whole = xt::basis_text(Some("100"), Some("100"), Some("2.00"), None, "unused");
    assert_eq!(whole, "Recorded cost covers 100 NOCK and 100 NOCK is held: $2.00.");
    let none = xt::basis_text(None, None, None, None, "cost_basis.opening is not set");
    assert_eq!(none, "No whole-stack cost is on record (cost_basis.opening is not set), so no cost is stated for the NOCK held.");
    for text in [part, whole, none] {
        let lower = text.to_lowercase();
        for word in ["gain", "loss", "profit", "proceeds", "net"] {
            assert!(!lower.split(|c: char| !c.is_ascii_alphabetic()).any(|w| w == word), "{word}: {text}");
        }
    }
}

#[test]
fn test_the_comparison_sentence_for_three_two_one_and_no_place_and_ties() {
    let p = |name: &str, out: u128| (name.to_string(), out);
    // Three places: the one that returns more, by how much, against each other. The
    // amounts are the exact figures of the rows; the difference is taken from them.
    let (venue, usd, pct, text) = xt::compare_places(&[p("Aero", 452_036_896), p("Uniswap", 1_691_683_056), p("Aerodrome v2 pool", 1_793_870_971)], "187264.2332922150918107", Some(66880123));
    assert_eq!((venue.as_deref(), usd.as_deref(), pct.as_deref()), (Some("Aerodrome v2 pool"), Some("102.19"), Some("6.04")));
    assert_eq!(text, "Aerodrome v2 pool returns more USDC by 6.04% ($102.19) for 187,264.2333 NOCK at block 66880123: 1,793.870971 USDC against 1,691.683056 on Uniswap and 452.036896 on Aero.");
    // The printed amounts subtract to the printed difference. In cents they did not:
    // 916.85 - 879.72 is 37.13 while the difference of the amounts read is 37.123356.
    let (_, usd, _, text) = xt::compare_places(&[p("Aero", 364_249_885), p("Uniswap", 879_723_192), p("Aerodrome v2 pool", 916_846_548)], "95449", Some(66880123));
    assert_eq!(usd.as_deref(), Some("37.12"));
    assert_eq!(text, "Aerodrome v2 pool returns more USDC by 4.22% ($37.12) for 95,449 NOCK at block 66880123: 916.846548 USDC against 879.723192 on Uniswap and 364.249885 on Aero.");
    assert_eq!(916_846_548u128 - 879_723_192, 37_123_356);
    assert_eq!(xt::usdc_cents(37_123_356), "37.12");
    assert_ne!(xt::usdc_cents(916_850_000 - 879_720_000), "37.12", "the two amounts rounded to cents first give 37.13");
    // Two places, the second listed returning more.
    let (venue, usd, pct, text) = xt::compare_places(&[p("Aero", 100_000_000), p("Uniswap", 101_000_000)], "5000", Some(7));
    assert_eq!((venue.as_deref(), usd.as_deref(), pct.as_deref()), (Some("Uniswap"), Some("1.00"), Some("1.00")));
    assert_eq!(text, "Uniswap returns more USDC by 1.00% ($1.00) for 5,000 NOCK at block 7: 101 USDC against 100 on Aero.");
    // One place: none is named.
    let (venue, usd, pct, text) = xt::compare_places(&[p("Aero", 100_500_000)], "5000", Some(7));
    assert_eq!((venue, usd, pct), (None, None, None));
    assert_eq!(text, "Only Aero could be quoted for 5,000 NOCK at block 7: 100.5 USDC. With one place quoted there is nothing to compare.");
    // No place.
    let (venue, _, _, text) = xt::compare_places(&[], "5000", Some(7));
    assert_eq!(venue, None);
    assert_eq!(text, "No place could be quoted, so there is nothing to compare.");
    // A tie names no place.
    let (venue, usd, pct, text) = xt::compare_places(&[p("Aero", 100_000_000), p("Uniswap", 100_000_000)], "5000", Some(7));
    assert_eq!((venue, usd, pct), (None, None, None));
    assert_eq!(text, "Aero and Uniswap return the same USDC for 5,000 NOCK at block 7: 100 USDC.");
    let (venue, _, _, text) = xt::compare_places(&[p("Aero", 100_000_000), p("Uniswap", 100_000_000), p("Third", 90_000_000)], "5000", Some(7));
    assert_eq!(venue, None);
    assert_eq!(text, "Aero and Uniswap return the same USDC for 5,000 NOCK at block 7: 100 USDC against 90 USDC on Third.");
    // A difference too small for two decimals is said as such, not as 0.00%, and the two
    // amounts show it.
    let (venue, usd, pct, text) = xt::compare_places(&[p("Aero", 100_000_001), p("Uniswap", 100_000_000)], "5000", None);
    assert_eq!((venue.as_deref(), usd.as_deref(), pct.as_deref()), (Some("Aero"), Some("0.00"), Some("0.00")));
    assert_eq!(text, "Aero returns more USDC by less than 0.01% ($0.00) for 5,000 NOCK: 100.000001 USDC against 100 on Uniswap.");
    assert_eq!(xt::usdc_exact(1_793_870_971), "1,793.870971");
    assert_eq!(xt::usdc_exact(295_365_770), "295.36577");
    assert_eq!(xt::usdc_exact(3_000_000), "3");
    assert_eq!(xt::usdc_exact(1), "0.000001");
    assert_eq!(xt::usdc_exact(0), "0");
}

#[test]
fn test_a_read_says_its_age_and_an_old_one_loses_its_links() {
    assert_eq!(xt::EXIT_QUOTES_STALE_SECONDS, 600);
    assert_eq!(xt::stale_note(0), None);
    assert_eq!(xt::stale_note(600), None);
    assert_eq!(xt::stale_note(601).as_deref(), Some("read 10 minutes ago"));
    assert_eq!(xt::stale_note(14 * 60 + 59).as_deref(), Some("read 14 minutes ago"));
    // The age is always said, in the unit that fits: an MCP client has no clock to work
    // it out from a timestamp.
    assert_eq!(xt::age_words(0), "read 0 seconds ago");
    assert_eq!(xt::age_words(1), "read 1 second ago");
    assert_eq!(xt::age_words(40), "read 40 seconds ago");
    assert_eq!(xt::age_words(60), "read 1 minute ago");
    assert_eq!(xt::age_words(300), "read 5 minutes ago");
    assert_eq!(xt::age_words(119 * 60 + 59), "read 119 minutes ago");
    assert_eq!(xt::age_words(120 * 60), "read 2 hours ago");
    assert_eq!(xt::age_words(47 * 3600 + 3599), "read 47 hours ago");
    assert_eq!(xt::age_words(48 * 3600), "read 2 days ago");
    assert_eq!(xt::age_words(4320 * 60), "read 3 days ago", "not 'read 4320 minutes ago'");
    assert_eq!(xt::age_words(-5), "read 0 seconds ago");
    assert_eq!(xt::stale_note(4320 * 60).as_deref(), Some("read 3 days ago"));

    let q = json!({ "quoted_at": "2026-12-06T14:13:20+00:00" });
    let at = |s: &str| DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc);
    assert_eq!(xt::quotes_age_seconds(&q, at("2026-12-06T14:18:20Z")), Some(300));
    assert_eq!(xt::quotes_age_seconds(&q, at("2026-12-06T14:00:00Z")), Some(0), "a clock behind the block is age 0, not negative");
    assert_eq!(xt::quotes_age_seconds(&json!({ "quoted_at": null }), at("2026-12-06T14:18:20Z")), None);
    // The worker's own statement of the age wins over the reader's clock: the stdio
    // binary runs on another machine, whose clock is not the worker's.
    let stated = json!({ "quoted_at": "2026-12-06T14:13:20+00:00", "age_seconds": 900 });
    assert_eq!(xt::quotes_age_seconds(&stated, at("2026-12-06T14:13:25Z")), Some(900));
    assert_eq!(xt::quotes_age_seconds(&json!({ "quoted_at": "2026-12-06T14:13:20+00:00", "age_seconds": null }), at("2026-12-06T14:18:20Z")), Some(300));

    assert_eq!(xt::grouped("187264.2333"), "187,264.2333");
    assert_eq!(xt::grouped("-91815"), "-91,815");
    assert_eq!(xt::grouped("n/a"), "n/a");
    assert_eq!(xt::usdc_cents(1_790_534_671), "1,790.53");
    assert_eq!(xt::usdc_cents(995_000), "1.00");
}

#[test]
fn test_nock_is_worded_rounded_half_up_as_the_snapshot_rounds_it() {
    // The wallet's exact balance at the block and the snapshot's four-decimal figure are
    // the same balance. Cut, the first read 187,264.2332 beside the snapshot's
    // 187,264.2333, as if 0.0001 NOCK had moved. Rounded half up, both read the same.
    assert_eq!(xt::nock_words("187264.2332922150918107"), "187,264.2333");
    assert_eq!(xt::nock_words(live_block()["wallet_nock"].as_str().unwrap()), "187,264.2333");
    assert_eq!(format!("{:.4}", "187264.2332922150918107".parse::<f64>().unwrap()), "187264.2333", "the snapshot's own rounding of this balance");
    assert_eq!(xt::nock_words("95449.0000"), "95,449");
    assert_eq!(xt::nock_words("3660.201785"), "3,660.2018");
    assert_eq!(xt::nock_words("631.623137"), "631.6231");
    assert_eq!(xt::nock_words("1597440086.02886962890625"), "1,597,440,086.0289");
    // By digits, never through a float: carries, exact halves, and long figures.
    assert_eq!(xt::round_decimals("0.00005", 4), "0.0001");
    assert_eq!(xt::round_decimals("0.00004999", 4), "0");
    assert_eq!(xt::round_decimals("999.99995", 4), "1000");
    assert_eq!(xt::round_decimals("9.9999", 4), "9.9999");
    assert_eq!(xt::round_decimals("1.23455", 4), "1.2346");
    assert_eq!(xt::round_decimals("1.2", 4), "1.2");
    assert_eq!(xt::round_decimals("17", 4), "17");
    assert_eq!(xt::round_decimals("-91815.00006", 4), "-91815.0001");
    assert_eq!(xt::round_decimals("-0.00001", 4), "0", "no minus sign is left on a zero");
    assert_eq!(xt::round_decimals("123456789012345678901234567890.99995", 4), "123456789012345678901234567891");
    assert_eq!(xt::round_decimals("n/a", 4), "n/a");
    assert_eq!(xt::round_decimals("1e5", 4), "1e5");
    // Cutting is kept for the one place that asks for it (a reserve to the cent).
    assert_eq!(xt::cut_decimals("321722.947058", 2), "321722.94");
    // The amount to enter is never rounded: it is the exact amount quoted.
    assert_eq!(pinned_quotes()["sizes"][0]["nock_in"], "187264.2332922150918107");
}

// ---------------- The snapshot block ----------------

fn live_block() -> serde_json::Value {
    exit_preview_block(&live_envelope().data)
}

/// The live snapshot as the worker serves it from 2.16.0: with the block attached.
fn live_envelope_with_block() -> SnapshotEnvelope {
    let mut env = live_envelope();
    attach_exit_preview(&mut env.data);
    env
}

#[test]
fn test_the_exit_preview_block_of_the_live_snapshot_is_pinned() {
    let block = live_block();
    // What the worker emits for the deployed wallet's snapshot of 2026-12-06, byte for
    // byte. The dashboard's tests build on this file.
    assert_pinned("exit_preview_block.json", &block);
    assert_eq!(block["status"], "ok");
    assert_eq!(block["statement"].as_str(), Some(xt::EXIT_STATEMENT));
    assert_eq!(block["wallet_nock"], "187264.2333");
    assert_eq!(block["total_nock"], "195449");
    // The three bets hold the rest, each with WETH, each staked in its gauge.
    let locked = block["locked"].as_array().unwrap();
    assert_eq!(locked.len(), 3);
    assert_eq!(locked[0]["position_id"], "aerodrome-cl:base:6543553");
    assert_eq!(locked[0]["label"], "WETH/NOCK bet #6543553 (Aero CL)");
    assert_eq!(locked[0]["nock"], "631.623137");
    assert_eq!(locked[1]["nock"], "3893.355112");
    assert_eq!(locked[2]["nock"], "3660.201785");
    for l in locked {
        assert_eq!(l["other_token"], "WETH");
        assert_eq!(l["staked_in_gauge"], true);
        // No page is linked for an Aero position: the snapshot's own link for it is the
        // deposit page, which starts a new position and does not open this one.
        assert!(l["page_url"].is_null(), "{l}");
    }
    assert!(!block.to_string().contains("https://"), "the live block links nothing");
    // Positions that hold no NOCK now (the withdrawn ladder rungs) are not listed.
    assert!(locked.iter().all(|l| !l["position_id"].as_str().unwrap().starts_with("uniswap-v4")));
    // The floor: numbers only.
    assert_eq!(block["floor"]["configured"], true);
    assert_eq!(block["floor"]["target_nock"], "100000");
    assert_eq!(block["floor"]["delta_nock"], "95449");
    assert_eq!(block["floor"]["nock_after_wallet_sale"], "8185");
    assert_eq!(
        block["floor"]["text"],
        "Your floor is 100,000 NOCK and you hold 195,449 NOCK, 95,449 above it. With the wallet's 187,264.2333 NOCK sold, 8,185 NOCK would remain, 91,815 below the floor. While the floor is set, a total below it brings the DEFENSIVE LOCK directive and a push."
    );
    // The cost: what is covered, from the snapshot's own whole-stack basis.
    let whole = live_envelope().data.derived_metrics.cost_basis.unwrap().whole_stack;
    assert_eq!(block["basis"]["covered_nock"].as_str(), whole.basis_nock.as_deref());
    assert_eq!(block["basis"]["held_nock"].as_str(), whole.held_nock.as_deref());
    assert_eq!(block["basis"]["cost_usd"].as_str(), whole.basis_cost_usd.as_deref());
    assert!(block["basis"]["text"].as_str().unwrap().starts_with("Recorded cost covers 90,086.79 of the "));
    // Two amounts: the wallet's NOCK, and the NOCK above the floor (it is the smaller).
    assert_eq!(block["sizes"], json!([{ "id": "wallet", "nock": "187264.2333" }, { "id": "above_floor", "nock": "95449" }]));

    // The block's keys are the contract's, and it holds no proceeds, quote or price.
    let keys = |v: &serde_json::Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&block), ["basis", "floor", "locked", "sizes", "statement", "status", "total_nock", "wallet_nock"]);
    assert_eq!(keys(&block["floor"]), ["configured", "delta_nock", "nock_after_wallet_sale", "target_nock", "text"]);
    assert_eq!(keys(&block["basis"]), ["cost_usd", "covered_nock", "held_nock", "text"]);
    assert_eq!(keys(&locked[0]), ["label", "nock", "other_token", "page_url", "position_id", "staked_in_gauge"]);
    let whole_text = block.to_string().to_lowercase();
    for word in ["usdc_out", "proceeds", "price", "quote", "slippage", "minimum"] {
        assert!(!whole_text.contains(word), "{word}");
    }
}

#[test]
fn test_the_block_without_wallet_nock_without_a_floor_and_without_a_cost() {
    // No NOCK in the wallet: nothing one swap could sell, and no amount to quote.
    let mut data = live_envelope().data;
    data.wallet_balances.retain(|b| b.token_symbol != "NOCK");
    let block = exit_preview_block(&data);
    assert_eq!(block["status"], "no_wallet_nock");
    assert_eq!(block["wallet_nock"], "0");
    assert_eq!(block["sizes"], json!([]));
    assert!(block["floor"]["text"].as_str().unwrap().contains("The wallet holds no NOCK, so one swap from it would sell none."));
    assert_eq!(block["locked"].as_array().unwrap().len(), 3, "what the positions hold is still stated");

    // A NOCK row that is not a plain number: how much the wallet holds is not known, and
    // that is what the block says. It is never worded as "the wallet holds no NOCK".
    for amount in ["187,264.2333", "1.87e5", "", "0.12345678901234567890123"] {
        let mut data = live_envelope().data;
        data.wallet_balances.iter_mut().filter(|b| b.token_symbol == "NOCK").for_each(|b| b.amount = amount.to_string());
        let block = exit_preview_block(&data);
        assert_eq!(block["status"], "wallet_nock_unknown", "{amount:?}");
        assert!(block["wallet_nock"].is_null(), "{amount:?}");
        assert_eq!(block["sizes"], json!([]));
        assert!(block["floor"]["nock_after_wallet_sale"].is_null());
        assert_eq!(
            block["floor"]["text"],
            "Your floor is 100,000 NOCK and you hold 195,449 NOCK, 95,449 above it. The wallet's NOCK is not a plain number in this snapshot, so what one swap could sell is not stated. While the floor is set, a total below it brings the DEFENSIVE LOCK directive and a push.",
            "{amount:?}"
        );
        assert!(!block.to_string().contains("holds no NOCK"));
        attach_exit_preview(&mut data);
        let event = exit_preview_event(&data).unwrap();
        assert_eq!(event["text"], "Exit preview: the wallet's NOCK is not a plain number in this snapshot; 195,449 NOCK held in total. Quotes are read only on a signed-in viewer's tap.");
        assert_eq!(event["numbers"], json!({ "wallet_nock": null, "total_nock": "195449", "locked_positions": "3" }));
        assert_eq!(event["tier"], "quiet");
        let text = xt::exit_preview_text(&serde_json::to_value(&data).unwrap(), None, Utc::now());
        assert!(text.contains("• In the wallet: not stated. The wallet's NOCK is not a plain number in this snapshot, so what one swap could sell is not stated. 195,449 NOCK held in total.\n"), "{text}");
        assert!(text.contains("• Amounts a read would quote: none (the wallet's NOCK is not known from this snapshot).\n"), "{text}");
    }

    // A Uniswap position is linked to its own page; an Aero one is not (see above).
    // The snapshot's own link for the live Aero positions is a deposit page; the block
    // does not carry it. The same position on a Uniswap protocol is linked to its page.
    let live = live_envelope().data;
    let aero_position = live.positions.iter().find(|p| p.position_id == "aerodrome-cl:base:6543553").unwrap();
    let deposit_page = crate::adapters::position_page_url(aero_position).expect("the snapshot links an Aero position to a page");
    assert!(deposit_page.contains("/deposit"), "{deposit_page}");
    assert_eq!(exit_position_page_url(aero_position), None);
    let mut data = live.clone();
    for p in data.positions.iter_mut().filter(|p| p.position_id == "aerodrome-cl:base:6543553") {
        p.protocol = "uniswap-v4".to_string();
    }
    let as_uniswap = data.positions.iter().find(|p| p.position_id == "aerodrome-cl:base:6543553").unwrap();
    let own_page = crate::adapters::position_page_url(as_uniswap).expect("a Uniswap position has its own page");
    assert!(own_page.starts_with("https://app.uniswap.org/positions/"), "{own_page}");
    assert_eq!(exit_position_page_url(as_uniswap), Some(own_page.clone()));
    let block = exit_preview_block(&data);
    assert_eq!(block["locked"][0]["page_url"].as_str(), Some(own_page.as_str()));
    assert!(block["locked"][1]["page_url"].is_null() && block["locked"][2]["page_url"].is_null());

    // No floor (0 means no floor rule): nothing is measured against one; one amount.
    let mut data = live_envelope().data;
    data.derived_metrics.global_status.nock_floor_target = "0".to_string();
    let block = exit_preview_block(&data);
    assert_eq!(block["floor"]["configured"], false);
    assert!(block["floor"]["target_nock"].is_null() && block["floor"]["delta_nock"].is_null());
    assert_eq!(block["floor"]["nock_after_wallet_sale"], "8185");
    assert!(block["floor"]["text"].as_str().unwrap().starts_with("No NOCK floor is set"));
    assert_eq!(block["sizes"], json!([{ "id": "wallet", "nock": "187264.2333" }]));

    // A floor above the total: no NOCK is above it, so one amount, and the figures say so.
    let mut data = live_envelope().data;
    data.derived_metrics.global_status.nock_floor_target = "200000".to_string();
    let block = exit_preview_block(&data);
    assert_eq!(block["floor"]["delta_nock"], "-4551");
    assert_eq!(block["sizes"], json!([{ "id": "wallet", "nock": "187264.2333" }]));
    assert!(block["floor"]["text"].as_str().unwrap().contains("4,551 below it"));

    // A floor so low that more NOCK is above it than the wallet holds: one amount.
    let mut data = live_envelope().data;
    data.derived_metrics.global_status.nock_floor_target = "1000".to_string();
    assert_eq!(exit_preview_block(&data)["sizes"], json!([{ "id": "wallet", "nock": "187264.2333" }]));

    // No cost basis in the snapshot: the cost line says so and gives no figure.
    let mut data = live_envelope().data;
    data.derived_metrics.cost_basis = None;
    let block = exit_preview_block(&data);
    assert!(block["basis"]["covered_nock"].is_null() && block["basis"]["held_nock"].is_null() && block["basis"]["cost_usd"].is_null());
    assert_eq!(block["basis"]["text"], "No whole-stack cost is on record (this snapshot carries no cost basis), so no cost is stated for the NOCK held.");
}

#[test]
fn test_attaching_the_block_reads_nothing_and_leaves_the_state_hash_alone() {
    // The attach step's whole signature: the snapshot, and nothing that could read.
    let _attach: fn(&mut SnapshotData) = attach_exit_preview;
    let _build: fn(&SnapshotData) -> serde_json::Value = exit_preview_block;
    // It sits in the cycle after the bet card and before the events, and is handed
    // neither the HTTP client nor the state.
    let ingest = include_str!("ingest.rs");
    let bets = ingest.find("attach_bet_suggestion(&mut snapshot_data").expect("the bet card is attached");
    let exit = ingest.find("attach_exit_preview(&mut snapshot_data);").expect("the exit preview is attached with the snapshot alone");
    let events = ingest.find("attach_maintenance_and_events(&mut snapshot_data").expect("the events are attached");
    assert!(bets < exit && exit < events);
    assert_eq!(ingest.matches("attach_exit_preview(").count(), 1);
    // Nothing in the cycle reads an exit quote.
    for needle in ["fetch_exit_quotes", "exit_quote_request", "refresh_exit_quotes"] {
        assert!(!ingest.contains(needle), "{needle}");
    }

    let before = live_envelope().data;
    assert!(before.derived_metrics.exit_preview.is_none(), "the 2.12.0 snapshot carries no block");
    let mut after = before.clone();
    attach_exit_preview(&mut after);
    assert_eq!(after.derived_metrics.exit_preview, Some(live_block()));
    // Same block from the same snapshot, every time.
    assert_eq!(exit_preview_block(&after), live_block());
    // The block is left out of the state hash: no new history row because of it.
    assert_eq!(compute_state_hash(&before), compute_state_hash(&after));
    assert!(canonical_state_json(&after).pointer("/derived_metrics/exit_preview").is_none());
    assert!(serde_json::to_value(&after).unwrap().pointer("/derived_metrics/exit_preview").is_some());
    // A snapshot without the block serializes without the key, as before 2.16.0.
    assert!(serde_json::to_value(&before).unwrap().pointer("/derived_metrics/exit_preview").is_none());
}

#[test]
fn test_the_exit_event_is_quiet_and_present_only_with_the_block() {
    let now = Utc::now();
    let without = live_envelope().data;
    assert_eq!(exit_preview_event(&without), None);
    let events = events_block(&without, None, false, now);
    assert!(events.as_array().unwrap().iter().all(|e| e["kind"] != "exit_preview"));

    let with = live_envelope_with_block().data;
    let events = events_block(&with, None, false, now);
    let exit: Vec<&serde_json::Value> = events.as_array().unwrap().iter().filter(|e| e["kind"] == "exit_preview").collect();
    assert_eq!(exit.len(), 1);
    let e = exit[0];
    assert_eq!(e["id"].as_str(), Some(xt::EXIT_PREVIEW_ID));
    assert_eq!(e["id"], "exit_preview:NOCK");
    assert_eq!(e["tier"], "quiet");
    assert_eq!(e["card"], "exit");
    assert!(e["would_sign"].is_null());
    assert_eq!(e["links"], json!([]));
    assert_eq!(e["source"], "derived_metrics.exit_preview");
    assert_eq!(e["deep_link"], "#event-exit-preview-nock");
    assert_eq!(e["text"], "Exit preview: 187,264.2333 NOCK in the wallet of 195,449 NOCK held, the rest in 3 positions. Quotes are read only on a signed-in viewer's tap.");
    assert_eq!(e["numbers"], json!({ "wallet_nock": "187264.2333", "total_nock": "195449", "locked_positions": "3" }));
    // The event as the worker emits it for the live snapshot, byte for byte. The
    // dashboard's tests read this file; they type no event by hand.
    // (`since` is the time the cycle ran; a fixed one is given so the file is the same every run.)
    let at_a_fixed_time = events_block(&with, None, false, at("2026-12-06T14:18:20Z"));
    let pinned = at_a_fixed_time.as_array().unwrap().iter().find(|e| e["kind"] == "exit_preview").unwrap();
    assert_pinned("exit_preview_event.json", pinned);
    let mut same_but_since = pinned.clone();
    same_but_since["since"] = e["since"].clone();
    assert_eq!(&same_but_since, e);
    // It is quiet whatever the block says, and it changes no other event.
    let mut none = with.clone();
    none.wallet_balances.retain(|b| b.token_symbol != "NOCK");
    attach_exit_preview(&mut none);
    assert_eq!(exit_preview_event(&none).unwrap()["tier"], "quiet");
    let others = |v: &serde_json::Value| v.as_array().unwrap().iter().filter(|e| e["kind"] != "exit_preview").cloned().collect::<Vec<_>>();
    assert_eq!(others(&events), others(&events_block(&without, None, false, now)));
    // The directive and its strings are not this block's to touch.
    assert_eq!(with.derived_metrics.global_status.nock_floor_delta, without.derived_metrics.global_status.nock_floor_delta);
}

// ---------------- The ladder line (a wording defect found on the live box) ----------------

#[test]
fn test_a_ladder_with_every_rung_withdrawn_is_not_called_all_0_rungs_deployed() {
    // The deployed worker's own block on 2026-12-06: three rungs, all withdrawn.
    let l = read_json("ladder_suggestion_3_withdrawn.json");
    assert_eq!(l["status"], "ladder_deployed");
    assert_eq!((l["shape"]["of"].as_u64(), l["shape"]["deployed"].as_u64()), (Some(3), Some(0)));
    assert!(l["shape"]["rungs"].as_array().unwrap().iter().all(|r| r["status"] == "withdrawn"));
    assert_eq!(ladder_deployed_line(&l, 0, 3), "Ladder: nothing is left to deposit (3 withdrawn).");

    // Through the events of that snapshot: the line it printed was "Ladder: all 0 rungs deployed".
    let live = live_envelope();
    let was = live.data.derived_metrics.events.as_ref().unwrap().as_array().unwrap().iter().find(|e| e["kind"] == "ladder_suggestion").unwrap().clone();
    assert_eq!(was["text"], "Ladder: all 0 rungs deployed");
    let events = events_block(&live.data, None, false, Utc::now());
    let now_says = events.as_array().unwrap().iter().find(|e| e["kind"] == "ladder_suggestion").unwrap();
    assert_eq!(now_says["text"], "Ladder: nothing is left to deposit (3 withdrawn).");
    assert_eq!(now_says["tier"], "quiet");
    assert_eq!(now_says["numbers"], json!({ "deployed": "0", "of": "3" }));
    assert!(!events.to_string().contains("all 0 rung"));

    // "All N rungs deployed" is still said when all N are.
    assert_eq!(ladder_deployed_line(&json!({ "headline": "Ladder deployed: all 3 deposits are done." }), 3, 3), "Ladder: all 3 rungs deployed");
    assert_eq!(ladder_deployed_line(&json!({}), 1, 1), "Ladder: all 1 rung deployed");
    // Two of three in and the cap left out: the block's own headline, not "all 2 rungs".
    let cap_out = json!({ "headline": "Ladder deployed: 2 of 3 deposits are done, and the reserve leaves no room for the cap." });
    assert_eq!(ladder_deployed_line(&cap_out, 2, 3), "Ladder deployed: 2 of 3 deposits are done, and the reserve leaves no room for the cap.");
    // Without a headline the count is stated plainly.
    assert_eq!(ladder_deployed_line(&json!({}), 0, 3), "Ladder: nothing is left to deposit (0 of 3 rungs deployed).");
    assert_eq!(ladder_deployed_line(&json!({}), 0, 0), "Ladder: nothing is left to deposit (0 of 0 rungs deployed).");
}

// ---------------- The read path, replayed from the recorded answers ----------------
// A local JSON-RPC server that answers each request with what the node answered at the
// fixture's block. Nothing leaves the machine. A call the fixture does not hold gets an
// RPC error (and is counted), never an invented answer.

#[derive(Clone, Default)]
struct Replay {
    /// Calls whose data starts with one of these get an RPC error instead of their answer.
    withhold: Vec<&'static str>,
    /// Calls whose data starts with one of these are answered HTTP 429 with no body, as a
    /// throttling endpoint answers. "0x" is every call.
    throttle: Vec<&'static str>,
    /// Calls whose data starts with one of these are answered with this result instead
    /// of the recorded one (what a broken or hostile endpoint might send).
    answer_with: Vec<(&'static str, String)>,
    /// The header read answers only after this long.
    header_delay: std::time::Duration,
    /// Every eth_call answers only after this long, so calls in flight together overlap.
    call_delay: std::time::Duration,
}

#[derive(Clone, Default)]
struct Seen {
    requests: Arc<std::sync::Mutex<Vec<serde_json::Value>>>,
    unknown: Arc<std::sync::atomic::AtomicUsize>,
    in_flight: Arc<std::sync::atomic::AtomicUsize>,
    most_at_once: Arc<std::sync::atomic::AtomicUsize>,
}

impl Seen {
    fn count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
    fn unknown(&self) -> usize {
        self.unknown.load(std::sync::atomic::Ordering::SeqCst)
    }
    /// The most eth_calls that were being answered at the same moment.
    fn most_at_once(&self) -> usize {
        self.most_at_once.load(std::sync::atomic::Ordering::SeqCst)
    }
    /// How many of the requests seen were calls whose data starts with `selector`.
    fn calls_of(&self, selector: &str) -> usize {
        self.requests.lock().unwrap().iter().filter(|r| r["params"][0]["data"].as_str().is_some_and(|d| d.starts_with(selector))).count()
    }
}

async fn replay_rpc(opts: Replay) -> (String, Seen) {
    use std::sync::atomic::Ordering::SeqCst;
    let requests = Arc::new(recorded_requests());
    let seen = Seen::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a local port");
    let url = format!("http://{}", listener.local_addr().unwrap());
    let handler = {
        let seen = seen.clone();
        move |Json(req): Json<serde_json::Value>| {
            let (requests, seen, opts) = (requests.clone(), seen.clone(), opts.clone());
            async move {
                seen.requests.lock().unwrap().push(req.clone());
                let reply = |answer: &serde_json::Value| {
                    let mut body = json!({ "jsonrpc": "2.0", "id": req["id"] });
                    for (k, v) in answer.as_object().unwrap() {
                        body[k] = v.clone();
                    }
                    Json(body).into_response()
                };
                let error = |message: &str| Json(json!({ "jsonrpc": "2.0", "id": req["id"], "error": { "code": -32000, "message": message } })).into_response();
                if req["method"] == "eth_getBlockByNumber" {
                    tokio::time::sleep(opts.header_delay).await;
                    let header = requests.iter().find(|r| r["method"] == "eth_getBlockByNumber").expect("the fixture holds the header");
                    return reply(&header["response"]);
                }
                let now = seen.in_flight.fetch_add(1, SeqCst) + 1;
                seen.most_at_once.fetch_max(now, SeqCst);
                tokio::time::sleep(opts.call_delay).await;
                seen.in_flight.fetch_sub(1, SeqCst);
                let to = req["params"][0]["to"].as_str().unwrap_or_default();
                let data = req["params"][0]["data"].as_str().unwrap_or_default();
                if opts.throttle.iter().any(|s| data.starts_with(s)) {
                    return StatusCode::TOO_MANY_REQUESTS.into_response();
                }
                if opts.withhold.iter().any(|s| data.starts_with(s)) {
                    return error("this answer is withheld by the test");
                }
                if let Some((_, result)) = opts.answer_with.iter().find(|(s, _)| data.starts_with(s)) {
                    return reply(&json!({ "result": result }));
                }
                let recorded = requests.iter().find(|r| {
                    r["method"] == req["method"]
                        && r["block"] == req["params"][1]
                        && r["to"].as_str().is_some_and(|t| t.eq_ignore_ascii_case(to))
                        && r["data"].as_str().is_some_and(|d| d.eq_ignore_ascii_case(data))
                });
                match recorded {
                    Some(r) => reply(&r["response"]),
                    None => {
                        seen.unknown.fetch_add(1, SeqCst);
                        error("no recorded answer for this call")
                    }
                }
            }
        }
    };
    let app = axum::Router::new().route("/", axum::routing::post(handler));
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (url, seen)
}

fn pinned_quotes() -> serde_json::Value {
    read_json(&format!("exit_quotes_payload_block_{EXIT_BLOCK}.json"))
}

#[tokio::test]
async fn test_the_read_path_on_the_recorded_answers_gives_the_pinned_payload() {
    let (url, seen) = replay_rpc(Replay::default()).await;
    let quotes = fetch_exit_quotes(&Client::new(), &url, &live_inputs()).await;
    // What POST /v1/exit/quotes/refresh answers for this read, byte for byte. The
    // dashboard's tests build on this file.
    assert_pinned(&format!("exit_quotes_payload_block_{EXIT_BLOCK}.json"), &serde_json::to_value(&quotes).unwrap());
    // One read is 26 requests, each one the fixture holds, each eth_call at the one block.
    assert_eq!(seen.count(), 26);
    assert_eq!(seen.unknown(), 0);
    // The quotes go out a few at a time, never all eighteen together.
    assert!(seen.most_at_once() <= EXIT_QUOTES_AT_ONCE, "{} calls were in flight at once", seen.most_at_once());
    let block_hex = format!("0x{EXIT_BLOCK:x}");
    for r in seen.requests.lock().unwrap().iter() {
        match r["method"].as_str().unwrap() {
            "eth_getBlockByNumber" => assert_eq!(r["params"], json!(["latest", false])),
            "eth_call" => {
                assert_eq!(r["params"][1], json!(block_hex));
                // A read: to and data. No sender, no value, no gas: nothing that could be sent.
                assert_eq!(r["params"][0].as_object().unwrap().keys().collect::<Vec<_>>(), ["data", "to"]);
            }
            other => panic!("the read made a call that is not a read: {other}"),
        }
    }

    assert_eq!(quotes.status, "ok");
    assert_eq!(quotes.detail, None);
    assert!(!quotes.cooldown);
    assert_eq!(quotes.block_number, Some(EXIT_BLOCK));
    assert_eq!(quotes.quoted_at.as_deref(), Some("2026-12-06T14:13:20+00:00"));
    assert_eq!(quotes.age_seconds, None, "the age is stated when a body is served, not when it is read");
    assert_eq!(quotes.snapshot_generated_at, live_inputs().snapshot_generated_at);
    assert_eq!(quotes.wallet_nock_at_block.as_deref(), Some("187264.2332922150918107"));
    let reference = quotes.reference.as_ref().unwrap();
    assert_eq!((reference.pool.as_str(), reference.label.as_str(), reference.mid_usd.as_str()), (UNISWAP_V4_USDC_NOCK_3PCT_ID, xt::EXIT_REFERENCE_LABEL, "0.00945088"));
    assert_eq!(quotes.sizes.iter().map(|s| (s.id.as_str(), s.nock_in.as_str())).collect::<Vec<_>>(), [("wallet", "187264.2332922150918107"), ("above_floor", "95449")]);
    let supply = quotes.supply.as_ref().unwrap();
    assert_eq!((supply.total_nock.as_str(), supply.wallet_share_pct.as_str()), ("1597440086.02886962890625", "0.01172"));
    let depth = quotes.depth.as_ref().unwrap();
    assert_eq!(depth.pool, AERODROME_V2_USDC_NOCK);
    assert_eq!((depth.nock_reserve.as_str(), depth.usdc_reserve.as_str(), depth.sale_share_of_nock_reserve_pct.as_str()), ("33297567.2515376574089942", "321722.947058", "0.56"));
    // No holder rank is estimated: it is not read, and the reason is given.
    assert_eq!(quotes.holder_rank, ExitHolderRank { status: "not_read".to_string(), reason: "no keyless source of the NOCK holder list on Base answered on 2026-12-06; rank is not shown".to_string() });
    assert_eq!(quotes.caveat, xt::EXIT_CAVEAT);
}

#[test]
fn test_the_pinned_payload_names_the_place_that_returns_more_as_a_fact() {
    let q = pinned_quotes();
    let wallet = &q["sizes"][0];
    assert_eq!(wallet["id"], "wallet");
    let (aero, uni, pool) = (&wallet["venues"][0], &wallet["venues"][1], &wallet["venues"][2]);
    assert_eq!(wallet["venues"].as_array().unwrap().len(), 3);
    assert_eq!((aero["venue"].as_str(), uni["venue"].as_str(), pool["venue"].as_str()), (Some("Aero"), Some("Uniswap"), Some("Aerodrome v2 pool")));
    // Aero is what the Aero app's own quoter answers: at most 452.04 USDC at this block,
    // on its basic pool, drained. The link to the Aero app sits beside that figure and no
    // other.
    assert_eq!(aero["usdc_out"], "452.036896");
    assert_eq!(aero["route"]["id"], "aero-basic-direct");
    assert_eq!(aero["route"]["hops"], json!([{ "pool": AERO_BASIC_USDC_NOCK.to_lowercase(), "kind": "Aero basic volatile", "fee_pct": "0.3" }]));
    assert_eq!(aero["drained"], true);
    assert_eq!(aero["swap_url"], "https://app.aero.xyz/swap");
    assert!(aero["swap_url_note"].is_null());
    // The v2 pool, asked directly, is its own place: its figure, no link, and why.
    assert_eq!(pool["usdc_out"], "1793.870971");
    assert_eq!(pool["route"]["id"], "aerodrome-v2-direct");
    assert_eq!(pool["route"]["label"], "NOCK → USDC");
    assert_eq!(pool["route"]["hops"], json!([{ "pool": AERODROME_V2_USDC_NOCK, "kind": "Aerodrome v2 volatile", "fee_pct": "0.3" }]));
    assert!(pool["swap_url"].is_null(), "no app was observed to trade this pool, so nothing is linked");
    assert_eq!(pool["swap_url_note"].as_str(), Some(xt::EXIT_NO_LINK_NOTE_V2_POOL));
    assert_eq!(pool["drained"], false);
    assert_eq!(uni["usdc_out"], "1691.683056");
    assert_eq!(uni["route"]["id"], "uniswap-v4-direct");
    assert_eq!(uni["route"]["hops"][0]["fee_pct"], "3");
    assert_eq!(uni["swap_url"], "https://app.uniswap.org/swap");
    assert!(uni["swap_url_note"].is_null());
    // The effective price is USDC out over NOCK in; against the mid it is signed.
    assert_eq!(pool["effective_price_usd"], "0.00957936");
    assert_eq!(uni["effective_price_usd"], "0.00903367");
    assert_eq!(aero["effective_price_usd"], "0.00241390");
    assert_eq!(uni["vs_mid_pct"], "-4.41", "negative: under the mid of the reference pool");
    assert_eq!(pool["vs_mid_pct"], "1.36", "the v2 pool's price sits above the reference pool's mid at this block");
    assert_eq!(aero["vs_mid_pct"], "-74.46");
    let mid: f64 = q["reference"]["mid_usd"].as_str().unwrap().parse().unwrap();
    for v in [aero, uni, pool] {
        let price: f64 = v["effective_price_usd"].as_str().unwrap().parse().unwrap();
        let pct: f64 = v["vs_mid_pct"].as_str().unwrap().parse().unwrap();
        assert!(((price / mid - 1.0) * 100.0 - pct).abs() < 0.01);
        assert_eq!(pct < 0.0, price < mid);
    }
    // Which place returns more, by how much: 1,793.870971 − 1,691.683056 = 102.187915.
    // The place named is the pool, never "Aero": nothing the Aero app quotes comes near it.
    assert_eq!(wallet["more_usdc_venue"], "Aerodrome v2 pool");
    assert_eq!(wallet["more_usdc_by_usd"], "102.19");
    assert_eq!(wallet["more_usdc_by_pct"], "6.04");
    assert_eq!(1_793_870_971u128 - 1_691_683_056, 102_187_915);
    assert_eq!(
        wallet["comparison"],
        "Aerodrome v2 pool returns more USDC by 6.04% ($102.19) for 187,264.2333 NOCK at block 66880123: 1,793.870971 USDC against 1,691.683056 on Uniswap and 452.036896 on Aero."
    );

    // At the NOCK above the floor Uniswap's most-USDC route is the other v4 pool.
    let above = &q["sizes"][1];
    assert_eq!((above["id"].as_str(), above["nock_in"].as_str()), (Some("above_floor"), Some("95449")));
    assert_eq!(above["venues"][1]["route"]["id"], "uniswap-v4-direct-150");
    assert_eq!(above["venues"][1]["route"]["hops"][0]["fee_pct"], "1.5");
    assert_eq!(above["venues"][1]["route"]["hops"][0]["pool"].as_str(), Some(UNISWAP_V4_USDC_NOCK_15PCT_ID));
    assert_eq!(above["venues"][0]["route"]["id"], "aero-basic-direct");
    assert_eq!(above["venues"][2]["route"]["id"], "aerodrome-v2-direct");
    assert_eq!(above["more_usdc_venue"], "Aerodrome v2 pool");
    assert_eq!(above["more_usdc_by_usd"], "37.12");
    assert_eq!(above["more_usdc_by_pct"], "4.22");
    assert_eq!(
        above["comparison"],
        "Aerodrome v2 pool returns more USDC by 4.22% ($37.12) for 95,449 NOCK at block 66880123: 916.846548 USDC against 879.723192 on Uniswap and 364.249885 on Aero."
    );
    // The place named as returning more carries no link at either amount.
    for size in q["sizes"].as_array().unwrap() {
        let named = size["venues"].as_array().unwrap().iter().find(|v| v["venue"] == size["more_usdc_venue"]).unwrap();
        assert!(named["swap_url"].is_null());
        assert_eq!(named["swap_url_note"].as_str(), Some(xt::EXIT_NO_LINK_NOTE_V2_POOL));
    }

    // The links are the two swap pages and nothing else: no amount, token or route in them.
    let text = q.to_string();
    let mut links: Vec<&str> = text.match_indices("https://").map(|(i, _)| text[i..].split('"').next().unwrap()).collect();
    links.sort();
    links.dedup();
    assert_eq!(links, ["https://app.aero.xyz/swap", "https://app.uniswap.org/swap"]);
    // The payload's top-level keys are the contract's.
    assert_eq!(
        q.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["age_seconds", "block_number", "caveat", "cooldown", "depth", "detail", "holder_rank", "quoted_at", "reference", "sizes", "snapshot_generated_at", "status", "supply", "wallet_nock_at_block"]
    );
    assert_eq!(
        q["sizes"][0]["venues"][0].as_object().unwrap().keys().collect::<Vec<_>>(),
        ["drained", "effective_price_usd", "reason", "route", "routes_tried", "status", "swap_url", "swap_url_note", "usdc_out", "venue", "vs_mid_pct"]
    );
    assert_eq!(q["sizes"][0]["venues"][0]["routes_tried"][0].as_object().unwrap().keys().collect::<Vec<_>>(), ["drained", "id", "label", "reason", "status", "usdc_out"]);
    // Nothing a trade would need is in it.
    let lower = text.to_lowercase();
    for word in ["calldata", "min_out", "minimum", "slippage", "deadline", "approve", "permit", "signature"] {
        assert!(!lower.contains(word), "{word}");
    }
}

/// Budgets short enough for a test that waits on a stalled endpoint.
fn quick_budgets() -> ExitBudgets {
    ExitBudgets {
        block_read: std::time::Duration::from_millis(300),
        side_request: std::time::Duration::from_millis(500),
        quote_request: std::time::Duration::from_millis(500),
        attempts: 1,
        fees: std::time::Duration::from_millis(500),
        whole_read: std::time::Duration::from_secs(5),
    }
}

#[tokio::test]
async fn test_what_could_not_be_read_is_said_and_nothing_is_guessed() {
    let quick = quick_budgets();
    // The mid, the supply, the reserves and the v2 fee are withheld: the quotes stand,
    // marked partial; no figure is given against a mid, and the fee is null.
    let (url, _) = replay_rpc(Replay { withhold: vec![V4_STATE_VIEW_GET_SLOT0, ERC20_TOTAL_SUPPLY, POOL_GET_RESERVES, FACTORY_GET_FEE], ..Default::default() }).await;
    let q = fetch_exit_quotes_within(&Client::new(), &url, &live_inputs(), &quick).await;
    assert_eq!(q.status, "partial");
    let detail = q.detail.clone().unwrap();
    assert!(detail.contains("the mid of the reference pool was not read"), "{detail}");
    assert!(detail.contains("the NOCK total supply was not read") && detail.contains("the reserves of the Aerodrome v2 pool were not read"), "{detail}");
    assert!(q.reference.is_none() && q.supply.is_none() && q.depth.is_none());
    let pool = &q.sizes[0].venues[2];
    assert_eq!((pool.venue.as_str(), pool.usdc_out.as_deref()), ("Aerodrome v2 pool", Some("1793.870971")));
    assert_eq!(pool.vs_mid_pct, None);
    assert_eq!(pool.route.as_ref().unwrap().hops[0].fee_pct, None, "a fee that was not read is null, never a default");
    assert_eq!(q.sizes[0].more_usdc_venue.as_deref(), Some("Aerodrome v2 pool"));
    // Without a mid only the pair rule can mark a route: the larger amount's, not the smaller's.
    let cl = |s: usize| q.sizes[s].venues[0].routes_tried.iter().find(|r| r.id == "aero-cl50-weth").unwrap().clone();
    assert!(cl(0).drained && !cl(1).drained);
    // Aero's basic pool returns 452.04 against 364.25: more than 1.05 times, so with no
    // mid it is not marked. The rule says only what it can.
    let aero = &q.sizes[0].venues[0];
    assert_eq!((aero.route.as_ref().unwrap().id.as_str(), aero.drained, aero.reason.as_deref()), ("aero-basic-direct", false, None));

    // The wallet's balance withheld: nothing is quoted, and the reason names the block.
    let (url, seen) = replay_rpc(Replay { withhold: vec![ERC20_BALANCE_OF], ..Default::default() }).await;
    let q = fetch_exit_quotes_within(&Client::new(), &url, &live_inputs(), &quick).await;
    assert_eq!(q.status, "unavailable");
    assert_eq!(q.detail.as_deref(), Some("the wallet's NOCK balance could not be read at block 66880123, so nothing was quoted"));
    assert!(q.sizes.is_empty() && q.block_number.is_none() && q.wallet_nock_at_block.is_none());
    assert_eq!(seen.count(), 5, "the header and the four side reads; no quote was asked for");

    // The header read stalls: nothing is asked after it.
    let (url, seen) = replay_rpc(Replay { header_delay: std::time::Duration::from_secs(2), ..Default::default() }).await;
    let q = fetch_exit_quotes_within(&Client::new(), &url, &live_inputs(), &quick).await;
    assert_eq!(q.status, "unavailable");
    assert_eq!(q.detail.as_deref(), Some("the latest block could not be read, so nothing was quoted"));
    assert_eq!(seen.requests.lock().unwrap().iter().filter(|r| r["method"] == "eth_call").count(), 0);

    // An endpoint that is not there: the same words, and the URL is in none of them.
    let q = fetch_exit_quotes_within(&Client::new(), "http://127.0.0.1:1/v2/SECRETKEY", &live_inputs(), &quick).await;
    assert_eq!(q.status, "unavailable");
    assert!(!serde_json::to_string(&q).unwrap().contains("SECRETKEY"));
}

fn pinned_partial() -> serde_json::Value {
    read_json(&format!("exit_quotes_partial_block_{EXIT_BLOCK}.json"))
}

#[tokio::test]
async fn test_a_partial_read_with_a_place_unavailable_is_pinned_for_the_dashboard() {
    // The recorded answers with some of them taken away, through the worker's own read
    // path: the mid, the supply and the reserves are answered with an RPC error, the Aero
    // basic pool's fee read fails, and the v2 pool's own quote is answered HTTP 429. What
    // the worker says then is pinned byte for byte; the dashboard draws its
    // unavailable-place, no-mid and fee-not-read rows from this file, not from data
    // typed by hand.
    let (url, seen) = replay_rpc(Replay {
        withhold: vec![V4_STATE_VIEW_GET_SLOT0, ERC20_TOTAL_SUPPLY, POOL_GET_RESERVES, AERO_CUSTOM_FEE],
        throttle: vec![POOL_GET_AMOUNT_OUT],
        ..Default::default()
    })
    .await;
    let q = fetch_exit_quotes(&Client::new(), &url, &live_inputs()).await;
    assert_pinned(&format!("exit_quotes_partial_block_{EXIT_BLOCK}.json"), &serde_json::to_value(&q).unwrap());
    assert_eq!(q.status, "partial");
    assert_eq!(q.block_number, Some(EXIT_BLOCK));
    assert!(q.reference.is_none() && q.supply.is_none() && q.depth.is_none());
    assert_eq!(
        q.detail.as_deref(),
        Some("Aerodrome v2 pool for 187,264.2333 NOCK: its one route could not be quoted: the RPC answered HTTP 429; Aerodrome v2 pool for 95,449 NOCK: its one route could not be quoted: the RPC answered HTTP 429; the mid of the reference pool was not read, so no figure is given against it; the NOCK total supply was not read; the reserves of the Aerodrome v2 pool were not read")
    );
    for size in &q.sizes {
        let (aero, uni, pool) = (&size.venues[0], &size.venues[1], &size.venues[2]);
        // The place that could not be quoted: no figure, no link, no note, its reason.
        assert_eq!((pool.venue.as_str(), pool.status.as_str()), ("Aerodrome v2 pool", "unavailable"));
        assert_eq!(pool.reason.as_deref(), Some("its one route could not be quoted: the RPC answered HTTP 429"));
        assert!(pool.usdc_out.is_none() && pool.route.is_none() && pool.swap_url.is_none() && pool.swap_url_note.is_none());
        assert_eq!(pool.routes_tried.len(), 1);
        assert_eq!((pool.routes_tried[0].status.as_str(), pool.routes_tried[0].reason.as_deref()), ("unavailable", Some("the RPC answered HTTP 429")));
        // The two that were quoted are compared, and the one that was not is not named.
        assert_eq!(size.more_usdc_venue.as_deref(), Some("Uniswap"));
        assert!(size.comparison.starts_with("Uniswap returns more USDC by "), "{}", size.comparison);
        assert!(size.comparison.ends_with(" on Aero."), "{}", size.comparison);
        assert!(!size.comparison.contains("Aerodrome v2 pool"));
        // No mid: no figure against it, anywhere.
        assert!(aero.vs_mid_pct.is_none() && uni.vs_mid_pct.is_none());
        // The Aero basic pool's fee needs two reads; one failed, so it is null.
        assert_eq!(aero.route.as_ref().unwrap().id, "aero-basic-direct");
        assert_eq!(aero.route.as_ref().unwrap().hops[0].fee_pct, None);
    }
    assert_eq!(q.sizes[0].comparison, "Uniswap returns more USDC by 274.24% ($1,239.65) for 187,264.2333 NOCK at block 66880123: 1,691.683056 USDC against 452.036896 on Aero.");
    assert_eq!(q.sizes[1].comparison, "Uniswap returns more USDC by 141.52% ($515.47) for 95,449 NOCK at block 66880123: 879.723192 USDC against 364.249885 on Aero.");
    assert_eq!((1_691_683_056u128 - 452_036_896, 879_723_192u128 - 364_249_885), (1_239_646_160, 515_473_307));
    // A 429 is not asked again: the pool's quote was asked once for each amount. A node's
    // RPC error is: the mid, the supply and the reserves were asked three times each. The
    // two fee reads of the Aero basic pool are asked once each, and no fee is read for a
    // place that gave no figure. 1 header + (1 + 3 + 3 + 3) side reads + 18 quotes + 2.
    assert_eq!(seen.calls_of(POOL_GET_AMOUNT_OUT), 2);
    for thrice in [V4_STATE_VIEW_GET_SLOT0, ERC20_TOTAL_SUPPLY, POOL_GET_RESERVES] {
        assert_eq!(seen.calls_of(thrice), 3, "{thrice}");
    }
    assert_eq!((seen.calls_of(ERC20_BALANCE_OF), seen.calls_of(AERO_CUSTOM_FEE), seen.calls_of(AERO_DEFAULT_FEE), seen.calls_of(FACTORY_GET_FEE)), (1, 1, 1, 0));
    assert_eq!(seen.count(), 31);
    assert_eq!(seen.unknown(), 0);
    assert_eq!(pinned_partial()["status"], "partial");
}

#[tokio::test]
async fn test_a_throttled_or_stalled_endpoint_is_not_asked_again_and_a_lagging_node_is() {
    // Every eth_call answered HTTP 429: the header, then the four side reads once each.
    // Nothing is asked again, and nothing is quoted without the wallet's balance.
    let (url, seen) = replay_rpc(Replay { throttle: vec!["0x"], ..Default::default() }).await;
    let q = fetch_exit_quotes(&Client::new(), &url, &live_inputs()).await;
    assert_eq!(q.status, "unavailable");
    assert_eq!(q.detail.as_deref(), Some("the wallet's NOCK balance could not be read at block 66880123, so nothing was quoted"));
    assert_eq!(seen.count(), 5);

    // Only the quoters throttled: 1 header, 4 side reads, 18 quotes asked once each, and
    // one fee read for the v2 pool, which is not a quoter and did answer.
    let quoters = vec!["0x76278b93", "0xcdca1753", "0xaa9d21cb", "0xca253dc9"];
    let (url, seen) = replay_rpc(Replay { throttle: quoters.clone(), ..Default::default() }).await;
    let q = fetch_exit_quotes(&Client::new(), &url, &live_inputs()).await;
    assert_eq!(q.status, "partial");
    assert_eq!(seen.count(), 1 + 4 + 18 + 1);
    for size in &q.sizes {
        assert_eq!(size.venues[0].reason.as_deref(), Some("none of its 4 routes could be quoted: the RPC answered HTTP 429"));
        assert_eq!(size.venues[1].status, "unavailable");
        assert_eq!(size.venues[2].status, "ok");
        assert!(size.more_usdc_venue.is_none(), "with one place quoted none is named");
        assert!(size.comparison.starts_with("Only Aerodrome v2 pool could be quoted for "), "{}", size.comparison);
    }

    // A node that answers with an RPC error that is not a revert (what "header not found"
    // is, from a node that has not seen the block yet) is asked again: three times in all.
    let (url, seen) = replay_rpc(Replay { withhold: quoters, ..Default::default() }).await;
    let q = fetch_exit_quotes(&Client::new(), &url, &live_inputs()).await;
    assert_eq!(q.status, "partial");
    assert_eq!(seen.count(), 1 + 4 + 16 * 3 + 2 + 1, "sixteen quoter calls three times each, the pool's two once each, its fee");
    assert_eq!(q.sizes[0].venues[1].reason.as_deref(), Some("none of its 4 routes could be quoted: the RPC answered with error -32000: this answer is withheld by the test"));

    // Which failures are asked again is decided by the words classify_quote_call writes.
    let node_error = classify_quote_call(&json!({ "error": { "code": -32000, "message": "header not found" } }));
    let Err(QuoteCallFailure::NoAnswer(why)) = node_error else { panic!("an RPC error that is not a revert is 'no answer'") };
    assert_eq!(why, "the RPC answered with error -32000: header not found");
    assert!(is_node_error_answer(&why));
    let Err(QuoteCallFailure::NoAnswer(why)) = classify_quote_call(&json!({ "error": { "message": "unknown block" } })) else { panic!() };
    assert!(is_node_error_answer(&why));
    for not_asked_again in ["the RPC answered HTTP 429", "the RPC answered HTTP 503", "the quote request timed out", "the connection to the RPC failed", "the quote request failed in transit", "the RPC's answer was not JSON", "the RPC's answer had neither a result nor an error", "the RPC did not answer"] {
        assert!(!is_node_error_answer(not_asked_again), "{not_asked_again}");
    }
    // A revert is the contract's answer and was never asked again.
    assert!(matches!(classify_quote_call(&json!({ "error": { "code": 3, "message": "execution reverted: IP" } })), Err(QuoteCallFailure::Reverted(_))));
}

#[tokio::test]
async fn test_the_quotes_go_out_six_at_a_time() {
    // Each call answers after 60 ms, so calls sent together are in flight together. With
    // no limit the 18 quotes would all be; the read sends them EXIT_QUOTES_AT_ONCE at a time.
    let (url, seen) = replay_rpc(Replay { call_delay: std::time::Duration::from_millis(60), ..Default::default() }).await;
    let quotes = fetch_exit_quotes(&Client::new(), &url, &live_inputs()).await;
    assert_eq!(quotes.status, "ok");
    assert_eq!(serde_json::to_value(&quotes).unwrap(), pinned_quotes(), "the same read, whatever the order its answers came in");
    assert_eq!(seen.count(), 26);
    assert_eq!(seen.most_at_once(), EXIT_QUOTES_AT_ONCE);
}

// ---------------- The two endpoints ----------------

fn exit_state(snapshot: Option<SnapshotEnvelope>) -> Arc<AppState> {
    // The placeholder key: this worker has no RPC endpoint of its own to reach.
    let config: AppConfig = serde_yaml::from_str(&format!("alchemy_api_keys: [\"YOUR_ALCHEMY_API_KEY\"]\ntracked_wallets: [\"{}\"]\n", live_wallet())).unwrap();
    Arc::new(AppState {
        db: sqlx::postgres::PgPoolOptions::new().acquire_timeout(std::time::Duration::from_millis(200)).connect_lazy("postgres://nobody@127.0.0.1:1/none").unwrap(),
        http_client: Client::new(),
        config: Arc::new(config),
        latest_snapshot: Mutex::new(snapshot),
        last_sync_duration_ms: std::sync::atomic::AtomicU64::new(0),
        last_ingest_error: std::sync::Mutex::new(None),
        cycle_gate: CycleGate::default(),
        quote_refresh_at: std::sync::Mutex::new(None),
        exit: ExitState::default(),
        history: HistoryState::default(),
        presence: Presence::default(),
    })
}

/// As if the wait between two reads had passed.
fn let_the_wait_pass(state: &Arc<AppState>) {
    *state.exit.not_before.lock().unwrap() = None;
}

fn time_left(state: &Arc<AppState>) -> Option<std::time::Duration> {
    state.exit.not_before.lock().unwrap().map(|until| until.saturating_duration_since(std::time::Instant::now()))
}

const TEST_TOKEN: &str = "exit-preview-test-session";

/// A signed-in viewer's headers for `state`.
fn signed_in(state: &Arc<AppState>) -> HeaderMap {
    state.presence.restore_session(&hex::encode(Sha256::digest(TEST_TOKEN.as_bytes())), Utc::now(), Utc::now());
    let mut headers = HeaderMap::new();
    headers.insert(axum::http::header::AUTHORIZATION, format!("Bearer {TEST_TOKEN}").parse().unwrap());
    headers
}

/// A served body with its age taken out, to compare with a pinned payload (whose age is
/// null: it was never served).
fn without_age(body: &serde_json::Value) -> serde_json::Value {
    let mut out = body.clone();
    out["age_seconds"] = serde_json::Value::Null;
    out
}

async fn body_of(resp: Response) -> (StatusCode, HeaderMap, serde_json::Value) {
    let (status, headers) = (resp.status(), resp.headers().clone());
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20).await.unwrap();
    (status, headers, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn test_a_refresh_needs_a_signed_in_viewer_and_reads_nothing_without_one() {
    let (url, seen) = replay_rpc(Replay::default()).await;
    let state = exit_state(Some(live_envelope_with_block()));
    // No session.
    let (status, _, body) = body_of(refresh_exit_quotes(&state, &HeaderMap::new(), Some(&url)).await).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "SIGN_IN_REQUIRED");
    // A token nobody signed in with.
    let mut wrong = HeaderMap::new();
    wrong.insert(axum::http::header::AUTHORIZATION, "Bearer not-a-session".parse().unwrap());
    let (status, _, body) = body_of(refresh_exit_quotes(&state, &wrong, Some(&url)).await).await;
    assert_eq!((status, body["error"].as_str()), (StatusCode::UNAUTHORIZED, Some("SIGN_IN_REQUIRED")));
    // Nothing was read, nothing is held, and the cooldown slot was not taken.
    assert_eq!(seen.count(), 0);
    assert!(state.exit.held().is_none());
    assert!(state.exit.not_before.lock().unwrap().is_none());
}

#[tokio::test]
async fn test_a_refresh_is_refused_in_words_without_a_snapshot_or_wallet_nock() {
    let (url, seen) = replay_rpc(Replay::default()).await;
    // No snapshot: how much NOCK the wallet holds is not known.
    let state = exit_state(None);
    let headers = signed_in(&state);
    let (status, _, body) = body_of(refresh_exit_quotes(&state, &headers, Some(&url)).await).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body, json!({ "error": "NO_SNAPSHOT", "detail": "No snapshot yet, so it is not known how much NOCK the wallet holds. Nothing was read." }));
    assert!(state.exit.not_before.lock().unwrap().is_none());

    // A snapshot with no NOCK in the wallet: nothing one swap could sell.
    let mut env = live_envelope();
    env.data.wallet_balances.retain(|b| b.token_symbol != "NOCK");
    attach_exit_preview(&mut env.data);
    let state = exit_state(Some(env));
    let headers = signed_in(&state);
    let (status, _, body) = body_of(refresh_exit_quotes(&state, &headers, Some(&url)).await).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body, json!({ "error": "NO_WALLET_NOCK", "detail": "The latest snapshot shows no NOCK in the wallet, so there is nothing one swap could sell. Nothing was read." }));
    assert!(state.exit.held().is_none());
    assert!(state.exit.not_before.lock().unwrap().is_none());
    assert_eq!(seen.count(), 0);

    // A snapshot whose NOCK row is not a plain number: the amount is unknown, and is
    // refused as unknown with its own code, never as "no NOCK".
    for amount in ["187,264.2333", "1.87e5", "", "0.12345678901234567890123"] {
        let mut env = live_envelope();
        env.data.wallet_balances.iter_mut().filter(|b| b.token_symbol == "NOCK").for_each(|b| b.amount = amount.to_string());
        attach_exit_preview(&mut env.data);
        let state = exit_state(Some(env));
        let headers = signed_in(&state);
        let (status, _, body) = body_of(refresh_exit_quotes(&state, &headers, Some(&url)).await).await;
        assert_eq!(status, StatusCode::CONFLICT, "{amount:?}");
        assert_eq!(
            body,
            json!({ "error": "WALLET_NOCK_NOT_REPORTED", "detail": "The latest snapshot's wallet NOCK is not a plain number, so how much NOCK the wallet holds is not known from it. Nothing was read." }),
            "{amount:?}"
        );
        assert!(state.exit.held().is_none() && state.exit.not_before.lock().unwrap().is_none());
    }
    assert_eq!(seen.count(), 0);

    // No RPC key: said in the body, held as the latest answer, and no cooldown is taken.
    let state = exit_state(Some(live_envelope_with_block()));
    let headers = signed_in(&state);
    let (status, _, body) = body_of(refresh_exit_quotes(&state, &headers, None).await).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!((body["status"].as_str(), body["detail"].as_str(), body["cooldown"].as_bool()), (Some("unavailable"), Some("no RPC key is configured"), Some(false)));
    assert_eq!(body["sizes"], json!([]));
    assert!(body["block_number"].is_null());
    assert!(state.exit.not_before.lock().unwrap().is_none());
}

#[tokio::test]
async fn test_a_refresh_reads_once_then_answers_the_held_read_inside_its_own_cooldown() {
    let (url, seen) = replay_rpc(Replay::default()).await;
    let state = exit_state(Some(live_envelope_with_block()));
    let headers = signed_in(&state);

    // Before any read, the memory read says so.
    let (status, h, body) = body_of(latest_exit_quotes_handler(Extension(state.clone())).await).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(h.get("cache-control").and_then(|v| v.to_str().ok()), Some("no-store"));
    assert_eq!(body["status"], "not_read");
    assert_pinned("exit_quotes_not_read.json", &body);
    assert_eq!(seen.count(), 0, "the memory read asks the chain nothing");

    // The first refresh reads: the pinned payload, served with the read's age on the
    // worker's own clock (the recorded block is from 2026-12-06, so it is old by now).
    let before = Utc::now();
    let (status, h, first) = body_of(refresh_exit_quotes(&state, &headers, Some(&url)).await).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(h.get("cache-control").and_then(|v| v.to_str().ok()), Some("no-store"));
    assert_eq!(without_age(&first), pinned_quotes());
    let quoted_at = DateTime::parse_from_rfc3339(first["quoted_at"].as_str().unwrap()).unwrap().with_timezone(&Utc);
    let age = first["age_seconds"].as_i64().expect("a served read states its age");
    assert!(((before - quoted_at).num_seconds()..=(Utc::now() - quoted_at).num_seconds()).contains(&age), "{age}");
    assert_eq!(first["cooldown"], false);
    assert_eq!(seen.count(), 26);
    assert_eq!(seen.unknown(), 0);
    assert!(!state.exit.reading.load(std::sync::atomic::Ordering::SeqCst), "no read is running once it has answered");

    // A second refresh inside the 60 s: the held read, marked, and not one more request.
    let (status, _, second) = body_of(refresh_exit_quotes(&state, &headers, Some(&url)).await).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(second["cooldown"], true);
    let mut unmarked = without_age(&second);
    unmarked["cooldown"] = json!(false);
    assert_eq!(unmarked, pinned_quotes());
    assert!(second["age_seconds"].as_i64().unwrap() >= age);
    assert_eq!(seen.count(), 26);

    // The memory read gives the held read, never marked as a cooldown answer.
    let (_, _, latest) = body_of(latest_exit_quotes_handler(Extension(state.clone())).await).await;
    assert_eq!(without_age(&latest), pinned_quotes());
    assert!(latest["age_seconds"].as_i64().unwrap() >= age);
    assert_eq!(seen.count(), 26);
    // What is held carries no age: the age is worked out each time a body is served.
    assert_eq!(state.exit.held().unwrap().age_seconds, None);
    let at = |s: &str| DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc);
    let held = state.exit.held().unwrap();
    assert_eq!(served_at(held.clone(), at("2026-12-06T14:18:20Z")).age_seconds, Some(300));
    assert_eq!(served_at(held, at("2026-12-06T14:13:19Z")).age_seconds, Some(0), "a block a moment ahead of the worker's clock is age 0");
    assert_eq!(served_at(exit_quotes_not_read(), Utc::now()).age_seconds, None, "nothing read, no age");

    // Its own slot: the tranche quotes' refresh slot was not touched, and theirs does not block this one.
    assert!(state.quote_refresh_at.lock().unwrap().is_none());
    assert!(state.exit.not_before.lock().unwrap().is_some());
    // The quotes are in memory only: the snapshot the worker serves holds none of them.
    let served = serde_json::to_string(&*state.latest_snapshot.lock().await).unwrap();
    assert!(!served.contains("usdc_out") && !served.contains("more_usdc_venue"));
}

#[tokio::test]
async fn test_a_read_that_fails_never_replaces_a_read_that_reached_a_block() {
    let (good, good_seen) = replay_rpc(Replay::default()).await;
    let state = exit_state(Some(live_envelope_with_block()));
    let headers = signed_in(&state);
    let (_, _, first) = body_of(refresh_exit_quotes(&state, &headers, Some(&good)).await).await;
    assert_eq!((first["status"].as_str(), first["block_number"].as_i64()), (Some("ok"), Some(EXIT_BLOCK)));
    assert_eq!(time_left(&state).map(|t| t.as_secs() > 50), Some(true), "a read that quoted takes the whole 60 s");

    // The wait passes; the next tap meets an endpoint that throttles every call.
    let_the_wait_pass(&state);
    let (throttled, bad_seen) = replay_rpc(Replay { throttle: vec!["0x"], ..Default::default() }).await;
    let (status, _, second) = body_of(refresh_exit_quotes(&state, &headers, Some(&throttled)).await).await;
    assert_eq!(status, StatusCode::OK);
    // The viewer who tapped is told what happened to this attempt, in words, and that
    // the figures on screen are the earlier read's.
    assert_eq!(second["status"], "unavailable");
    assert_eq!(second["cooldown"], false);
    assert!(second["block_number"].is_null() && second["sizes"].as_array().unwrap().is_empty());
    assert_eq!(
        second["detail"],
        "the wallet's NOCK balance could not be read at block 66880123, so nothing was quoted. The earlier read is still the one held."
    );
    assert_eq!(bad_seen.count(), 5, "the header and four side reads, each asked once");
    // The read that was paid for is still what the worker holds: GET latest, the MCP
    // text and the next tap inside the wait all show it.
    let held = state.exit.held().unwrap();
    assert_eq!((held.status.as_str(), held.block_number, held.sizes.len()), ("ok", Some(EXIT_BLOCK), 2));
    let (_, _, latest) = body_of(latest_exit_quotes_handler(Extension(state.clone())).await).await;
    assert_eq!(without_age(&latest), pinned_quotes());
    let data = serde_json::to_value(&live_envelope_with_block().data).unwrap();
    let text = exit_preview_mcp_text(&data, state.exit.held(), Utc::now());
    assert!(text.contains("• Quotes (ok) at block 66880123") && text.contains("Aerodrome v2 pool: 1,793.870971 USDC"), "{text}");
    // Nothing was quoted, so the viewer is not kept waiting a whole minute: ten seconds.
    assert_eq!(EXIT_RETRY_AFTER_NO_BLOCK_SECONDS, 10);
    let left = time_left(&state).expect("a wait is still set: a failing endpoint is not asked on every tap");
    assert!(left <= std::time::Duration::from_secs(10) && left > std::time::Duration::from_secs(8), "{left:?}");
    let (_, _, third) = body_of(refresh_exit_quotes(&state, &headers, Some(&throttled)).await).await;
    assert_eq!((third["cooldown"].as_bool(), third["status"].as_str(), third["block_number"].as_i64()), (Some(true), Some("ok"), Some(EXIT_BLOCK)));
    assert_eq!(bad_seen.count(), 5, "inside the wait nothing more is asked");
    assert_eq!(good_seen.count(), 26);

    // With nothing held, a failed attempt is what is held (so GET latest says why there
    // are no quotes), and a read that reaches a block replaces it.
    let state = exit_state(Some(live_envelope_with_block()));
    let headers = signed_in(&state);
    let (_, _, failed) = body_of(refresh_exit_quotes(&state, &headers, Some(&throttled)).await).await;
    assert_eq!(failed["detail"], "the wallet's NOCK balance could not be read at block 66880123, so nothing was quoted");
    let (_, _, latest) = body_of(latest_exit_quotes_handler(Extension(state.clone())).await).await;
    assert_eq!((latest["status"].as_str(), latest["detail"].as_str()), (Some("unavailable"), failed["detail"].as_str()));
    assert!(latest["age_seconds"].is_null());
    let_the_wait_pass(&state);
    let (_, _, read) = body_of(refresh_exit_quotes(&state, &headers, Some(&good)).await).await;
    assert_eq!(without_age(&read), pinned_quotes());
    assert_eq!(state.exit.held().unwrap().block_number, Some(EXIT_BLOCK));

    // The rule itself.
    let exit = ExitState::default();
    let good: ExitQuotes = serde_json::from_value(pinned_quotes()).unwrap();
    let failed = exit_quotes_unavailable("the latest block could not be read, so nothing was quoted", None);
    assert!(exit.hold(&failed), "with nothing held, the failed attempt is held");
    assert!(exit.hold(&failed));
    assert!(exit.hold(&good));
    assert!(!exit.hold(&failed), "a read with a block is not replaced by an attempt without one");
    assert_eq!(exit.held().unwrap().block_number, Some(EXIT_BLOCK));
    let mut newer = good.clone();
    newer.block_number = Some(EXIT_BLOCK + 1);
    assert!(exit.hold(&newer));
    assert_eq!(exit.held().unwrap().block_number, Some(EXIT_BLOCK + 1));
}

#[tokio::test]
async fn test_a_viewer_who_goes_away_mid_read_does_not_cancel_the_read() {
    // The header answers after 300 ms. The request is dropped after 50 ms, as when a
    // phone sleeps, the page reloads or a proxy closes the request.
    let (url, seen) = replay_rpc(Replay { header_delay: std::time::Duration::from_millis(300), ..Default::default() }).await;
    let state = exit_state(Some(live_envelope_with_block()));
    let headers = signed_in(&state);
    let gone = tokio::time::timeout(std::time::Duration::from_millis(50), refresh_exit_quotes(&state, &headers, Some(&url))).await;
    assert!(gone.is_err(), "the handler was dropped before the read answered");
    assert!(state.exit.held().is_none());
    assert!(state.exit.reading.load(std::sync::atomic::Ordering::SeqCst), "the read is still running in its own task");

    // A tap while it runs is told the truth: one is under way and nothing is held yet.
    let (status, _, during) = body_of(refresh_exit_quotes(&state, &headers, Some(&url)).await).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!((during["status"].as_str(), during["cooldown"].as_bool()), (Some("not_read"), Some(true)));
    assert_eq!(during["detail"].as_str(), Some(xt::EXIT_READ_UNDER_WAY_DETAIL));
    assert_eq!(during["detail"], "A read of the exit quotes was started moments ago and has not answered yet. Nothing is held to show.");

    // The read finishes by itself and is held: its requests bought something.
    for _ in 0..100 {
        if state.exit.held().is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let held = state.exit.held().expect("the read finished after its viewer left");
    assert_eq!((held.status.as_str(), held.block_number), ("ok", Some(EXIT_BLOCK)));
    assert_eq!(seen.count(), 26, "one read, and the second tap asked the chain nothing");
    assert!(!state.exit.reading.load(std::sync::atomic::Ordering::SeqCst));
    let (_, _, latest) = body_of(latest_exit_quotes_handler(Extension(state.clone())).await).await;
    assert_eq!(without_age(&latest), pinned_quotes());
    // And the tap after that, still inside the wait, gets the read, not "under way".
    let (_, _, after) = body_of(refresh_exit_quotes(&state, &headers, Some(&url)).await).await;
    assert_eq!((after["status"].as_str(), after["cooldown"].as_bool(), after["block_number"].as_i64()), (Some("ok"), Some(true), Some(EXIT_BLOCK)));
}

#[tokio::test]
async fn test_a_read_that_outlasts_its_limit_is_abandoned_and_says_so() {
    // The header alone takes longer than the whole read is allowed.
    let (url, seen) = replay_rpc(Replay { header_delay: std::time::Duration::from_secs(2), ..Default::default() }).await;
    let state = exit_state(Some(live_envelope_with_block()));
    let headers = signed_in(&state);
    let budgets = ExitBudgets { block_read: std::time::Duration::from_secs(3), whole_read: std::time::Duration::from_millis(250), ..quick_budgets() };
    let (status, _, body) = body_of(refresh_exit_quotes_within(&state, &headers, Some(&url), budgets).await).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!((body["status"].as_str(), body["cooldown"].as_bool()), (Some("unavailable"), Some(false)));
    assert_eq!(body["detail"], "the read took longer than 250 ms and was abandoned");
    assert!(body["block_number"].is_null() && body["age_seconds"].is_null());
    assert_eq!(seen.count(), 1);
    // No read is running any more, and the next tap is told what happened, not that a
    // read "has not answered yet".
    assert!(!state.exit.reading.load(std::sync::atomic::Ordering::SeqCst));
    let (_, _, next) = body_of(refresh_exit_quotes_within(&state, &headers, Some(&url), budgets).await).await;
    assert_eq!((next["status"].as_str(), next["cooldown"].as_bool()), (Some("unavailable"), Some(true)));
    assert_eq!(next["detail"], "the read took longer than 250 ms and was abandoned");
    assert_eq!(seen.count(), 1);
    // An abandoned read may have sent all its requests: the whole wait stands.
    assert_eq!(time_left(&state).map(|t| t.as_secs() > 50), Some(true));
    // The deployed limit is said in seconds.
    assert_eq!(ExitBudgets::default().whole_read, std::time::Duration::from_secs(EXIT_READ_TIMEOUT_SECONDS));
    assert!(include_str!("exit_quotes.rs").contains("\"the read took longer than {} and was abandoned\""));
}

#[tokio::test]
async fn test_a_read_task_that_stops_is_said_in_words_and_is_no_longer_called_running() {
    // The read's own task ends in a panic. The viewer is answered in words, nothing is
    // left saying a read is running, and a read held from before is still held.
    let state = exit_state(Some(live_envelope_with_block()));
    let good: ExitQuotes = serde_json::from_value(pinned_quotes()).unwrap();
    for held_before in [None, Some(good.clone())] {
        *state.exit.quotes.lock().unwrap() = held_before.clone();
        state.exit.reading.store(true, std::sync::atomic::Ordering::SeqCst);
        let task = {
            let state = state.clone();
            tokio::spawn(async move {
                let _done = ReadingDone(state.clone());
                if state.exit.reading.load(std::sync::atomic::Ordering::SeqCst) {
                    panic!("a read task stops (this panic is the test's)");
                }
                exit_quotes_not_read()
            })
        };
        let joined = task.await;
        assert!(joined.is_err());
        assert!(!state.exit.reading.load(std::sync::atomic::Ordering::SeqCst), "the flag is cleared however the task ends");
        let told = read_task_outcome(&state, joined, Some("2026-12-06T13:48:27+00:00".to_string()));
        assert_eq!(told.status, "unavailable");
        assert!(told.block_number.is_none() && told.sizes.is_empty());
        match held_before {
            None => {
                assert_eq!(told.detail.as_deref(), Some("the read stopped before it answered, so nothing was quoted"));
                assert_eq!(state.exit.held().unwrap().detail, told.detail);
            }
            Some(_) => {
                assert_eq!(told.detail.as_deref(), Some("the read stopped before it answered, so nothing was quoted. The earlier read is still the one held."));
                assert_eq!(state.exit.held().unwrap().block_number, Some(EXIT_BLOCK));
            }
        }
    }
    // A task that ends with an answer: the answer, as it is.
    let done = tokio::spawn(async move { good }).await;
    assert_eq!(read_task_outcome(&state, done, None).block_number, Some(EXIT_BLOCK));
    // The handler holds no other way to answer for a stopped task.
    let src = include_str!("exit_quotes.rs");
    assert_eq!(src.matches("no_store(read_task_outcome(state, read.await, generated_at))").count(), 1);
}

#[tokio::test]
async fn test_an_answer_that_is_not_hex_is_not_read_and_stops_nothing() {
    // A getSlot0 answer with a two-byte character in it: 30 zeros, 'é', then zeros. It
    // is 64 characters and 65 bytes, and slicing it by byte panicked, in release builds too.
    let hostile = format!("0x{}é{}", "0".repeat(30), "0".repeat(33 + 3 * 64));
    assert_eq!(mid_from_slot0(&hostile), None);
    assert!(U256::from_hex_be(&format!("{}é{}", "0".repeat(30), "0".repeat(33))).is_err());
    assert!(U256::from_hex_be("é").is_err());
    for word in ["é", "0é", "ééé", &format!("{}é", "f".repeat(63)), &format!("é{}", "0".repeat(63)), &format!("{}\u{1F600}{}", "0".repeat(31), "0".repeat(30))] {
        assert_eq!(mid_from_slot0(word), None, "{word}");
        assert_eq!(mid_from_slot0(&format!("0x{word}{}", "0".repeat(192))), None, "{word}");
        assert!(U256::from_hex_be(word).is_err(), "{word}");
        assert_eq!(decode_small_word(word), None);
        assert_eq!(pool_exhausted(word), None);
    }
    // Hex that is too long or not hex is an error as before; real words still parse.
    assert!(U256::from_hex_be(&"f".repeat(65)).is_err());
    assert!(U256::from_hex_be("xyz").is_err());
    assert_eq!(U256::from_hex_be("0x10").unwrap(), U256(0, 16));

    // Through the endpoint: the read answers in words (no mid), nothing panics, and the
    // read is held.
    let (url, _) = replay_rpc(Replay { answer_with: vec![(V4_STATE_VIEW_GET_SLOT0, hostile)], ..Default::default() }).await;
    let state = exit_state(Some(live_envelope_with_block()));
    let headers = signed_in(&state);
    let (status, _, body) = body_of(refresh_exit_quotes(&state, &headers, Some(&url)).await).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "partial");
    assert_eq!(body["detail"], "the mid of the reference pool was not read, so no figure is given against it");
    assert!(body["reference"].is_null());
    assert_eq!(state.exit.held().unwrap().block_number, Some(EXIT_BLOCK));

    // Offsets and lengths an answer supplies are never multiplied past the end: a quoter
    // answer whose array offset is enormous is "not understood", in debug builds as in
    // release ones (where the multiplication used to wrap and read word 0 as the array).
    let huge_offset = format!("{}{}{}", abi_word(5), abi_word(u128::MAX - 31), abi_word(0));
    assert_eq!(pool_exhausted(&huge_offset), None);
    let wraps_to_zero = format!("{}{}{}", abi_word(5), abi_word(1u128 << 63), abi_word(0));
    assert_eq!(pool_exhausted(&wraps_to_zero), None);
    for id in ["aero-basic-direct", "aero-cl50-weth", "aero-cl100-weth", "aero-usdt-weth", "uniswap-v3-weth"] {
        assert_eq!(exit_outcome(&route(id), Ok(huge_offset.clone())), ExitOutcome::Unavailable("the quoter's answer was not understood".to_string()), "{id}");
        assert_eq!(exit_outcome(&route(id), Ok(wraps_to_zero.clone())), ExitOutcome::Unavailable("the quoter's answer was not understood".to_string()), "{id}");
    }
    // A well-formed answer still reads as before: one array entry, a price inside the bounds.
    let fine = format!("{}{}{}{}", abi_word(5), abi_word(0x40), abi_word(1), abi_word(1u128 << 96));
    assert_eq!(pool_exhausted(&fine), Some(false));
}

#[test]
fn test_the_exit_cooldown_is_sixty_seconds_and_its_own_slot() {
    assert_eq!(EXIT_REFRESH_COOLDOWN_SECONDS, 60);
    let mut slot = None;
    let t0 = std::time::Instant::now();
    let secs = std::time::Duration::from_secs;
    assert_eq!(claim_exit_refresh(&mut slot, t0), None, "the first read may start");
    assert_eq!(claim_exit_refresh(&mut slot, t0 + secs(1)), Some(secs(59)));
    assert_eq!(claim_exit_refresh(&mut slot, t0 + secs(59)), Some(secs(1)));
    // A refused claim does not move the window.
    assert_eq!(claim_exit_refresh(&mut slot, t0 + secs(60)), None);
    assert_eq!(claim_exit_refresh(&mut slot, t0 + secs(61)), Some(secs(59)));
    // The tranche quotes' slot is another mutex: taking it changes nothing here.
    let other = std::sync::Mutex::new(None);
    assert!(claim_quote_refresh(&other, t0 + secs(200)).is_none());
    assert_eq!(claim_exit_refresh(&mut slot, t0 + secs(200)), None);
    // One whole read fits inside its 30 s limit with every step at its own limit: the
    // header, the side reads (a call's attempts share its budget), the quotes six at a
    // time, the fees.
    let b = ExitBudgets::default();
    assert_eq!(EXIT_READ_TIMEOUT_SECONDS, 30);
    assert_eq!(b.whole_read, secs(30));
    assert_eq!(EXIT_QUOTES_AT_ONCE, 6);
    assert_eq!(exit_route_table().len(), EXIT_ROUTE_COUNT, "the budget is worked out for this many routes");
    assert_eq!(EXIT_MAX_SIZES, 2);
    let rounds = (EXIT_ROUTE_COUNT * EXIT_MAX_SIZES).div_ceil(EXIT_QUOTES_AT_ONCE) as u32;
    assert_eq!(rounds, 3);
    let worst = b.block_read + b.side_request + b.quote_request * rounds + b.fees;
    assert_eq!(worst, secs(20));
    assert!(worst < b.whole_read, "{worst:?}");
}

#[tokio::test]
async fn test_the_routes_take_no_amount_and_sit_behind_the_cross_site_guard() {
    use axum::http::Method;
    // Neither path is an operator write: a refresh changes nothing a snapshot says.
    assert!(!is_operator_write(&Method::POST, "/v1/exit/quotes/refresh"));
    assert!(!is_operator_write(&Method::GET, "/v1/exit/quotes/latest"));
    assert!(!is_operator_write(&Method::POST, "/v1/exit/quotes/latest"));

    // The handlers extract the state and the headers, and nothing a caller could put an
    // amount in: no body, no query, no path parameter.
    let src = include_str!("exit_quotes.rs");
    for name in [
        "pub(crate) async fn refresh_exit_quotes_handler(",
        "pub(crate) async fn refresh_exit_quotes(",
        "pub(crate) async fn refresh_exit_quotes_within(",
        "pub(crate) async fn latest_exit_quotes_handler(",
    ] {
        let at = src.find(name).unwrap_or_else(|| panic!("{name}"));
        let signature = &src[at..at + src[at..].find('{').unwrap()];
        for extractor in ["Json(", "Query(", "Path(", "Bytes", "String", "Form(", "body"] {
            assert!(!signature.contains(extractor), "{name} takes {extractor}");
        }
    }

    // Through the worker's own router.
    let state = exit_state(Some(live_envelope_with_block()));
    let headers = signed_in(&state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let served = state.clone();
    tokio::spawn(async move { axum::serve(listener, api_router(served)).await.unwrap() });
    let client = Client::new();
    let auth = headers.get(axum::http::header::AUTHORIZATION).unwrap().to_str().unwrap().to_string();
    let refresh = format!("http://{addr}/v1/exit/quotes/refresh");

    // Without a session: 401.
    let r = client.post(&refresh).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 401);
    assert_eq!(r.json::<serde_json::Value>().await.unwrap()["error"], "SIGN_IN_REQUIRED");
    // A cross-site page with a real session: refused before the handler runs.
    let r = client.post(&refresh).header("authorization", &auth).header("sec-fetch-site", "cross-site").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 403);
    assert_eq!(r.json::<serde_json::Value>().await.unwrap()["error"], "CROSS_SITE_REFUSED");
    let r = client.post(&refresh).header("authorization", &auth).header("origin", "https://elsewhere.example").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 403);
    assert!(state.exit.held().is_none());

    // Signed in, on a worker with no RPC key: the answer says so. A body and a query
    // that name amounts change nothing: the answer is the same without them.
    let plain = client.post(&refresh).header("authorization", &auth).send().await.unwrap();
    assert_eq!(plain.status().as_u16(), 200);
    assert_eq!(plain.headers().get("cache-control").and_then(|v| v.to_str().ok()), Some("no-store"));
    let plain = plain.json::<serde_json::Value>().await.unwrap();
    assert_eq!((plain["status"].as_str(), plain["detail"].as_str()), (Some("unavailable"), Some("no RPC key is configured")));
    let with_amounts = client
        .post(format!("{refresh}?amount=5&nock_in=5&size=half"))
        .header("authorization", &auth)
        .json(&json!({ "amount": "5", "nock_in": "5", "sizes": [{ "id": "typed", "nock": "5" }], "min_out": "1" }))
        .send()
        .await
        .unwrap();
    assert_eq!(with_amounts.status().as_u16(), 200);
    assert_eq!(with_amounts.json::<serde_json::Value>().await.unwrap(), plain);

    // GET latest: the held answer, from memory, never cached; a GET is never refused as cross-site.
    let r = client.get(format!("http://{addr}/v1/exit/quotes/latest")).header("sec-fetch-site", "cross-site").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 200);
    assert_eq!(r.headers().get("cache-control").and_then(|v| v.to_str().ok()), Some("no-store"));
    assert_eq!(r.json::<serde_json::Value>().await.unwrap(), plain);
    // A refresh is not a GET.
    assert_eq!(client.get(&refresh).send().await.unwrap().status().as_u16(), 405);
}

// ---------------- MCP ----------------

fn at(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}

/// The tool's text for the live block and the pinned read, five and fourteen minutes
/// after the read, and before any read.
fn mcp_cases() -> serde_json::Value {
    let data = serde_json::to_value(&live_envelope_with_block().data).unwrap();
    let held: ExitQuotes = serde_json::from_value(pinned_quotes()).unwrap();
    let case = |held: Option<ExitQuotes>, now: &str| json!({ "now": now, "text": exit_preview_mcp_text(&data, held, at(now)) });
    json!({
        "fresh": case(Some(held.clone()), "2026-12-06T14:18:20Z"),
        "stale": case(Some(held), "2026-12-06T14:27:30Z"),
        "not_read": case(None, "2026-12-06T14:18:20Z"),
    })
}

#[test]
fn test_the_exit_preview_tool_prints_the_block_and_the_held_quotes_with_their_age() {
    let cases = mcp_cases();
    // The stdio binary's test reads this file and must print the same from the same inputs.
    assert_pinned("golden_exit_preview_text.json", &cases);
    let fresh = cases["fresh"]["text"].as_str().unwrap();
    assert!(fresh.starts_with("🚪 Exit Preview (read-only; a preview, not a plan)\n"));
    assert!(fresh.contains(&format!("• {}\n", xt::EXIT_STATEMENT)));
    assert!(fresh.contains("• In the wallet: 187,264.2333 NOCK of 195,449 NOCK held. One swap sells only what is in the wallet.\n"));
    assert!(fresh.contains("   – WETH/NOCK bet #6543553 (Aero CL): 631.6231 NOCK with WETH, staked in a gauge"));
    assert!(fresh.contains("• Floor: Your floor is 100,000 NOCK"));
    assert!(fresh.contains("• Cost: Recorded cost covers 90,086.79 of the "));
    assert!(fresh.contains("• Amounts a read would quote: 187,264.2333 NOCK (the wallet's NOCK); 95,449 NOCK (the NOCK above your floor).\n"));
    // The age is said whenever quotes are shown, fresh or old.
    assert!(fresh.contains("• Quotes (ok) at block 66880123 (2026-12-06T14:13:20+00:00), read 5 minutes ago:\n"));
    // Three places. Aero is what the Aero app's quoter answers, and its link sits beside
    // that figure; the v2 pool is its own place with no link.
    assert!(fresh.contains("     Aero: 452.036896 USDC at $0.00241390 per NOCK (74.46% under the mid) via NOCK → USDC [aero-basic-direct] [drained: the price for this amount is more than 50% under the mid]\n"));
    assert!(fresh.contains("     Aerodrome v2 pool: 1,793.870971 USDC at $0.00957936 per NOCK (1.36% above the mid) via NOCK → USDC [aerodrome-v2-direct]\n"));
    assert!(!fresh.contains("Aero: 1,793.870971"), "the pool's figure is never printed under the Aero app's name");
    assert!(fresh.contains("     Uniswap: 1,691.683056 USDC at $0.00903367 per NOCK (4.41% under the mid) via NOCK → USDC [uniswap-v4-direct]\n"));
    assert!(fresh.contains("        also read: NOCK → WETH → USDC [aero-cl50-weth]: 295.447292 USDC (drained: the larger amount returns almost the same USDC as the smaller one, so the pool has little left to give)\n"));
    assert!(fresh.contains("        also read: NOCK → WETH → USDC [uniswap-v3-weth]: unavailable (a pool on this route ran out of liquidity before the whole amount was swapped)\n"));
    assert!(fresh.contains("     Aerodrome v2 pool returns more USDC by 6.04% ($102.19) for 187,264.2333 NOCK at block 66880123: 1,793.870971 USDC against 1,691.683056 on Uniswap and 452.036896 on Aero.\n"));
    assert!(fresh.contains("     Aerodrome v2 pool returns more USDC by 4.22% ($37.12) for 95,449 NOCK at block 66880123: 916.846548 USDC against 879.723192 on Uniswap and 364.249885 on Aero.\n"));
    assert!(fresh.contains("        swap page: https://app.aero.xyz/swap (enter 187264.2332922150918107 NOCK → USDC yourself; nothing is prefilled).\n        also read: NOCK → WETH → USDC [aero-cl50-weth]"));
    // The pool's line: no page, and the reason, at both amounts.
    assert_eq!(fresh.matches(&format!("        swap page: none. {}\n", xt::EXIT_NO_LINK_NOTE_V2_POOL)).count(), 2);
    assert_eq!(fresh.matches("https://app.aero.xyz/swap").count(), 2);
    assert_eq!(fresh.matches("https://app.uniswap.org/swap").count(), 2);
    // The line under the Aero link is an Aero route, and the line above the pool's
    // "none" is the pool: a link never sits under a figure its app did not quote.
    for (i, line) in fresh.lines().enumerate() {
        if line.contains("https://app.aero.xyz/swap") {
            let place = fresh.lines().take(i).filter(|l| l.starts_with("     ") && !l.starts_with("      ")).last().unwrap();
            assert!(place.starts_with("     Aero: ") && place.contains("[aero-basic-direct]"), "{place}");
        }
    }
    // The amount is worded as the block words it: 187,264.2333, in every line.
    assert!(!fresh.contains("187,264.2332"));
    assert!(fresh.contains("        swap page: https://app.uniswap.org/swap (enter 95449 NOCK → USDC yourself; nothing is prefilled).\n"));
    assert!(fresh.contains("   Holder rank: not read (no keyless source of the NOCK holder list on Base answered on 2026-12-06; rank is not shown).\n"));
    assert!(fresh.contains(xt::EXIT_CAVEAT));
    assert!(fresh.ends_with("• This tool never reads the chain: exit quotes are read only on a signed-in viewer's tap on the dashboard."));
    assert_eq!(fresh.matches("minutes ago").count(), 1);
    assert!(!fresh.contains("withheld"));

    // Fourteen minutes on: the age is said and the swap links are withheld.
    let stale = cases["stale"]["text"].as_str().unwrap();
    assert!(stale.contains("• Quotes (ok) at block 66880123 (2026-12-06T14:13:20+00:00), read 14 minutes ago; the swap links are withheld from a read this old:\n"));
    assert!(!stale.contains("https://app.aero.xyz/swap") && !stale.contains("https://app.uniswap.org/swap"));
    assert_eq!(stale.matches("swap page: withheld (the read is more than 10 minutes old).").count(), 4);
    // The pool had no link to withhold; its line says the same as when the read was fresh.
    assert_eq!(stale.matches(&format!("        swap page: none. {}\n", xt::EXIT_NO_LINK_NOTE_V2_POOL)).count(), 2);
    // The figures are still shown: they are a read of that block.
    assert!(stale.contains("Aerodrome v2 pool: 1,793.870971 USDC") && stale.contains("Uniswap: 1,691.683056 USDC"));
    // The two texts differ in the header line and the four link lines, and in nothing else.
    let differing = fresh.lines().zip(stale.lines()).filter(|(a, b)| a != b).count();
    assert_eq!((fresh.lines().count() == stale.lines().count(), differing), (true, 5));

    // Before any read.
    let none = cases["not_read"]["text"].as_str().unwrap();
    assert!(none.contains(&format!("• Quotes: not read. {}\n", xt::EXIT_NOT_READ_DETAIL)));
    assert!(!none.contains("USDC at $"));

    // A snapshot stored before 2.16.0 has no block: said, not invented.
    let old = xt::exit_preview_text(&serde_json::to_value(&live_envelope().data).unwrap(), None, at("2026-12-06T14:18:20Z"));
    assert!(old.contains("• Where the NOCK is: not reported (the snapshot predates 2.16.0).\n"));
    assert!(old.contains("• Quotes: the worker's held quotes could not be had. This tool never reads the chain.\n"));
}

#[tokio::test]
async fn test_get_exit_preview_is_on_both_transports_and_never_reads_the_chain() {
    let state = exit_state(Some(live_envelope_with_block()));
    let call = |payload: serde_json::Value| {
        let state = state.clone();
        async move {
            let resp = mcp_http_handler(Extension(state), HeaderMap::new(), Json(payload)).await.into_response();
            body_of(resp).await.2
        }
    };
    // Listed, with one definition for both transports.
    let listed = call(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).await;
    let tools = listed["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.iter().filter(|t| t["name"] == "get_exit_preview").count(), 1);
    assert_eq!(tools.last().unwrap(), &xt::exit_preview_tool());
    let tool = xt::exit_preview_tool();
    assert_eq!(tool["inputSchema"], json!({ "type": "object", "properties": {}, "required": [] }), "the tool takes no argument: no amount can be handed to it");
    assert!(tool["description"].as_str().unwrap().contains("This tool never reads the chain"));
    for src in [include_str!("mcp_http.rs"), include_str!("bin/mcp.rs")] {
        assert_eq!(src.matches("exit_text::exit_preview_tool()").count(), 1);
    }

    // Called before any read: the block, and "not read".
    let answer = call(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "get_exit_preview" } })).await;
    let text = answer["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("• In the wallet: 187,264.2333 NOCK of 195,449 NOCK held."));
    assert!(text.contains("• Quotes: not read."));
    assert!(text.contains("\nSnapshot generated "), "{text}");
    // Calling the tool read nothing and took no refresh slot: it cannot start a read.
    assert!(state.exit.held().is_none());
    assert!(state.exit.not_before.lock().unwrap().is_none());

    // With a read held (a signed-in viewer's), the tool prints it with its age.
    *state.exit.quotes.lock().unwrap() = Some(serde_json::from_value(pinned_quotes()).unwrap());
    let answer = call(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "get_exit_preview", "arguments": { "amount": "5", "refresh": true } } })).await;
    let text = answer["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("• Quotes (ok) at block 66880123"));
    assert!(text.contains("Aerodrome v2 pool: 1,793.870971 USDC") && !text.contains("Aero: 1,793.870971"));
    // The read is of 2026-12-06T14:13:20Z; whenever this runs it is old, and says so.
    assert!(text.contains("; the swap links are withheld from a read this old:\n"), "{text}");
    assert!(!text.contains("https://app."));
    assert!(state.exit.not_before.lock().unwrap().is_none(), "arguments are ignored; no read was started");

    // In the source of each transport, the tool's branch names no read path.
    let http = include_str!("mcp_http.rs");
    let at = http.find("\"get_exit_preview\" =>").expect("the HTTP transport serves the tool");
    let branch = &http[at..at + http[at..].find('\n').unwrap()];
    assert!(branch.contains("exit_preview_mcp_text(&data_val, state.exit.held(), now)"));
    assert!(!branch.contains(".await") && !branch.contains("http_client"));
    for needle in ["fetch_exit_quotes", "refresh_exit_quotes", "/v1/exit/quotes/refresh"] {
        assert!(!http.contains(needle), "mcp_http.rs: {needle}");
        assert!(!include_str!("bin/mcp.rs").contains(needle), "bin/mcp.rs: {needle}");
        assert!(!include_str!("exit_text.rs").contains(needle), "exit_text.rs: {needle}");
    }
    let mcp_text_fn: fn(&serde_json::Value, Option<ExitQuotes>, DateTime<Utc>) -> String = exit_preview_mcp_text;
    let _ = mcp_text_fn;
}

// ---------------- Wording ----------------

/// Every text the exit preview can put in front of a person, from the worker.
fn every_exit_text() -> Vec<String> {
    let mut out: Vec<String> = [
        xt::EXIT_STATEMENT,
        xt::EXIT_CAVEAT,
        xt::EXIT_HOLDER_RANK_REASON,
        xt::EXIT_NOT_READ_DETAIL,
        xt::EXIT_READ_UNDER_WAY_DETAIL,
        xt::EXIT_NO_LINK_NOTE_V2_POOL,
        xt::EXIT_PLACE_V2_POOL,
        xt::EXIT_WALLET_NOCK_UNKNOWN_DETAIL,
        xt::EXIT_WALLET_NOCK_UNKNOWN,
        xt::EXIT_EARLIER_READ_KEPT,
        xt::EXIT_REFERENCE_LABEL,
        xt::EXIT_DEPTH_LABEL,
        xt::EXIT_DRAINED_SAME_USDC,
        xt::EXIT_DRAINED_UNDER_MID,
        xt::EXIT_NO_SNAPSHOT_DETAIL,
        xt::EXIT_NO_WALLET_NOCK_DETAIL,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    out.push(xt::exit_preview_tool().to_string());
    // The snapshot block in each of its shapes, and its event.
    let mut variants = vec![live_envelope().data];
    for floor in ["0", "200000", "1000"] {
        let mut d = live_envelope().data;
        d.derived_metrics.global_status.nock_floor_target = floor.to_string();
        variants.push(d);
    }
    let mut d = live_envelope().data;
    d.wallet_balances.retain(|b| b.token_symbol != "NOCK");
    d.derived_metrics.cost_basis = None;
    variants.push(d);
    for mut d in variants {
        attach_exit_preview(&mut d);
        out.push(d.derived_metrics.exit_preview.clone().unwrap().to_string());
        out.push(exit_preview_event(&d).unwrap().to_string());
        out.push(xt::exit_preview_text(&serde_json::to_value(&d).unwrap(), None, Utc::now()));
    }
    // The quotes: the pinned read, the answers without a read, and every reason a route can give.
    out.push(pinned_quotes().to_string());
    out.push(serde_json::to_string(&exit_quotes_not_read()).unwrap());
    out.push(serde_json::to_string(&exit_quotes_unavailable("the latest block could not be read, so nothing was quoted", None)).unwrap());
    for why in [
        "the read stopped before it answered, so nothing was quoted",
        "the read took longer than 30 seconds and was abandoned",
        "no RPC key is configured",
        "no tracked wallet is configured",
        "the wallet's NOCK balance could not be read at block 66880123, so nothing was quoted. The earlier read is still the one held.",
    ] {
        out.push(why.to_string());
    }
    out.push(read_json(&format!("exit_quotes_partial_block_{EXIT_BLOCK}.json")).to_string());
    out.push(read_json("exit_preview_event.json").to_string());
    for r in exit_route_table() {
        for answer in [
            Ok(abi_word(0)),
            Ok(String::new()),
            Ok(abi_word(5)),
            Err(QuoteCallFailure::Reverted(Some("IP".to_string()))),
            Err(QuoteCallFailure::Reverted(None)),
            Err(QuoteCallFailure::NoAnswer("the quote request timed out".to_string())),
        ] {
            if let ExitOutcome::Unavailable(why) = exit_outcome(&r, answer) {
                out.push(why);
            }
        }
    }
    let p = |name: &str, usdc: u128| (name.to_string(), usdc);
    for places in [vec![], vec![p("Aero", 5)], vec![p("Aero", 5), p("Uniswap", 5)], vec![p("Aero", 5_000_000), p("Uniswap", 4_000_000)], vec![p("Aero", 5), p("Uniswap", 5), p("Third", 4)]] {
        out.push(xt::compare_places(&places, "1000", Some(1)).3);
    }
    for age in [0, 601, 86_400] {
        out.extend(xt::stale_note(age));
    }
    for v in [None, Some("-4.41"), Some("1.36"), Some("0.00")] {
        out.push(xt::vs_mid_words(v));
    }
    out.push(xt::basis_text(Some("1"), Some("2"), Some("3.00"), Some("1"), ""));
    out.push(xt::basis_text(Some("2"), Some("2"), Some("3.00"), None, ""));
    out.push(xt::basis_text(None, None, None, None, "cost_basis.opening is not set"));
    // The MCP text, fresh, old and before a read.
    let cases = mcp_cases();
    for case in ["fresh", "stale", "not_read"] {
        out.push(cases[case]["text"].as_str().unwrap().to_string());
    }
    out
}

#[test]
fn test_no_exit_text_tells_anyone_what_to_do() {
    // The wording law (OPERATOR_GUIDANCE.md): the preview states measurements. These
    // words do not appear in any text of the feature, in any letter case.
    let texts = every_exit_text();
    assert!(texts.len() > 60);
    for text in &texts {
        let lower = text.to_lowercase();
        for word in ["recommend", "should", "best", "must", "sell now"] {
            assert!(!lower.contains(word), "{word:?} in: {text}");
        }
    }
    // The same for every string literal and comment-free line of the two source files'
    // user-facing constants: the whole of exit_text.rs outside its comments.
    for (name, src) in [("exit_text.rs", include_str!("exit_text.rs")), ("exit_quotes.rs", include_str!("exit_quotes.rs"))] {
        for (n, line) in src.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            // Names the buy side gave its own functions are code, not text: they are
            // cut out before the line is searched.
            let lower = line.to_lowercase().replace("best_route_index", "").replace("read_best_route_fees", "");
            for word in ["recommend", "should", "best", "must", "sell now"] {
                assert!(!lower.contains(word), "{word:?} in {name}:{}: {line}", n + 1);
            }
        }
    }
    // What the preview also never prints: a result against cost, a minimum-out, a
    // tolerance, a fraction of the stack, a buy-back, a rank.
    for text in &texts {
        let lower = text.to_lowercase();
        for phrase in ["slippage", "minimum out", "min_out", "buy back", "buy-back", "half of", "a quarter of", "you would gain", "you would lose", "little impact", "no impact", "rank is about", "ranked"] {
            assert!(!lower.contains(phrase), "{phrase:?} in: {text}");
        }
    }
    // What it does say, wherever quotes are shown.
    assert!(xt::EXIT_CAVEAT.contains("it is not advice to sell"));
    assert!(xt::EXIT_STATEMENT.contains("a preview, not a plan"));
}

// ---------------- The contract's version and its documents ----------------

#[test]
fn test_the_exit_preview_is_in_2_16_0_and_in_the_specs() {
    // Built as 2.13.0 on its branch; it ships in 2.16.0 with the bet field (#196), after
    // #198's 2.15.0.
    // #228 moved it to 2.18.0: the plan's NOCK target and dip rule; #204 to 2.17.0: the reserve event's note; #193 to 2.16.1.
    assert_eq!(SNAPSHOT_SPEC_VERSION, "2.18.0");
    let snapshot_spec = include_str!("../../specs/core/snapshot.yaml");
    assert!(snapshot_spec.contains("  version: 2.18.0"));
    assert!(snapshot_spec.contains("2.16.0, the exit preview"));
    for field in [
        "exit_preview:",
        "ExitPreview:",
        "wallet_nock:",
        "nock_after_wallet_sale:",
        "covered_nock:",
        "staked_in_gauge:",
        "no_wallet_nock",
        "enum: [ok, no_wallet_nock, wallet_nock_unknown]",
        "rounded DOWN to a whole NOCK",
        "floor_crossing | exit_preview",
    ] {
        assert!(snapshot_spec.contains(field), "snapshot.yaml documents {field}");
    }
    let api_spec = include_str!("../../specs/core/api.yaml");
    for field in [
        "  /exit/quotes/refresh:",
        "  /exit/quotes/latest:",
        "ExitQuotes:",
        "more_usdc_venue:",
        "NO_WALLET_NOCK",
        "WALLET_NOCK_NOT_REPORTED",
        "vs_mid_pct:",
        "swap_url_note:",
        "holder_rank:",
        "age_seconds:",
        "enum: [Aero, Uniswap, Aerodrome v2 pool]",
        "The earlier read is",
    ] {
        assert!(api_spec.contains(field), "api.yaml documents {field}");
    }
    // The spec's venue list is the worker's, and the counts it states are the code's.
    assert_eq!(EXIT_PLACES, ["Aero", "Uniswap", "Aerodrome v2 pool"]);
    assert!(api_spec.contains("26 in the recorded read, 29 at most"));
    assert!(api_spec.contains("No read can send more than 75 requests"));
    assert_eq!(3 + 4 * 3 + EXIT_ROUTE_COUNT * EXIT_MAX_SIZES * 3 + 6, 75);
    assert!(api_spec.contains("may start 10 seconds later instead of\n        60"));
    assert_eq!((EXIT_RETRY_AFTER_NO_BLOCK_SECONDS, EXIT_REFRESH_COOLDOWN_SECONDS, EXIT_QUOTES_AT_ONCE), (10, 60, 6));
    // The block is one of the keys left out of the state hash.
    let mut v = json!({ "derived_metrics": { "exit_preview": { "status": "ok" }, "kept": 1 } });
    strip_volatile_time_fields(&mut v);
    assert_eq!(v, json!({ "derived_metrics": { "kept": 1 } }));
    // The on-chain document states what was verified and what was not.
    let onchain = include_str!("../../ONCHAIN_INTEGRATION.md");
    for needle in [AERODROME_V2_USDC_NOCK, "0xf140a35a", UNISWAP_V4_USDC_NOCK_15PCT_ID, "66880123"] {
        assert!(onchain.contains(needle), "ONCHAIN_INTEGRATION.md states {needle}");
    }
}
