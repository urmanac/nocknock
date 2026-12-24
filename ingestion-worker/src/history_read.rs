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
//!    A cursor stops below the first hash that was not stored.
//! 3. When a year is swept, the account's nonce and balance at its edges. A nonce nobody
//!    holds is looked for by bisecting eth_getTransactionCount and reading that block:
//!    this is how a failed transaction is found if the index does not list it.
//! 4. Last, the hashes other tables hold and the sweep did not list.
//!
//! HTTP 429 stops the read, as a node that does not answer does. What was stored stays,
//! and the next tap goes on from the cursors. The RPC URL is in no log, error or answer.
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
    /// No request starts after this long.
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
    /// Pages of each of a year's ten queries.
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
/// This many transactions in a row that the node refused or left unanswered end the read.
const FAILURES_IN_A_ROW: usize = 3;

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
}

/// Why a read ended before it was done.
#[derive(Debug, Clone, PartialEq)]
enum Stop {
    Limited,
    Because(String),
}

impl From<NodeFailure> for Stop {
    fn from(f: NodeFailure) -> Stop {
        match f {
            NodeFailure::Limited => Stop::Limited,
            NodeFailure::Refused(w) | NodeFailure::Silent(w) => Stop::Because(w),
        }
    }
}

fn database(e: anyhow::Error) -> Stop {
    tracing::warn!("the transaction inventory's database call failed: {e}");
    Stop::Because("the database did not take or give a row, so the read stopped".to_string())
}

/// `words` without the endpoint's URL or the last part of its path, which is the key.
pub(crate) fn without_endpoint(words: &str, url: &str) -> String {
    let bare = url.trim_end_matches('/');
    let mut out = words.replace(bare, "[endpoint]");
    if let Some(key) = bare.rsplit('/').next().filter(|k| k.len() >= 8) {
        out = out.replace(key, "[key]");
    }
    out
}

struct Node {
    client: Client,
    url: String,
    request: Duration,
    pace: Duration,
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
            if let Some(why) = rpc_error_reason(&body) {
                return Err(NodeFailure::Refused(without_endpoint(&why, &self.url)));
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

struct Reader<'a> {
    node: Arc<Node>,
    store: &'a HistoryStore,
    wallet: String,
    budgets: HistoryBudgets,
    deadline: Instant,
    pinned: i64,
    rows: BTreeMap<String, TxRow>,
    years: BTreeMap<i32, YearRow>,
    cursors: Vec<CursorRow>,
    stored: usize,
    walked: usize,
}

/// What one query of the index brought.
struct Listed {
    cursor: usize,
    entries: Vec<IndexEntry>,
    /// Every transfer at or below it was listed.
    through: i64,
}

fn new_year(year: i32) -> Option<DateTime<Utc>> {
    Utc.with_ymd_and_hms(year, 1, 1, 0, 0, 0).single()
}

impl Reader<'_> {
    fn in_time(&self) -> std::result::Result<(), Stop> {
        if Instant::now() >= self.deadline {
            return Err(Stop::Because("the read used its time; another tap goes on from here".to_string()));
        }
        Ok(())
    }

    /// The first block of a UTC year, by bisection on block times; kept once found. The
    /// caller has checked that the pinned block is not before that year.
    async fn first_block(&mut self, year: i32) -> std::result::Result<i64, Stop> {
        if let Some(y) = self.years.get(&year) {
            return Ok(y.first_block);
        }
        let start = new_year(year).ok_or_else(|| Stop::Because(format!("{year} is not a year")))?;
        let (mut before, mut at_or_after) = (0i64, self.years.range(year..).next().map_or(self.pinned, |(_, y)| y.first_block));
        let first = if self.node.header_at(0).await?.2 >= start {
            0
        } else {
            while at_or_after - before > 1 {
                self.in_time()?;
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
            listed_late: 0,
            last_error: None,
        });
        self.cursors.len() - 1
    }

