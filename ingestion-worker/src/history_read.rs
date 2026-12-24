//! The transaction inventory's read of the chain (#56) and its three routes.
//!
//! A signed-in viewer's tap (`POST /v1/history/backfill`) starts one bounded read in its
//! own task. It is never part of an ingestion cycle. One read, at one finalized block:
//!
//! 1. Years in order: the configured first year up to the current one, then back to the
//!    chain's first block. A year is UTC; its first block is found by bisection, because
//!    Base's block time has changed.
//! 2. In a year, ten queries of the node's transfer index (two directions, five
//!    categories), each with its own cursor, then receipts and transactions oldest first.
//!    A cursor stops below the first hash that was not stored. What a listing brought is
//!    kept on it, however the listing ended. A hash it waits for that the index no longer
//!    lists is asked for all the same (`let_go`). A closed year is listed whole again by
//!    later reads until a listing a day or more after its end brings nothing new: the
//!    index can be behind the chain.
//! 3. The account's nonce and balance at the year's edges, whether or not every hash was
//!    stored. A nonce nobody holds is looked for by bisecting eth_getTransactionCount and
//!    reading that block: this is how a failed transaction is found if the index does not
//!    list it.
//! 4. Last, the hashes other tables hold and the sweep did not list.
//!
//! HTTP 429 stops the read, and so do the time limit and three transactions in a row that
//! the node does not give. One page, hash, nonce, balance or block it does not give is
//! named and passed over, so that nothing after it waits for it for ever; what failed in an
//! earlier read is asked for last. What was stored stays, and the next tap goes on from the
//! cursors. A read that went through every year says what it left open (`left_to_read`).
//! The RPC URL is in no log, error or answer.
use crate::history::*;
use crate::history_store::*;
use crate::*;
use chrono::Datelike;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// `wallet_history` in config.yaml: optional.
#[derive(Deserialize, Debug, Clone, Default)]
pub(crate) struct WalletHistoryConfig {
    /// The UTC year read first. Later years follow it, then earlier ones.
    pub(crate) first_year: Option<i32>,
}

/// The year read first when config.yaml names none: the one the cross-check starts with.
pub(crate) const HISTORY_FIRST_YEAR: i32 = 2026;

/// The limits of one read. Tests shorten them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HistoryBudgets {
    /// No request starts after this long. One already sent may take `request` more.
    pub(crate) whole_read: Duration,
    /// A tap is answered after at most this long; the read runs on.
    pub(crate) answer_within: Duration,
    pub(crate) request: Duration,
    /// Requests start at least this far apart, to stay under the node's rate limit beside
    /// the scheduled cycle.
    pub(crate) pace: Duration,
    /// Transactions fetched at once, two requests each.
    pub(crate) at_once: usize,
    pub(crate) transactions: usize,
    /// Pages of each of a year's ten queries, beyond what an earlier listing reached.
    pub(crate) pages: usize,
    /// Missing nonces looked for.
    pub(crate) nonces: usize,
    /// How far below its cursor the open year is listed again, in case the index was
    /// behind the chain when that block was read.
    pub(crate) overlap_blocks: i64,
}

impl Default for HistoryBudgets {
    fn default() -> Self {
        Self {
            whole_read: Duration::from_secs(240),
            // nginx gives a request 60 seconds.
            answer_within: Duration::from_secs(20),
            request: Duration::from_secs(10),
            pace: Duration::from_millis(60),
            at_once: 5,
            transactions: 2000,
            pages: 10,
            nonces: 150,
            overlap_blocks: 500_000,
        }
    }
}

pub(crate) const HISTORY_COOLDOWN_SECONDS: u64 = 60;
const REQUEST_ATTEMPTS: u32 = 2;
/// This many transactions in a row that the node refused or left unanswered end the read,
/// not counting those that failed in an earlier one.
const FAILURES_IN_A_ROW: usize = 3;
/// How many problems of one year's account check are kept in words.
const PROBLEMS_NAMED: usize = 5;

// ---------------- The node ----------------

/// Why a request brought nothing.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NodeFailure {
    /// HTTP 429, or a JSON-RPC error with that code. Never asked again in the same read.
    Limited,
    /// The node's own refusal, in its words.
    Refused(String),
    /// No answer, in ours: a transport error's text can carry the URL and its key.
    Silent(String),
    /// The read's time was up before the request was sent.
    OutOfTime,
}

impl NodeFailure {
    fn words(&self) -> String {
        match self {
            NodeFailure::Limited => "the node limited the read (HTTP 429)".to_string(),
            NodeFailure::Refused(w) | NodeFailure::Silent(w) => w.clone(),
            NodeFailure::OutOfTime => "the read used its time; another tap goes on from here".to_string(),
        }
    }
}

/// Why a read ended before it was done.
#[derive(Debug, Clone, PartialEq)]
enum Stop {
    Limited,
    Because(String),
}

impl Stop {
    fn words(&self) -> String {
        match self {
            Stop::Limited => NodeFailure::Limited.words(),
            Stop::Because(why) => why.clone(),
        }
    }
}

impl From<NodeFailure> for Stop {
    fn from(f: NodeFailure) -> Stop {
        match f {
            NodeFailure::Limited => Stop::Limited,
            f => Stop::Because(f.words()),
        }
    }
}

/// A failure in words when the read goes on after it. HTTP 429 and the time limit end it.
fn passed_over(f: NodeFailure) -> std::result::Result<String, Stop> {
    match f {
        NodeFailure::Limited | NodeFailure::OutOfTime => Err(f.into()),
        f => Ok(f.words()),
    }
}

fn database(e: anyhow::Error) -> Stop {
    tracing::warn!("the transaction inventory's database call failed: {e}");
    Stop::Because("the database did not take or give a row, so the read stopped".to_string())
}

/// `words` without the endpoint's URL or the last part of its path, which is the key. What
/// follows the rest of the URL goes too: a node can cut its own message inside the key.
pub(crate) fn without_endpoint(words: &str, url: &str) -> String {
    let bare = url.trim_end_matches('/');
    let mut out = words.replace(bare, "[endpoint]");
    if let Some((path, key)) = bare.rsplit_once('/') {
        if key.len() >= 8 {
            out = out.replace(key, "[key]");
        }
        while let Some(at) = out.find(&format!("{path}/")) {
            let rest = &out[at + path.len() + 1..];
            let cut = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_').unwrap_or(rest.len());
            out = format!("{}[endpoint]{}", &out[..at], &rest[cut..]);
        }
    }
    out
}

struct Node {
    client: Client,
    url: String,
    request: Duration,
    pace: Duration,
    /// No request starts at or after it.
    deadline: Instant,
    next: Mutex<Instant>,
}

impl Node {
    async fn turn(&self) {
        let mut next = self.next.lock().await;
        let at = (*next).max(Instant::now());
        *next = at + self.pace;
        drop(next);
        tokio::time::sleep_until(at.into()).await;
    }

    /// The `result` of one request. Only silence is asked again.
    async fn ask(&self, method: &str, params: Value) -> std::result::Result<Value, NodeFailure> {
        let payload = json!({ "jsonrpc": "2.0", "id": 56, "method": method, "params": params });
        let mut last = "the node did not answer".to_string();
        for _ in 0..REQUEST_ATTEMPTS {
            self.turn().await;
            if Instant::now() >= self.deadline {
                return Err(NodeFailure::OutOfTime);
            }
            let resp = match self.client.post(&self.url).timeout(self.request).json(&payload).send().await {
                Ok(r) => r,
                Err(e) => {
                    last = if e.is_timeout() { "the node did not answer in time" } else { "the connection to the node failed" }.to_string();
                    continue;
                }
            };
            let status = resp.status().as_u16();
            if status == 429 {
                return Err(NodeFailure::Limited);
            }
            let Ok(mut body) = resp.json::<Value>().await else {
                last = format!("the node answered HTTP {status} and no JSON");
                continue;
            };
            if body.pointer("/error/code").and_then(|c| c.as_i64()) == Some(429) {
                return Err(NodeFailure::Limited);
            }
            // The endpoint is taken out before `rpc_error_reason` cuts the message: a key cut
            // in two matches nothing. U+0000 goes too, which no TEXT column can hold.
            if let Some(Value::String(message)) = body.pointer_mut("/error/message") {
                *message = without_endpoint(message, &self.url).replace('\0', "\u{2400}");
            }
            if let Some(why) = rpc_error_reason(&body) {
                return Err(NodeFailure::Refused(why));
            }
            match body.get_mut("result") {
                Some(r) => return Ok(r.take()),
                None => last = format!("the node answered HTTP {status} with neither a result nor an error"),
            }
        }
        Err(NodeFailure::Silent(last))
    }

    async fn header(&self, tag: &str) -> std::result::Result<(i64, String, DateTime<Utc>), NodeFailure> {
        let h = self.ask("eth_getBlockByNumber", json!([tag, false])).await?;
        let read = || {
            let number = records::hex_field(&h, "number")?;
            let hash = h.get("hash")?.as_str()?.to_lowercase();
            Some((number, hash, Utc.timestamp_opt(records::hex_field(&h, "timestamp")?, 0).single()?))
        };
        read().ok_or_else(|| NodeFailure::Silent(format!("the node's header of block {tag} cannot be read")))
    }

    async fn header_at(&self, block: i64) -> std::result::Result<(i64, String, DateTime<Utc>), NodeFailure> {
        self.header(&format!("0x{block:x}")).await
    }

    async fn quantity(&self, method: &str, wallet: &str, block: i64) -> std::result::Result<u128, NodeFailure> {
        let v = self.ask(method, json!([wallet, format!("0x{block:x}")])).await?;
        v.as_str()
            .and_then(|h| u128::from_str_radix(h.trim_start_matches("0x"), 16).ok())
            .ok_or_else(|| NodeFailure::Silent(format!("the node's answer to {method} is not a number")))
    }

    /// How many nonces the wallet has used by the end of `block`.
    async fn nonce_count(&self, wallet: &str, block: i64) -> std::result::Result<i64, NodeFailure> {
        let n = self.quantity("eth_getTransactionCount", wallet, block).await?;
        i64::try_from(n).map_err(|_| NodeFailure::Silent("the node's transaction count is not a count".to_string()))
    }
}

/// Why one transaction was not stored: the node failed, or its answers do not make a row.
enum Miss {
    Node(NodeFailure),
    Because(String),
}

type Fetched = (TxRow, Value, Value);

/// Read one transaction: its receipt, itself, and the block's header only when neither
/// states the time.
async fn fetch(node: &Node, hash: &str, index_block: Option<i64>, pinned: i64) -> std::result::Result<Fetched, Miss> {
    let receipt = node.ask("eth_getTransactionReceipt", json!([hash])).await.map_err(Miss::Node)?;
    let tx = if receipt.is_null() { Value::Null } else { node.ask("eth_getTransactionByHash", json!([hash])).await.map_err(Miss::Node)? };
    let row = match read_row(hash, index_block, pinned, &receipt, &tx, None) {
        Err(NotStorable::NeedsHeader { block, block_hash }) => {
            let (_, hash_now, at) = node.header_at(block).await.map_err(Miss::Node)?;
            if hash_now != block_hash {
                return Err(Miss::Because("the block's header has another hash than its receipt names".to_string()));
            }
            read_row(hash, index_block, pinned, &receipt, &tx, Some(at))
        }
        other => other,
    };
    match row {
        Ok(row) => Ok((row, receipt, tx)),
        Err(NotStorable::Because(why)) => Err(Miss::Because(why)),
        Err(NotStorable::NeedsHeader { .. }) => Err(Miss::Because("the block's time cannot be read".to_string())),
    }
}

// ---------------- One read ----------------

/// A transaction to ask for.
struct Wanted {
    hash: String,
    /// The block the index names. None: the receipt decides.
    block: Option<i64>,
    /// What the index says of it.
    entries: Vec<Value>,
    /// Another table names it, and not the index: it may be another wallet's.
    known: bool,
}

struct Reader<'a> {
    node: Arc<Node>,
    store: &'a HistoryStore,
    wallet: String,
    budgets: HistoryBudgets,
    pinned: i64,
    /// The pinned block's time: the only clock the read has.
    pinned_at: DateTime<Utc>,
    rows: BTreeMap<String, TxRow>,
    years: BTreeMap<i32, YearRow>,
    cursors: Vec<CursorRow>,
    /// Why each hash asked for in this read is not stored.
    missed: BTreeMap<String, String>,
    /// The same of earlier reads.
    failed_before: BTreeMap<String, String>,
    /// Known hashes whose receipt does not name the wallet.
    of_others: BTreeSet<String>,
    known: Option<KnownHashes>,
    /// (block, hash) of those this read found neither a receipt for nor in their block.
    absent: BTreeSet<(i64, String)>,
    stored: usize,
    walked: usize,
}

/// What one query of the index brought.
struct Listed {
    cursor: usize,
    entries: Vec<IndexEntry>,
    /// Every transfer at or below it was listed. `entries` can hold later ones, and is in
    /// no order after a fault of the index.
    through: i64,
    /// Why it was not listed further, in words.
    error: Option<String>,
    /// A closed year, listed whole again.
    again: bool,
    /// Transfers in it that an earlier listing of the same blocks did not have.
    late: usize,
}

/// What of a year is read: its first and last block (None while it is open), and where
/// this read ends.
#[derive(Clone, Copy)]
struct Span {
    year: i32,
    first: i64,
    last: Option<i64>,
    end: i64,
}