    /// The transfers of one query from its cursor to `end`. A refusal is kept on the
    /// cursor, which then does not move, and the other queries go on.
    async fn list(&mut self, cursor: usize, first: i64, end: i64) -> std::result::Result<Option<Listed>, Stop> {
        let c = self.cursors[cursor].clone();
        let from = first.max(c.through.saturating_add(1).saturating_sub(self.budgets.overlap_blocks));
        let mut entries: Vec<IndexEntry> = Vec::new();
        let mut key: Option<String> = None;
        for _ in 0..self.budgets.pages {
            self.in_time()?;
            let params = index_params(&self.wallet, &c.direction, &c.category, from, end, key.as_deref());
            let page = match self.node.ask("alchemy_getAssetTransfers", params).await {
                Ok(result) => parse_index_page(&result, &self.wallet, &c.direction, &c.category, (entries.last().map_or(from, |e| e.block), end)),
                Err(NodeFailure::Refused(why)) => Err(why),
                Err(f) => return Err(f.into()),
            };
            match page {
                Ok((more, next)) => {
                    entries.extend(more);
                    key = next;
                }
                Err(why) => {
                    self.cursors[cursor].last_error = Some(why);
                    self.store.save_cursor(&self.wallet, &self.cursors[cursor]).await.map_err(database)?;
                    return Ok(None);
                }
            }
            if key.is_none() {
                return Ok(Some(Listed { cursor, entries, through: end }));
            }
        }
        // More pages are left. The last block listed may go on in the next one.
        let through = entries.last().map_or(from - 1, |e| e.block - 1);
        Ok(Some(Listed { cursor, entries, through }))
    }

    async fn insert(&mut self, (row, receipt, tx): Fetched) -> std::result::Result<(), Stop> {
        self.store.insert(&self.wallet, &row, &receipt, &tx).await.map_err(database)?;
        self.rows.insert(row.tx_hash.clone(), row);
        self.stored += 1;
        Ok(())
    }

    /// Read and store `todo` (block, hash, entries), oldest first, a few at a time. What
    /// could not be stored is named in `missed`. A 429 stops the read after the same handful
    /// is stored. One transaction the node cannot give is passed over, so that it does not
    /// block those after it for ever; several in a row stop the read.
    async fn store_all(&mut self, todo: &[(i64, String, Vec<Value>)], missed: &mut Vec<Value>) -> std::result::Result<(), Stop> {
        let mut failing = 0;
        for handful in todo.chunks(self.budgets.at_once.max(1)) {
            self.in_time()?;
            if self.stored >= self.budgets.transactions {
                return Err(Stop::Because(format!("the read stored its {} transactions; another tap goes on from here", self.budgets.transactions)));
            }
            let mut tasks = tokio::task::JoinSet::new();
            for (i, (block, hash, _)) in handful.iter().enumerate() {
                let (node, hash, block, pinned) = (self.node.clone(), hash.clone(), *block, self.pinned);
                tasks.spawn(async move { (i, fetch(&node, &hash, Some(block), pinned).await) });
            }
            let mut answers = BTreeMap::new();
            while let Some(done) = tasks.join_next().await {
                let (i, answer) = done.map_err(|_| Stop::Because("a request's task stopped".to_string()))?;
                answers.insert(i, answer);
            }
            let mut stop = None;
            for (i, answer) in answers {
                let (block, hash, entries) = &handful[i];
                let why = match answer {
                    Ok(mut found) => {
                        found.0.absorb(entries);
                        self.insert(found).await?;
                        failing = 0;
                        continue;
                    }
                    Err(Miss::Because(why)) => {
                        failing = 0;
                        why
                    }
                    Err(Miss::Node(NodeFailure::Limited)) => {
                        stop = Some(Stop::Limited);
                        continue;
                    }
                    Err(Miss::Node(NodeFailure::Refused(why) | NodeFailure::Silent(why))) => {
                        failing += 1;
                        why
                    }
                };
                if failing >= FAILURES_IN_A_ROW && stop.is_none() {
                    stop = Some(Stop::Because(why.clone()));
                }
                missed.push(json!({ "tx_hash": hash, "block": block, "reason": why }));
            }
            if let Some(stop) = stop {
                return Err(stop);
            }
        }
        Ok(())
    }

    /// Sweep one year up to `end`: list, store, move the cursors. True when every query
    /// the node serves has reached `end`.
    async fn sweep(&mut self, year: i32, first: i64, end: i64) -> std::result::Result<bool, Stop> {
        let mut listed: Vec<Listed> = Vec::new();
        for direction in INDEX_DIRECTIONS {
            for category in INDEX_CATEGORIES {
                let cursor = self.cursor(year, direction, category, first);
                if self.cursors[cursor].through >= end {
                    continue;
                }
                listed.extend(self.list(cursor, first, end).await?);
            }
        }
        // One hash can be in several queries, and in one of them several times.
        let mut found: BTreeMap<(i64, String), Vec<Value>> = BTreeMap::new();
        for l in &listed {
            for e in &l.entries {
                found.entry((e.block, e.tx_hash.clone())).or_default().push(e.entry.clone());
            }
            let c = &self.cursors[l.cursor];
            let is_held = |e: &IndexEntry| self.rows.get(&e.tx_hash).is_some_and(|r| r.index_transfers.iter().any(|t| entry_key(t) == entry_key(&e.entry)));
            // Listed below the cursor now, and not held: the index had not listed it when
            // the cursor passed. A hash the cursor waits for is above it.
            let late = l.entries.iter().filter(|e| e.block <= c.through && !is_held(e)).count();
            self.cursors[l.cursor].listed_late += late as i32;
        }
        let mut todo = Vec::new();
        let mut missed: Vec<Value> = Vec::new();
        for ((block, hash), entries) in found {
            match self.rows.get_mut(&hash) {
                Some(row) if row.block == block => {
                    if row.absorb(&entries) {
                        let transfers = row.index_transfers.clone();
                        self.store.set_transfers(&self.wallet, &hash, &transfers).await.map_err(database)?;
                    }
                }
                Some(row) => missed.push(json!({
                    "tx_hash": hash, "block": block,
                    "reason": format!("the index lists it in block {block} and the stored receipt names block {}", row.block),
                })),
                None => todo.push((block, hash, entries)),
            }
        }
        let outcome = self.store_all(&todo, &mut missed).await;
        // Every cursor, whatever stopped the read: up to what it listed, and never past a
        // hash of its own that is not stored.
        let mut unstored: BTreeSet<&str> = BTreeSet::new();
        for l in &listed {
            let mut through = l.through;
            for e in &l.entries {
                if self.rows.get(&e.tx_hash).is_none_or(|r| r.block != e.block) {
                    unstored.insert(&e.tx_hash);
                    through = through.min(e.block - 1);
                }
            }
            let c = &mut self.cursors[l.cursor];
            c.through = through.max(first - 1);
            c.last_error = None;
            self.store.save_cursor(&self.wallet, c).await.map_err(database)?;
        }
        let mut y = self.years[&year].clone();
        y.backlog = unstored.len() as i32;
        missed.truncate(NOT_STORED_LISTED);
        y.not_stored = missed;
        self.save_year(y).await?;
        outcome?;
        if listed.iter().any(|l| l.through < end) {
            return Err(Stop::Because(format!("{year} has more transfers than one read lists; another tap goes on from here")));
        }
        Ok(unstored.is_empty())
    }

    /// The account at the year's edges, then the nonces nobody holds. A refusal is kept on
    /// the year: the inventory stands, and what would prove it is said to be not read.
    async fn check(&mut self, year: i32, first: i64, end: i64) -> std::result::Result<(), Stop> {
        let mut y = self.years[&year].clone();
        y.check_error = None;
        let outcome = self.check_edges(&mut y, first, end).await;
        let outcome = match outcome {
            Ok(()) => self.walk(&mut y, first, end).await,
            e => e,
        };
        let stop = match outcome {
            Ok(()) => None,
            Err(NodeFailure::Refused(why)) => {
                y.check_error = Some(why);
                None
            }
            Err(f) => Some(f.into()),
        };
        self.save_year(y).await?;
        stop.map_or(Ok(()), Err)
    }