impl Reader<'_> {
    /// The first block of a UTC year, by bisection on block times; kept once found. The
    /// caller has checked that the pinned block is not before that year.
    async fn first_block(&mut self, year: i32) -> std::result::Result<i64, Stop> {
        if let Some(y) = self.years.get(&year) {
            return Ok(y.first_block);
        }
        let start = new_year(year).ok_or_else(|| Stop::Because(format!("{year} is not a year")))?;
        let (mut before, mut at_or_after) = (0i64, self.years.range(year..).next().map_or(self.pinned, |(_, y)| y.first_block));
        let began = self.node.header_at(0).await?.2;
        // Only the configured year can be one without a block: earlier ones are not read
        // once the chain's first block is reached.
        if began.year() > year {
            return Err(Stop::Because(format!("wallet_history.first_year is {year} and the chain began in {}", began.year())));
        }
        let first = if began >= start {
            0
        } else {
            while at_or_after - before > 1 {
                let mid = before + (at_or_after - before) / 2;
                if self.node.header_at(mid).await?.2 >= start { at_or_after = mid } else { before = mid }
            }
            at_or_after
        };
        let row = YearRow { year, first_block: first, ..Default::default() };
        self.store.save_year(&self.wallet, &row).await.map_err(database)?;
        self.years.insert(year, row);
        Ok(first)
    }

    async fn save_year(&mut self, y: YearRow) -> std::result::Result<(), Stop> {
        self.store.save_year(&self.wallet, &y).await.map_err(database)?;
        self.years.insert(y.year, y);
        Ok(())
    }

    fn cursor(&mut self, year: i32, direction: &str, category: &str, first: i64) -> usize {
        if let Some(i) = self.cursors.iter().position(|c| c.year == year && c.direction == direction && c.category == category) {
            return i;
        }
        self.cursors.push(CursorRow {
            year,
            direction: direction.to_string(),
            category: category.to_string(),
            through: first - 1,
            listed_to: first - 1,
            ..Default::default()
        });
        self.cursors.len() - 1
    }

    /// The transfers of one query, from below its cursor to `end`; the whole of a closed
    /// year that was listed to its end before. Whatever ends it early, what it brought is
    /// given back: the index may leave a hash out the next time. A page that is refused,
    /// not answered or not readable ends this query only (`Listed.error`). A `Stop` ends
    /// the read.
    async fn list(&self, cursor: usize, Span { first, end, .. }: Span) -> (Listed, Option<Stop>) {
        let c = &self.cursors[cursor];
        let again = c.through >= end;
        let mut from = if again { first } else { first.max(c.through.saturating_add(1).saturating_sub(self.budgets.overlap_blocks)) };
        let mut l = Listed { cursor, entries: Vec::new(), through: from - 1, error: None, again, late: 0 };
        let mut key: Option<String> = None;
        // The limit counts pages that go beyond what an earlier listing reached. What lies
        // below was listed before, and a read that stopped in there would never get past it.
        let reached = c.listed_to.max(c.through);
        let (mut pages, mut empty) = (0, 0);
        let mut at = from; // the last block listed
        loop {
            let params = index_params(&self.wallet, &c.direction, &c.category, from, end, key.as_deref());
            let page = match self.node.ask("alchemy_getAssetTransfers", params).await {
                Ok(result) => parse_index_page(&result, &self.wallet, &c.direction, &c.category, (from, end), at),
                Err(f) => match passed_over(f) {
                    Ok(why) => IndexPage { entries: Vec::new(), in_order_to: at, next: Err(why) },
                    Err(stop) => {
                        l.error = c.last_error.clone(); // not asked again, so not taken back
                        return (l, Some(stop));
                    }
                },
            };
            // A full page and no key: not taken for the last one.
            let full_at = (page.next == Ok(None) && page.entries.len() >= INDEX_PAGE_SIZE).then_some(page.in_order_to);
            empty = if page.entries.is_empty() { empty + 1 } else { 0 };
            at = page.in_order_to;
            l.entries.extend(page.entries);
            let next = page.next.and_then(|next| match full_at {
                Some(block) if block == from => Err(format!("block {block}: a full page of one block and no key for the next page")),
                _ if next.is_some() && next == key => Err("the index gave the same key for the next page twice".to_string()),
                _ if next.is_some() && empty >= self.budgets.pages => Err(format!("the index gave {empty} empty pages in a row and a key for one more")),
                _ => Ok(next),
            });
            match next {
                Ok(None) if full_at.is_none() => {
                    l.through = end;
                    return (l, None);
                }
                Ok(next) => key = next,
                Err(why) => l.error = Some(why),
            }
            // Its last block is listed again, from its start.
            from = full_at.unwrap_or(from);
            // The last block listed may go on in the next page.
            l.through = at - 1;
            if l.error.is_some() {
                return (l, None);
            }
            // Only a page that gained a block can be the last of a read.
            if l.through > reached {
                pages += 1;
                if pages >= self.budgets.pages {
                    return (l, None);
                }
            }
        }
    }

    /// Some(why) when the database refuses this one row; the read goes on without it.
    async fn insert(&mut self, (row, receipt, tx): Fetched) -> std::result::Result<Option<String>, Stop> {
        match self.store.insert(&self.wallet, &row, &receipt, &tx).await {
            Ok(()) => {
                self.missed.remove(&row.tx_hash);
                self.rows.insert(row.tx_hash.clone(), row);
                self.stored += 1;
                Ok(None)
            }
            Err(e) if e.is::<RowRefused>() => Ok(Some(e.to_string())),
            Err(e) => Err(database(e)),
        }
    }

    /// Stored, in the block the index names, with every entry the index gave.
    fn is_stored(&self, hash: &str, block: i64) -> bool {
        !self.missed.contains_key(hash) && self.rows.get(hash).is_some_and(|r| r.block == block)
    }

    /// Read and store `todo`, in its order, a few at a time. What could not be stored goes
    /// to `missed`. A 429 stops the read after the same handful is stored. One transaction
    /// the node cannot give is passed over; several in a row stop the read, for the node may
    /// be down. Those that failed in an earlier read come last and do not count: they would
    /// stand next to each other in every later read and end it.
    async fn store_all(&mut self, todo: Vec<Wanted>) -> std::result::Result<(), Stop> {
        let (again, mut todo): (Vec<Wanted>, Vec<Wanted>) = todo.into_iter().partition(|w| self.failed_before.contains_key(&w.hash));
        let new = todo.len();
        todo.extend(again);
        let (mut failing, mut asked) = (0, 0);
        for handful in todo.chunks(self.budgets.at_once.max(1)) {
            if self.stored >= self.budgets.transactions {
                return Err(Stop::Because(format!("the read stored its {} transactions; another tap goes on from here", self.budgets.transactions)));
            }
            let mut tasks = tokio::task::JoinSet::new();
            for (i, w) in handful.iter().enumerate() {
                let (node, hash, block, pinned) = (self.node.clone(), w.hash.clone(), w.block, self.pinned);
                tasks.spawn(async move { (i, fetch(&node, &hash, block, pinned).await) });
            }
            let mut answers = BTreeMap::new();
            while let Some(done) = tasks.join_next().await {
                let (i, answer) = done.map_err(|_| Stop::Because("a request's task stopped".to_string()))?;
                answers.insert(i, answer);
            }
            let mut stop = None;
            for (i, answer) in answers {
                let w = &handful[i];
                let mut node_failed = false;
                let why = match answer {
                    Ok(found) if w.known && !names_wallet(&found.1, &self.wallet) => {
                        self.of_others.insert(w.hash.clone());
                        failing = 0;
                        continue;
                    }
                    Ok(mut found) => {
                        found.0.absorb(&w.entries);
                        if w.known {
                            found.0.found_by = "known_hash".to_string();
                        }
                        match self.insert(found).await? {
                            None => {
                                failing = 0;
                                continue;
                            }
                            Some(why) => why,
                        }
                    }
                    Err(Miss::Because(why)) => why,
                    Err(Miss::Node(f)) => match passed_over(f) {
                        Ok(why) => {
                            node_failed = true;
                            why
                        }
                        Err(s) => {
                            stop = Some(s);
                            continue;
                        }
                    },
                };
                failing = if node_failed && asked + i < new { failing + 1 } else { 0 };
                if failing >= FAILURES_IN_A_ROW && stop.is_none() {
                    stop = Some(Stop::Because(format!("the node gave none of {failing} transactions in a row, the last {} ({why}); another tap goes on", w.hash)));
                }
                self.missed.insert(w.hash.clone(), why);
            }
            if let Some(stop) = stop {
                return Err(stop);
            }
            asked += handful.len();
        }
        Ok(())
    }

    /// Sweep one year: list, store, move the cursors.
    async fn sweep(&mut self, span: Span) -> std::result::Result<Vec<Listed>, Stop> {
        let Span { year, first, last, end } = span;
        let mut listed: Vec<Listed> = Vec::new();
        let mut stopped = None;
        'queries: for direction in INDEX_DIRECTIONS {
            for category in INDEX_CATEGORIES {
                let cursor = self.cursor(year, direction, category, first);
                let c = &self.cursors[cursor];
                if c.through >= end && (last.is_none() || c.settled) {
                    continue;
                }
                let (l, stop) = self.list(cursor, span).await;
                listed.push(l);
                stopped = stop;
                if stopped.is_some() {
                    break 'queries;
                }
            }
        }
        // One hash can be in several queries, and in one of them several times.
        let mut found: BTreeMap<(i64, String), Vec<Value>> = BTreeMap::new();
        for l in &mut listed {
            for e in &l.entries {
                found.entry((e.block, e.tx_hash.clone())).or_default().push(e.entry.clone());
            }
            let c = &mut self.cursors[l.cursor];
            let is_held = |e: &IndexEntry| self.rows.get(&e.tx_hash).is_some_and(|r| r.index_transfers.iter().any(|t| entry_key(t) == entry_key(&e.entry)));
            // Listed below the cursor now, and not held: the index had not listed it when
            // the cursor passed. A hash the cursor waits for is above it. A block listed
            // twice in a row counts once.
            l.late = l.entries.iter().filter(|e| e.block <= c.through && !is_held(e)).map(|e| entry_key(&e.entry)).collect::<BTreeSet<_>>().len();
            c.listed_late += l.late as i32;
            if l.through >= end {
                c.listings += 1;
                c.listed_at = Some(self.pinned_at);
            }
        }
        // What a cursor waits for and no query lists any more.
        let listed_now: BTreeSet<&String> = found.keys().map(|(_, hash)| hash).collect();
        let unlisted: BTreeSet<(i64, String)> = listed
            .iter()
            .flat_map(|l| self.cursors[l.cursor].unstored.iter().filter(|u| u.block <= l.through))
            .filter(|u| !listed_now.contains(&u.tx_hash) && !self.is_let_go(year, &u.tx_hash, u.block))
            .map(|u| (u.block, u.tx_hash.clone()))
            .collect();
        // Those let go are asked for again as well: the index may have named a wrong block.
        let let_go = self.years[&year].not_on_chain.iter().map(|(hash, _)| hash).filter(|h| !listed_now.contains(h));
        let asked_for: BTreeSet<&String> = unlisted.iter().map(|(_, hash)| hash).chain(let_go).filter(|h| !self.rows.contains_key(*h)).collect();
        let mut todo: Vec<Wanted> = asked_for.into_iter().map(|hash| Wanted { hash: hash.clone(), block: None, entries: Vec::new(), known: false }).collect();
        for ((block, hash), entries) in found {
            match self.rows.get(&hash) {
                Some(row) if row.block == block => {
                    let mut row = row.clone();
                    if row.absorb(&entries) {
                        match self.store.set_transfers(&self.wallet, &hash, &row.index_transfers).await {
                            Ok(()) => {
                                self.rows.insert(hash, row);
                            }
                            Err(e) if e.is::<RowRefused>() => {
                                self.missed.insert(hash, e.to_string());
                            }
                            Err(e) => return Err(database(e)),
                        }
                    }
                }
                Some(row) => {
                    let why = format!("the index lists it in block {block} and the stored receipt names block {}", row.block);
                    self.missed.insert(hash, why);
                }
                None => todo.push(Wanted { hash, block: Some(block), entries, known: false }),
            }
        }
        let outcome = match stopped {
            // Nothing more may be asked for: `move_cursors` keeps what was listed.
            Some(stop) => Err(stop),
            None => match self.store_all(todo).await {
                Ok(()) => self.let_go(year, &unlisted).await,
                stopped => stopped,
            },
        };
        self.move_cursors(span, &listed).await?;
        outcome?;
        if listed.iter().any(|l| l.through < end && l.error.is_none()) {
            return Err(Stop::Because(format!("{year} has more transfers than one read lists; another tap goes on from here")));
        }
        Ok(listed)
    }

    fn is_let_go(&self, year: i32, hash: &str, block: i64) -> bool {
        self.years.get(&year).is_some_and(|y| y.not_on_chain.iter().any(|(h, b)| h == hash && *b == block))
    }

    /// Of the hashes no query lists any more: those that do not exist are kept on the year
    /// and waited for no longer. Only on evidence, because an index that is behind leaves
    /// out real ones: the node has no receipt, and the finalized block the index had named,
    /// read whole, does not hold it. Two reads must find both, for a node can lack a receipt
    /// for a while and the index can name a wrong block. Until then the cursor waits on.
    async fn let_go(&mut self, year: i32, unlisted: &BTreeSet<(i64, String)>) -> std::result::Result<(), Stop> {
        for (block, hash) in unlisted {
            if self.rows.contains_key(hash) || *block > self.pinned {
                continue;
            }
            let evidence = async {
                Ok(self.node.ask("eth_getTransactionReceipt", json!([hash])).await?.is_null()
                    && block_lacks(&self.node.ask("eth_getBlockByNumber", json!([format!("0x{block:x}"), false])).await?, *block, hash))
            };
            match evidence.await {
                Ok(false) => {}
                Ok(true) if !self.cursors.iter().flat_map(|c| &c.unstored).any(|u| u.absent && u.tx_hash == *hash && u.block == *block) => {
                    self.absent.insert((*block, hash.clone()));
                }
                Ok(true) => {
                    let mut y = self.years[&year].clone();
                    y.not_on_chain.push((hash.clone(), *block));
                    self.save_year(y).await?;
                }
                Err(f) => {
                    passed_over(f)?; // `missed` says why it is not stored
                }
            }
        }
        Ok(())
    }

    /// Every cursor that was listed, whatever stopped the read: up to what it listed, and
    /// never past a hash of its own that is not stored. A hash an earlier read could not
    /// store stays named until it is stored or let go; that a listing leaves it out proves
    /// nothing.
    async fn move_cursors(&mut self, span: Span, listed: &[Listed]) -> std::result::Result<(), Stop> {
        for l in listed {
            let mut unstored: BTreeMap<(i64, String), Unstored> = BTreeMap::new();
            let why = |hash: &str| self.missed.get(hash).or_else(|| self.failed_before.get(hash)).cloned();
            for e in l.entries.iter().filter(|e| !self.is_stored(&e.tx_hash, e.block)) {
                unstored.insert((e.block, e.tx_hash.clone()), Unstored { tx_hash: e.tx_hash.clone(), block: e.block, reason: why(&e.tx_hash), unlisted: false, absent: false });
            }
            for u in &self.cursors[l.cursor].unstored {
                let left_out = u.block <= l.through;
                let done = if left_out {
                    // Stored: the receipt has said which block it is in.
                    self.rows.contains_key(&u.tx_hash) || self.is_let_go(span.year, &u.tx_hash, u.block)
                } else {
                    self.is_stored(&u.tx_hash, u.block)
                };
                if !done {
                    unstored.entry((u.block, u.tx_hash.clone())).or_insert_with(|| Unstored {
                        reason: why(&u.tx_hash),
                        unlisted: left_out || u.unlisted,
                        absent: u.absent || self.absent.contains(&(u.block, u.tx_hash.clone())),
                        ..u.clone()
                    });
                }
            }
            let first_unstored = unstored.keys().next().map_or(i64::MAX, |(block, _)| block - 1);
            let c = &mut self.cursors[l.cursor];
            // A listing that ended early takes back nothing an earlier one reached.
            c.through = l.through.max(c.through).min(first_unstored).max(span.first - 1);
            c.listed_to = c.listed_to.max(l.through);
            c.unstored = unstored.into_values().collect();
            c.last_error = l.error.clone();
            c.settled = span.last.is_some()
                && l.again
                && l.through >= span.end
                && l.late == 0
                && c.unstored.is_empty()
                && listed_again_from(span.year).is_some_and(|from| self.pinned_at >= from);
            self.store.save_cursor(&self.wallet, c).await.map_err(database)?;
        }
        Ok(())
    }

    /// The account at the year's edges, then the nonces nobody holds. What could not be
    /// read or found is kept on the year: the inventory stands, and what would prove it is
    /// said to be not read.
    async fn check(&mut self, Span { year, first, end, .. }: Span, listed: &[Listed]) -> std::result::Result<(), Stop> {
        let mut y = self.years[&year].clone();
        let mut problems = Vec::new();
        let outcome = match self.check_edges(&mut y, first, end, &mut problems).await {
            // Only where the count was just read: a node that does not give it would be asked
            // in vain for every nonce.
            Ok(()) if y.checked_block == Some(end) => self.walk(&mut y, first, end, listed, &mut problems).await,
            edges => edges,
        };
        if let Err(stop) = &outcome {
            problems.push(stop.words());
        }
        let more = problems.len().saturating_sub(PROBLEMS_NAMED);
        problems.truncate(PROBLEMS_NAMED);
        if more > 0 {
            problems.push(format!("and {more} more"));
        }
        y.check_error = (!problems.is_empty()).then(|| problems.join("; "));
        self.save_year(y).await?;
        outcome
    }

    /// The count and the balance before the year and at `end`, each kept as far as it was
    /// read: one the node does not give is named and keeps back none of the others.
    async fn check_edges(&self, y: &mut YearRow, first: i64, end: i64, problems: &mut Vec<String>) -> std::result::Result<(), Stop> {
        if first == 0 {
            (y.nonce_start, y.balance_start_wei) = (Some(0), Some(0));
        }
        let (node, wallet) = (&self.node, &self.wallet);
        let mut named = |what: &str, block: i64, f: NodeFailure| passed_over(f).map(|why| problems.push(format!("the {what} at block {block}: {why}")));
        if y.nonce_start.is_none() {
            match node.nonce_count(wallet, first - 1).await {
                Ok(n) => y.nonce_start = Some(n),
                Err(f) => named("transaction count", first - 1, f)?,
            }
        }
        if y.checked_block != Some(end) {
            match node.nonce_count(wallet, end).await {
                Ok(n) => (y.checked_block, y.nonce_end) = (Some(end), Some(n)),
                Err(f) => named("transaction count", end, f)?,
            }
        }
        if y.balance_start_wei.is_none() {
            match node.quantity("eth_getBalance", wallet, first - 1).await {
                Ok(wei) => y.balance_start_wei = Some(wei),
                Err(f) => named("balance", first - 1, f)?,
            }
        }
        if y.balance_block != Some(end) {
            match node.quantity("eth_getBalance", wallet, end).await {
                Ok(wei) => (y.balance_block, y.balance_end_wei) = (Some(end), Some(wei)),
                Err(f) => named("balance", end, f)?,
            }
        }
        Ok(())
    }

    /// The block in `low..=high` in which the account's count passed nonce `n`, with its
    /// transactions.
    async fn block_of_nonce(&self, n: i64, mut low: i64, mut high: i64) -> std::result::Result<(i64, Value), NodeFailure> {
        while low < high {
            let mid = low + (high - low) / 2;
            if self.node.nonce_count(&self.wallet, mid).await? > n { high = mid } else { low = mid + 1 }
        }
        Ok((low, self.node.ask("eth_getBlockByNumber", json!([format!("0x{low:x}"), true])).await?))
    }

    /// The account's count before a block and after it.
    async fn counts_around(&self, block: i64) -> std::result::Result<(i64, i64), NodeFailure> {
        let before = if block == 0 { 0 } else { self.node.nonce_count(&self.wallet, block - 1).await? };
        Ok((before, self.node.nonce_count(&self.wallet, block).await?))
    }

    /// For each missing nonce: the block in which the account's count passed it, and the
    /// transaction there. A nonce the node gives no answer for is named, and the ones after
    /// it are looked for. `listed` is what the index gave for this year: a transaction of it
    /// that is stored here after all takes its entries along.
    async fn walk(&mut self, y: &mut YearRow, first: i64, end: i64, listed: &[Listed], problems: &mut Vec<String>) -> std::result::Result<(), Stop> {
        let (Some(start), Some(stop)) = (y.nonce_start, y.nonce_end) else { return Ok(()) };
        // nonce -> block, of what the wallet sent in this year.
        let mut held: BTreeMap<i64, i64> =
            self.rows.values().filter(|r| r.sent_by(&self.wallet) && r.block >= first && r.block <= end).map(|r| (r.nonce, r.block)).collect();
        let nonces: BTreeSet<i64> = held.keys().copied().collect();
        for n in missing_nonces(start, stop, &nonces, &y.nonces_without_transaction) {
            if held.contains_key(&n) {
                continue; // a transaction of the same block brought it
            }
            if self.walked >= self.budgets.nonces {
                return Ok(()); // `left_to_read` names what is still missing
            }
            self.walked += 1;
            // The least block whose count is above n lies between the neighbours' blocks.
            let from = held.range(..n).next_back().map_or(first, |(_, b)| *b);
            let to = held.range(n..).next().map_or(end, |(_, b)| *b);
            let (low, block) = match self.block_of_nonce(n, from, to).await {
                Ok(found) => found,
                Err(f) => {
                    problems.push(format!("nonce {n}: {}", passed_over(f)?));
                    continue;
                }
            };
            let Some(mine) = sent_in_block(&block, low, &self.wallet) else {
                problems.push(format!("nonce {n}: the transactions of block {low} cannot be read"));
                continue;
            };
            if !mine.iter().any(|(m, _)| *m == n) {
                // Kept for good, so only on evidence: the count passes n in this very block,
                // by more than the wallet's transactions in it, and the block holds an
                // authorization for n that the wallet signed.
                if !authorized_in_block(&block, &self.wallet, n) {
                    problems.push(format!(
                        "nonce {n}: the wallet's count passed it in block {low}, where the node lists neither its transaction nor an authorization the wallet signed for it \
                         (a CREATE run by code the wallet delegated to also uses a nonce, and is not proved here)"
                    ));
                } else {
                    match self.counts_around(low).await {
                        Ok((before, after)) if before <= n && n < after && after - before > mine.len() as i64 => y.nonces_without_transaction.push((n, low)),
                        Ok(_) => problems.push(format!("nonce {n}: the node's counts at block {low} and its transactions disagree")),
                        Err(f) => problems.push(format!("nonce {n}: {}", passed_over(f)?)),
                    }
                }
            }
            for (nonce, hash) in mine {
                if self.rows.contains_key(&hash) {
                    continue;
                }
                let why = match self.missed.get(&hash) {
                    Some(why) => why.clone(), // asked for in this read already
                    None => match fetch(&self.node, &hash, Some(low), self.pinned).await {
                        Ok(mut found) => {
                            let entries: Vec<Value> = listed.iter().flat_map(|l| &l.entries).filter(|e| e.tx_hash == hash).map(|e| e.entry.clone()).collect();
                            if !found.0.absorb(&entries) {
                                found.0.found_by = "nonce_walk".to_string();
                            }
                            match self.insert(found).await? {
                                None => {
                                    held.insert(nonce, low);
                                    continue;
                                }
                                Some(why) => why,
                            }
                        }
                        Err(Miss::Because(why)) => why,
                        Err(Miss::Node(f)) => passed_over(f)?,
                    },
                };
                problems.push(format!("{hash} (nonce {nonce}): {why}"));
            }
        }
        Ok(())
    }

    /// Hashes this database holds from elsewhere that no query listed. One that cannot be
    /// read is named: it is a gap this worker knows of. One whose receipt does not name the
    /// wallet is another wallet's and is left out. Whatever stops this, each one not stored
    /// is named first, those not asked for included.
    async fn read_known(&mut self) -> std::result::Result<(), Stop> {
        let waiting: BTreeSet<&String> = self.cursors.iter().flat_map(|c| &c.unstored).map(|u| &u.tx_hash).collect();
        let let_go: BTreeSet<&String> = self.years.values().flat_map(|y| &y.not_on_chain).map(|(hash, _)| hash).collect();
        // Not those that are stored, or named by their year already.
        let named = |h: &String| self.rows.contains_key(h) || waiting.contains(h) || let_go.contains(h);
        let hashes: Vec<String> = self.store.known_hashes(&self.wallet).await.map_err(database)?.into_iter().filter(|h| !named(h)).collect();
        let (valid, invalid): (Vec<String>, Vec<String>) = hashes.iter().cloned().partition(|h| is_valid_tx_hash(h));
        self.missed.extend(invalid.into_iter().map(|h| (h, "it is not a transaction hash".to_string())));
        let outcome = self.store_all(valid.into_iter().map(|hash| Wanted { hash, block: None, entries: Vec::new(), known: true }).collect()).await;
        let not_stored = hashes
            .into_iter()
            .filter(|h| !self.rows.contains_key(h) && !self.of_others.contains(h))
            .map(|h| KnownMissing { reason: self.missed.get(&h).or_else(|| self.failed_before.get(&h)).cloned(), tx_hash: h })
            .collect();
        self.known = Some(KnownHashes { checked_to_block: self.pinned, not_stored });
        outcome
    }

    /// Every year in order. `current` is the pinned block's year.
    async fn read_years(&mut self, first_year: i32, current: i32) -> std::result::Result<(), Stop> {
        if first_year > current {
            return Err(Stop::Because(format!("wallet_history.first_year is {first_year} and the chain is in {current}")));
        }
        let mut year = first_year;
        loop {
            let first = self.first_block(year).await?;
            let last = if year < current { Some(self.first_block(year + 1).await? - 1) } else { None };
            if self.years[&year].last_block != last {
                let y = YearRow { last_block: last, ..self.years[&year].clone() };
                self.save_year(y).await?;
            }
            let span = Span { year, first, last, end: last.unwrap_or(self.pinned) };
            if span.end >= first {
                let listed = self.sweep(span).await?;
                // The nonces and the balance do not depend on the sweep: one incoming hash
                // that cannot be stored must not leave a year unproved.
                let before = self.stored;
                let checked = self.check(span, &listed).await;
                if self.stored > before {
                    self.move_cursors(span, &listed).await?;
                }
                checked?;
            }
            if year >= first_year && year < current {
                year += 1;
                continue;
            }
            year = if year == current { first_year - 1 } else { year - 1 };
            // The chain began in the year just above, or before it: nothing is earlier.
            if self.years.get(&(year + 1)).is_some_and(|y| y.first_block == 0) {
                break;
            }
        }
        self.read_known().await
    }
}