    async fn check_edges(&mut self, y: &mut YearRow, first: i64, end: i64) -> std::result::Result<(), NodeFailure> {
        if y.nonce_start.is_none() || y.balance_start_wei.is_none() {
            (y.nonce_start, y.balance_start_wei) = if first == 0 {
                (Some(0), Some(0))
            } else {
                (Some(self.node.nonce_count(&self.wallet, first - 1).await?), Some(self.node.quantity("eth_getBalance", &self.wallet, first - 1).await?))
            };
        }
        if y.checked_block != Some(end) {
            let nonce = self.node.nonce_count(&self.wallet, end).await?;
            let balance = self.node.quantity("eth_getBalance", &self.wallet, end).await?;
            (y.checked_block, y.nonce_end, y.balance_end_wei) = (Some(end), Some(nonce), Some(balance));
        }
        Ok(())
    }

    /// For each missing nonce: the block in which the account's count passed it, and the
    /// transaction there.
    async fn walk(&mut self, y: &mut YearRow, first: i64, end: i64) -> std::result::Result<(), NodeFailure> {
        let (Some(start), Some(stop)) = (y.nonce_start, y.nonce_end) else { return Ok(()) };
        // nonce -> block, of what the wallet sent in this year.
        let mut held: BTreeMap<i64, i64> =
            self.rows.values().filter(|r| r.sent_by(&self.wallet) && r.block >= first && r.block <= end).map(|r| (r.nonce, r.block)).collect();
        let nonces: BTreeSet<i64> = held.keys().copied().collect();
        for n in missing_nonces(start, stop, &nonces, &y.nonces_without_transaction) {
            if held.contains_key(&n) {
                continue; // a transaction of the same block brought it
            }
            if self.walked >= self.budgets.nonces || self.in_time().is_err() {
                return Ok(()); // the status names what is still missing
            }
            self.walked += 1;
            // The least block whose count is above n lies between the neighbours' blocks.
            let mut low = held.range(..n).next_back().map_or(first, |(_, b)| *b);
            let mut high = held.range(n..).next().map_or(end, |(_, b)| *b);
            while low < high {
                let mid = low + (high - low) / 2;
                if self.node.nonce_count(&self.wallet, mid).await? > n { high = mid } else { low = mid + 1 }
            }
            let block = self.node.ask("eth_getBlockByNumber", json!([format!("0x{low:x}"), true])).await?;
            let Some(txs) = block.get("transactions").and_then(|t| t.as_array()) else {
                return Err(NodeFailure::Silent(format!("the node's block {low} has no list of transactions")));
            };
            let sent = |t: &&Value| t.get("from").and_then(|f| f.as_str()).is_some_and(|f| f.eq_ignore_ascii_case(&self.wallet));
            let mine: Vec<(i64, String)> = txs
                .iter()
                .filter(sent)
                .filter_map(|t| Some((records::hex_field(t, "nonce")?, t.get("hash")?.as_str()?.to_lowercase())))
                .collect();
            if !mine.iter().any(|(m, _)| *m == n) {
                // Kept for good, so not on the bisection's word alone: the count must pass n
                // in this very block, by more than the wallet's transactions in it.
                let before = if low == 0 { 0 } else { self.node.nonce_count(&self.wallet, low - 1).await? };
                let after = self.node.nonce_count(&self.wallet, low).await?;
                if before <= n && n < after && after - before > mine.len() as i64 {
                    y.nonces_without_transaction.push((n, low));
                } else {
                    y.check_error = Some(format!("nonce {n}: the node's counts at block {low} and its transactions disagree"));
                }
            }
            for (nonce, hash) in mine {
                if self.rows.contains_key(&hash) {
                    continue;
                }
                match fetch(&self.node, &hash, Some(low), self.pinned).await {
                    Ok(mut found) => {
                        found.0.found_by = "nonce_walk".to_string();
                        self.insert(found).await.map_err(|_| NodeFailure::Silent("the database did not take a row, so the read stopped".to_string()))?;
                        held.insert(nonce, low);
                    }
                    Err(Miss::Node(f)) => return Err(f),
                    Err(Miss::Because(why)) => y.check_error = Some(format!("{hash} (nonce {nonce}): {why}")),
                }
            }
        }
        Ok(())
    }