/// How one read ended.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HistoryRead {
    pub(crate) stored: usize,
    /// Why it stopped, or what it left open, in words. None: every query was listed to the
    /// end, every hash and every nonce is accounted for, and no later listing is due.
    pub(crate) stopped: Option<String>,
}

/// One bounded read, and its end saved. `wallet` is lowercase.
pub(crate) async fn read_history(client: &Client, url: &str, store: &HistoryStore, wallet: &str, first_year: i32, budgets: HistoryBudgets) -> HistoryRead {
    let node = Arc::new(Node { client: client.clone(), url: url.to_string(), request: budgets.request, pace: budgets.pace, deadline: Instant::now() + budgets.whole_read, next: Mutex::new(Instant::now()) });
    let mut scan = ScanRow { pinned_block: None, last_error: None, last_stored: 0, last_read_at: Utc::now(), known: None };
    let (mut stored, mut left) = (0, Vec::new());
    let outcome: std::result::Result<(), Stop> = async {
        // Finalized: a block no reorganisation takes back, some minutes behind the head.
        let (pinned, _, at) = node.header("finalized").await?;
        scan.pinned_block = Some(pinned);
        let cursors = store.cursors(wallet).await.map_err(database)?;
        let known = store.scan(wallet).await.map_err(database)?.and_then(|s| s.known).unwrap_or_default();
        let years: BTreeMap<i32, YearRow> = store.years(wallet).await.map_err(database)?.into_iter().map(|y| (y.year, y)).collect();
        let let_go = years.values().flat_map(|y| &y.not_on_chain).map(|(hash, _)| (hash.clone(), "the node has no receipt for it".to_string()));
        let of_years = cursors.iter().flat_map(|c| &c.unstored).filter_map(|u| Some((u.tx_hash.clone(), u.reason.clone()?)));
        let failed_before = let_go.chain(of_years).chain(known.not_stored.into_iter().filter_map(|k| Some((k.tx_hash, k.reason?)))).collect();
        let mut reader = Reader {
            node: node.clone(),
            store,
            wallet: wallet.to_string(),
            budgets,
            pinned,
            pinned_at: at,
            rows: store.rows(wallet).await.map_err(database)?.into_iter().map(|r| (r.tx_hash.clone(), r)).collect(),
            years,
            cursors,
            missed: BTreeMap::new(),
            failed_before,
            of_others: BTreeSet::new(),
            known: None,
            absent: BTreeSet::new(),
            stored: 0,
            walked: 0,
        };
        let outcome = reader.read_years(first_year, at.year()).await;
        (stored, scan.known) = (reader.stored, reader.known.take());
        outcome?;
        let rows: Vec<TxRow> = reader.rows.into_values().collect();
        let years: Vec<YearRow> = reader.years.into_values().collect();
        left = left_to_read(wallet, first_year, &rows, &years, &reader.cursors, &scan, at);
        Ok(())
    }
    .await;
    let stopped = match outcome {
        // Not even the finalized block: whatever the reason, nothing new was checked.
        Err(stop) if scan.pinned_block.is_none() => {
            Some(format!("{NOT_REACHED}{} did not reach the chain, so nothing was checked: {}.", Utc::now().format("%Y-%m-%d %H:%M:%S UTC"), stop.words()))
        }
        Err(Stop::Limited) => Some(format!("the node limited the read (HTTP 429) after {stored} transactions were stored")),
        Err(Stop::Because(why)) => Some(why),
        Ok(()) => (!left.is_empty()).then(|| left.join(" ")),
    };
    (scan.last_error, scan.last_stored, scan.last_read_at) = (stopped.clone(), stored as i32, Utc::now());
    if let Err(e) = store.save_scan(wallet, &scan).await {
        tracing::warn!("how the transaction inventory's read ended could not be stored: {e}");
    }
    HistoryRead { stored, stopped }
}

// ---------------- The routes ----------------

/// Whether a read is running and when the next may start. Memory only.
#[derive(Default)]
pub(crate) struct HistoryState {
    pub(crate) not_before: std::sync::Mutex<Option<Instant>>,
    pub(crate) reading: AtomicBool,
}

enum Slot {
    Taken,
    Running,
    Wait(Duration),
}

impl HistoryState {
    /// Take the slot and mark a read as running, in one step.
    fn begin(&self, now: Instant) -> Slot {
        let mut slot = self.not_before.lock().unwrap_or_else(|p| p.into_inner());
        if self.reading.load(Ordering::SeqCst) {
            return Slot::Running;
        }
        match slot.map(|until| until.saturating_duration_since(now)).filter(|left| !left.is_zero()) {
            Some(left) => Slot::Wait(left),
            None => {
                *slot = Some(now + Duration::from_secs(HISTORY_COOLDOWN_SECONDS));
                self.reading.store(true, Ordering::SeqCst);
                Slot::Taken
            }
        }
    }
}

/// Clears `HistoryState.reading` when the read's task ends, however it ends.
struct HistoryReadDone(Arc<AppState>);

impl Drop for HistoryReadDone {
    fn drop(&mut self) {
        self.0.history.reading.store(false, Ordering::SeqCst);
    }
}