    /// Hashes this database holds from elsewhere that no query listed.
    async fn read_known(&mut self) -> std::result::Result<(), Stop> {
        for hash in self.store.known_hashes(&self.wallet).await.map_err(database)? {
            if !is_valid_tx_hash(&hash) || self.rows.contains_key(&hash) {
                continue;
            }
            self.in_time()?;
            match fetch(&self.node, &hash, None, self.pinned).await {
                Ok(mut found) if names_wallet(&found.1, &self.wallet) => {
                    found.0.found_by = "known_hash".to_string();
                    self.insert(found).await?;
                }
                // Another wallet's, or not final yet: the next read asks again.
                Ok(_) | Err(Miss::Because(_)) | Err(Miss::Node(NodeFailure::Refused(_))) => {}
                Err(Miss::Node(f)) => return Err(f.into()),
            }
        }
        Ok(())
    }

    /// Every year in order. `current` is the pinned block's year.
    async fn read_years(&mut self, first_year: i32, current: i32) -> std::result::Result<(), Stop> {
        if first_year > current {
            return Err(Stop::Because(format!("wallet_history.first_year is {first_year} and the chain is in {current}")));
        }
        let mut all_swept = true;
        let mut year = first_year;
        loop {
            self.in_time()?;
            let first = self.first_block(year).await?;
            let last = if year < current { Some(self.first_block(year + 1).await? - 1) } else { None };
            if self.years[&year].last_block != last {
                let y = YearRow { last_block: last, ..self.years[&year].clone() };
                self.save_year(y).await?;
            }
            let end = last.unwrap_or(self.pinned);
            if end >= first {
                if self.sweep(year, first, end).await? {
                    self.check(year, first, end).await?;
                } else {
                    all_swept = false;
                }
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
        if all_swept {
            self.read_known().await?;
        }
        Ok(())
    }
}

/// How one read ended.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HistoryRead {
    pub(crate) stored: usize,
    /// Why it stopped before it was done, in words. None: nothing was left to ask.
    pub(crate) stopped: Option<String>,
}

/// One bounded read, and its end saved. `wallet` is lowercase.
pub(crate) async fn read_history(client: &Client, url: &str, store: &HistoryStore, wallet: &str, first_year: i32, budgets: HistoryBudgets) -> HistoryRead {
    let node = Arc::new(Node { client: client.clone(), url: url.to_string(), request: budgets.request, pace: budgets.pace, next: Mutex::new(Instant::now()) });
    let (mut stored, mut pinned_block) = (0, None);
    let outcome: std::result::Result<(), Stop> = async {
        // Finalized: a block no reorganisation takes back, some minutes behind the head.
        let (pinned, _, at) = node.header("finalized").await?;
        pinned_block = Some(pinned);
        let mut reader = Reader {
            node: node.clone(),
            store,
            wallet: wallet.to_string(),
            budgets,
            deadline: Instant::now() + budgets.whole_read,
            pinned,
            rows: store.rows(wallet).await.map_err(database)?.into_iter().map(|r| (r.tx_hash.clone(), r)).collect(),
            years: store.years(wallet).await.map_err(database)?.into_iter().map(|y| (y.year, y)).collect(),
            cursors: store.cursors(wallet).await.map_err(database)?,
            stored: 0,
            walked: 0,
        };
        let outcome = reader.read_years(first_year, at.year()).await;
        stored = reader.stored;
        outcome
    }
    .await;
    let stopped = outcome.err().map(|s| match s {
        Stop::Limited => format!("the node limited the read (HTTP 429) after {stored} transactions were stored"),
        Stop::Because(why) => why,
    });
    let scan = ScanRow { pinned_block, last_error: stopped.clone(), last_stored: stored as i32, last_read_at: Utc::now() };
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

async fn status_body(state: &AppState, store: &HistoryStore, wallet: &str) -> Result<Value> {
    let (rows, years) = (store.rows(wallet).await?, store.years(wallet).await?);
    let (cursors, scan) = (store.cursors(wallet).await?, store.scan(wallet).await?);
    let mut body = history_status(wallet, first_year(state), &rows, &years, &cursors, scan.as_ref());
    body["reading"] = json!(state.history.reading.load(Ordering::SeqCst));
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