fn history_wallet(state: &AppState) -> Option<String> {
    state.config.tracked_wallets.first().map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty())
}

fn first_year(state: &AppState) -> i32 {
    state.config.wallet_history.as_ref().and_then(|h| h.first_year).unwrap_or(HISTORY_FIRST_YEAR)
}

fn answer(status: StatusCode, body: Value) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert("cache-control", axum::http::HeaderValue::from_static("no-store"));
    (status, headers, Json(body)).into_response()
}

fn no_wallet() -> Response {
    answer(StatusCode::CONFLICT, json!({ "error": "NO_TRACKED_WALLET", "detail": "No tracked wallet is configured, so there is no history to read." }))
}

fn database_unreadable(e: anyhow::Error) -> Response {
    tracing::warn!("the transaction inventory could not be read: {e}");
    answer(
        StatusCode::SERVICE_UNAVAILABLE,
        json!({ "error": "DATABASE_UNREADABLE", "detail": "The stored transactions could not be read, so nothing is said about them." }),
    )
}

/// `reading` is false only when no read was running before the tables were read nor after:
/// a read that ended in between may have left its end in the database and not in this body,
/// and at false the card takes the figures for that end. `HistoryReadDone` clears the flag after the end is saved.
async fn status_body(state: &AppState, store: &HistoryStore, wallet: &str) -> Result<Value> {
    let running = || state.history.reading.load(Ordering::SeqCst);
    let before = running();
    let (rows, years) = (store.rows(wallet).await?, store.years(wallet).await?);
    let (cursors, scan) = (store.cursors(wallet).await?, store.scan(wallet).await?);
    let mut body = history_status(wallet, first_year(state), &rows, &years, &cursors, scan.as_ref());
    body["reading"] = json!(before || running());
    Ok(body)
}

/// GET /v1/history/status. From the database; it reads nothing on the chain.
pub(crate) async fn history_status_handler(Extension(state): Extension<Arc<AppState>>) -> Response {
    history_status_from(&state, &HistoryStore::of(&state)).await
}

pub(crate) async fn history_status_from(state: &AppState, store: &HistoryStore) -> Response {
    let Some(wallet) = history_wallet(state) else { return no_wallet() };
    match status_body(state, store, &wallet).await {
        Ok(body) => answer(StatusCode::OK, body),
        Err(e) => database_unreadable(e),
    }
}

pub(crate) const HISTORY_PAGE_DEFAULT: i64 = 100;
pub(crate) const HISTORY_PAGE_MAX: i64 = 500;
/// With receipts: some are megabytes (a token sent to thousands of wallets at once).
pub(crate) const HISTORY_PAGE_MAX_RAW: i64 = 50;

/// The query of GET /v1/history/transactions, or what is wrong with it. An unknown
/// parameter is refused: a misspelt filter must not read as a complete answer. Pure.
pub(crate) fn page_query(params: &HashMap<String, String>) -> std::result::Result<PageQuery, String> {
    if let Some(k) = params.keys().find(|k| !["year", "after", "limit", "include"].contains(&k.as_str())) {
        return Err(format!("{k} is not a parameter; use year, after, limit or include=receipts"));
    }
    let raw = match params.get("include").map(String::as_str) {
        None => false,
        Some("receipts") => true,
        Some(_) => return Err("include is receipts or absent".to_string()),
    };
    let max = if raw { HISTORY_PAGE_MAX_RAW } else { HISTORY_PAGE_MAX };
    let limit = match params.get("limit") {
        None => HISTORY_PAGE_DEFAULT.min(max),
        Some(l) => l.parse().ok().filter(|l| (1..=max).contains(l)).ok_or_else(|| format!("limit is a whole number from 1 to {max}"))?,
    };
    let between = match params.get("year") {
        None => None,
        Some(y) => {
            let y: i32 = y.parse().ok().filter(|y| (2000..3000).contains(y)).ok_or("year is a year, like 2026")?;
            new_year(y).zip(new_year(y + 1))
        }
    };
    let after = match params.get("after") {
        None => None,
        Some(a) => Some(a.split_once('-').and_then(|(b, i)| Some((b.parse().ok()?, i.parse().ok()?))).ok_or("after is the next of the page before, like 63626575-12")?),
    };
    Ok(PageQuery { between, after, limit, raw })
}

/// GET /v1/history/transactions: the stored transactions in chain order, a page at a time.
pub(crate) async fn history_transactions_handler(
    Extension(state): Extension<Arc<AppState>>,
    axum::extract::Query(params): axum::extract::Query<HashMap<String, String>>,
) -> Response {
    history_transactions_from(&state, &HistoryStore::of(&state), &params).await
}

pub(crate) async fn history_transactions_from(state: &AppState, store: &HistoryStore, params: &HashMap<String, String>) -> Response {
    let Some(wallet) = history_wallet(state) else { return no_wallet() };
    let q = match page_query(params) {
        Ok(q) => q,
        Err(detail) => return answer(StatusCode::BAD_REQUEST, json!({ "error": "INVALID_PARAMETER", "detail": detail })),
    };
    // One more than asked for tells whether there is a next page.
    let mut rows = match store.page(&wallet, &PageQuery { limit: q.limit + 1, ..q.clone() }).await {
        Ok(rows) => rows,
        Err(e) => return database_unreadable(e),
    };
    let more = rows.len() as i64 > q.limit;
    rows.truncate(q.limit as usize);
    let next = rows.last().filter(|_| more).map(|(r, _)| format!("{}-{}", r.block, r.tx_index));
    answer(
        StatusCode::OK,
        json!({
            "wallet": wallet,
            "network": HISTORY_NETWORK,
            "transactions": rows.iter().map(|(r, raw)| listed_row(r, &wallet, raw.as_ref())).collect::<Vec<_>>(),
            "next": next,
            "note": "What is stored, not what exists: GET /v1/history/status says what is missing.",
        }),
    )
}

/// POST /v1/history/backfill: start one bounded read, for a signed-in viewer. No body.
pub(crate) async fn history_backfill_handler(Extension(state): Extension<Arc<AppState>>, headers: HeaderMap) -> Response {
    let url = request_rpc_url(&state.config.alchemy_api_keys);
    backfill_history(&state, &headers, url.as_deref(), HistoryStore::of(&state), HistoryBudgets::default()).await
}

/// The tap, with the endpoint, the store and the limits stated by the caller. The read
/// runs in its own task, so a client that goes away does not stop it.
pub(crate) async fn backfill_history(state: &Arc<AppState>, headers: &HeaderMap, url: Option<&str>, store: HistoryStore, budgets: HistoryBudgets) -> Response {
    if !request_has_session(state, headers) {
        return sign_in_required();
    }
    let Some(wallet) = history_wallet(state) else { return no_wallet() };
    let Some(url) = url.map(str::to_string) else {
        return answer(StatusCode::SERVICE_UNAVAILABLE, json!({ "error": "NO_RPC_KEY", "detail": "No RPC key is configured, so nothing was read." }));
    };
    let (status, read) = match state.history.begin(Instant::now()) {
        Slot::Running => (StatusCode::ACCEPTED, json!({ "state": "running" })),
        Slot::Wait(left) => (StatusCode::OK, json!({ "state": "cooldown", "retry_after_seconds": left.as_secs() + 1 })),
        Slot::Taken => {
            let mut task = {
                let (state, store, wallet) = (state.clone(), store.clone(), wallet.clone());
                tokio::spawn(async move {
                    let _done = HistoryReadDone(state.clone());
                    read_history(&state.http_client, &url, &store, &wallet, first_year(&state), budgets).await
                })
            };
            match tokio::time::timeout(budgets.answer_within, &mut task).await {
                Ok(Ok(r)) => (StatusCode::OK, json!({ "state": "finished", "stored": r.stored, "stopped": r.stopped })),
                Ok(Err(_)) => (StatusCode::OK, json!({ "state": "finished", "stored": null, "stopped": "the read's task stopped before it ended" })),
                Err(_) => (StatusCode::ACCEPTED, json!({ "state": "running" })),
            }
        }
    };
    match status_body(state, &store, &wallet).await {
        Ok(mut body) => {
            body["read"] = read;
            answer(status, body)
        }
        Err(e) => database_unreadable(e),
    }
}
