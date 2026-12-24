//! Where the transaction inventory lives (#56): `wallet_transactions` and the three tables
//! of its scan. `Pg` is the worker's database; `Mem` is the same rules in memory, for
//! tests. All SQL is runtime `sqlx::query`, so `.sqlx/` does not change; it is run for
//! real by the ignored scratch-database test in `tests_history.rs`.
use crate::history::*;
use crate::*;
use serde_json::Value;

/// A place in the chain's order: (block, transaction index).
pub(crate) type ChainPlace = (i64, i32);
/// A row and, when asked for, its receipt and transaction as the node answered them.
pub(crate) type PagedRow = (TxRow, Option<(Value, Value)>);

/// The database refused the data of one row, as opposed to being out of reach. The read
/// names that transaction and goes on: one row must not hold up all the others for ever.
#[derive(Debug)]
pub(crate) struct RowRefused(String);

impl std::fmt::Display for RowRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the database refused its row ({})", self.0)
    }
}

impl std::error::Error for RowRefused {}

/// SQLSTATE classes that speak of the data and not of the server: 22 data exception, 23
/// integrity constraint, 54 program limit.
fn row_error(e: sqlx::Error) -> anyhow::Error {
    let state = e.as_database_error().and_then(|d| d.code()).map(|c| c.to_string());
    match state.filter(|c| ["22", "23", "54"].iter().any(|class| c.starts_with(class))) {
        Some(code) => RowRefused(format!("SQLSTATE {code}")).into(),
        None => e.into(),
    }
}

/// Which rows a page of GET /v1/history/transactions holds.
#[derive(Debug, Clone, Default)]
pub(crate) struct PageQuery {
    /// From this time (inclusive) to that one (exclusive).
    pub(crate) between: Option<(DateTime<Utc>, DateTime<Utc>)>,
    pub(crate) after: Option<ChainPlace>,
    pub(crate) limit: i64,
    pub(crate) raw: bool,
}

/// Run once, right after the scan row was read: a read that ends while a status is built.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct AfterScan(pub(crate) Option<Box<dyn FnOnce(&mut MemHistory) + Send>>);

#[cfg(test)]
impl std::fmt::Debug for AfterScan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AfterScan")
    }
}

#[cfg(test)]
#[derive(Debug, Default)]
pub(crate) struct MemHistory {
    pub(crate) after_scan: AfterScan,
    pub(crate) rows: Vec<(TxRow, Value, Value)>,
    pub(crate) cursors: Vec<CursorRow>,
    pub(crate) years: Vec<YearRow>,
    pub(crate) scan: Option<ScanRow>,
    pub(crate) known: Vec<String>,
    /// Hashes whose row is refused, as PostgreSQL refuses data it cannot hold.
    pub(crate) refused: std::collections::HashSet<String>,
    /// When set, every call fails: an unreadable database.
    pub(crate) unreadable: bool,
}

#[derive(Clone)]
pub(crate) enum HistoryStore {
    Pg(PgPool),
    #[cfg(test)]
    Mem(Arc<std::sync::Mutex<MemHistory>>),
}

const ROW_COLUMNS: &str = "tx_hash, block_number, block_hash, tx_index, block_time, time_source, succeeded, from_address, to_address, nonce, \
     value_wei, gas_used, effective_gas_price_wei, l1_fee_wei, operator_fee_stated, found_by, index_transfers";

fn wei(s: String, what: &str) -> Result<u128> {
    s.parse().map_err(|_| anyhow::anyhow!("{what} is not a whole number"))
}

fn row_of(r: &sqlx::postgres::PgRow) -> Result<TxRow> {
    let list: Value = r.try_get("index_transfers")?;
    Ok(TxRow {
        tx_hash: r.try_get("tx_hash")?,
        block: r.try_get("block_number")?,
        block_hash: r.try_get("block_hash")?,
        tx_index: r.try_get("tx_index")?,
        at: r.try_get("block_time")?,
        time_source: r.try_get("time_source")?,
        succeeded: r.try_get("succeeded")?,
        from: r.try_get("from_address")?,
        to: r.try_get("to_address")?,
        nonce: r.try_get("nonce")?,
        value_wei: wei(r.try_get("value_wei")?, "value_wei")?,
        gas_used: wei(r.try_get("gas_used")?, "gas_used")?,
        gas_price_wei: wei(r.try_get("effective_gas_price_wei")?, "effective_gas_price_wei")?,
        l1_fee_wei: r.try_get::<Option<String>, _>("l1_fee_wei")?.map(|s| wei(s, "l1_fee_wei")).transpose()?,
        operator_fee_stated: r.try_get("operator_fee_stated")?,
        found_by: r.try_get("found_by")?,
        index_transfers: list.as_array().cloned().ok_or_else(|| anyhow::anyhow!("index_transfers is not a list"))?,
    })
}

#[cfg(test)]
impl HistoryStore {
    pub(crate) fn mem() -> HistoryStore {
        HistoryStore::Mem(Arc::new(std::sync::Mutex::new(MemHistory::default())))
    }
}

#[cfg(test)]
fn open(m: &Arc<std::sync::Mutex<MemHistory>>) -> Result<std::sync::MutexGuard<'_, MemHistory>> {
    let t = m.lock().unwrap();
    anyhow::ensure!(!t.unreadable, "the database is unreachable (test)");
    Ok(t)
}

// Every `wallet` below is lowercase: the handlers lowercase it once.
impl HistoryStore {
    pub(crate) fn of(state: &AppState) -> HistoryStore {
        HistoryStore::Pg(state.db.clone())
    }

    /// Every stored transaction in chain order, without the two answers.
    pub(crate) async fn rows(&self, wallet: &str) -> Result<Vec<TxRow>> {
        match self {
            HistoryStore::Pg(db) => sqlx::query(&format!(
                "SELECT {ROW_COLUMNS} FROM wallet_transactions WHERE network = $1 AND wallet = $2 ORDER BY block_number, tx_index"
            ))
            .bind(HISTORY_NETWORK)
            .bind(wallet)
            .fetch_all(db)
            .await?
            .iter()
            .map(row_of)
            .collect(),
            #[cfg(test)]
            HistoryStore::Mem(m) => {
                let mut rows: Vec<TxRow> = open(m)?.rows.iter().map(|(r, _, _)| r.clone()).collect();
                rows.sort_by_key(|r| (r.block, r.tx_index));
                Ok(rows)
            }
        }
    }

    /// One page in chain order.
    pub(crate) async fn page(&self, wallet: &str, q: &PageQuery) -> Result<Vec<PagedRow>> {
        match self {
            HistoryStore::Pg(db) => {
                let raw = if q.raw { ", receipt, transaction_body" } else { "" };
                let (after_block, after_index) = q.after.unwrap_or((-1, -1));
                let rows = sqlx::query(&format!(
                    "SELECT {ROW_COLUMNS}{raw} FROM wallet_transactions \
                     WHERE network = $1 AND wallet = $2 AND (block_number, tx_index) > ($3, $4) \
                       AND ($5::timestamptz IS NULL OR block_time >= $5) AND ($6::timestamptz IS NULL OR block_time < $6) \
                     ORDER BY block_number, tx_index LIMIT $7"
                ))
                .bind(HISTORY_NETWORK)
                .bind(wallet)
                .bind(after_block)
                .bind(after_index)
                .bind(q.between.map(|b| b.0))
                .bind(q.between.map(|b| b.1))
                .bind(q.limit)
                .fetch_all(db)
                .await?;
                rows.iter()
                    .map(|r| Ok((row_of(r)?, if q.raw { Some((r.try_get("receipt")?, r.try_get("transaction_body")?)) } else { None })))
                    .collect()
            }
            #[cfg(test)]
            HistoryStore::Mem(m) => {
                let mut rows = open(m)?.rows.clone();
                rows.sort_by_key(|(r, _, _)| (r.block, r.tx_index));
                Ok(rows
                    .into_iter()
                    .filter(|(r, _, _)| q.after.is_none_or(|a| (r.block, r.tx_index) > a) && q.between.is_none_or(|(a, b)| r.at >= a && r.at < b))
                    .take(q.limit as usize)
                    .map(|(r, receipt, tx)| (r, q.raw.then_some((receipt, tx))))
                    .collect())
            }
        }
    }

    /// Store one transaction. A row that exists is left as it is.
    pub(crate) async fn insert(&self, wallet: &str, r: &TxRow, receipt: &Value, tx: &Value) -> Result<()> {
        match self {
            HistoryStore::Pg(db) => {
                sqlx::query(
                    "INSERT INTO wallet_transactions \
                        (network, wallet, tx_hash, block_number, block_hash, tx_index, block_time, time_source, succeeded, from_address, to_address, nonce, \
                         value_wei, gas_used, effective_gas_price_wei, l1_fee_wei, operator_fee_stated, found_by, index_transfers, receipt, transaction_body) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21) \
                     ON CONFLICT (network, wallet, tx_hash) DO NOTHING",
                )
                .bind(HISTORY_NETWORK)
                .bind(wallet)
                .bind(&r.tx_hash)
                .bind(r.block)
                .bind(&r.block_hash)
                .bind(r.tx_index)
                .bind(r.at)
                .bind(&r.time_source)
                .bind(r.succeeded)
                .bind(&r.from)
                .bind(&r.to)
                .bind(r.nonce)
                .bind(r.value_wei.to_string())
                .bind(r.gas_used.to_string())
                .bind(r.gas_price_wei.to_string())
                .bind(r.l1_fee_wei.map(|v| v.to_string()))
                .bind(r.operator_fee_stated)
                .bind(&r.found_by)
                .bind(Value::Array(r.index_transfers.clone()))
                .bind(receipt)
                .bind(tx)
                .execute(db)
                .await
                .map_err(row_error)?;
                Ok(())
            }
            #[cfg(test)]
            HistoryStore::Mem(m) => {
                let mut t = open(m)?;
                if t.refused.contains(&r.tx_hash) {
                    return Err(RowRefused("SQLSTATE 22P05".to_string()).into());
                }
                if !t.rows.iter().any(|(x, _, _)| x.tx_hash == r.tx_hash) {
                    t.rows.push((r.clone(), receipt.clone(), tx.clone()));
                }
                Ok(())
            }
        }
    }

    /// Replace the index's entries of a stored transaction (another query listed it too).
    pub(crate) async fn set_transfers(&self, wallet: &str, tx_hash: &str, transfers: &[Value]) -> Result<()> {
        match self {
            HistoryStore::Pg(db) => {
                sqlx::query("UPDATE wallet_transactions SET index_transfers = $4 WHERE network = $1 AND wallet = $2 AND tx_hash = $3")
                    .bind(HISTORY_NETWORK)
                    .bind(wallet)
                    .bind(tx_hash)
                    .bind(Value::Array(transfers.to_vec()))
                    .execute(db)
                    .await
                    .map_err(row_error)?;
                Ok(())
            }
            #[cfg(test)]
            HistoryStore::Mem(m) => {
                let mut t = open(m)?;
                if t.refused.contains(tx_hash) {
                    return Err(RowRefused("SQLSTATE 22P05".to_string()).into());
                }
                if let Some((r, _, _)) = t.rows.iter_mut().find(|(r, _, _)| r.tx_hash == tx_hash) {
                    r.index_transfers = transfers.to_vec();
                }
                Ok(())
            }
        }
    }

    pub(crate) async fn cursors(&self, wallet: &str) -> Result<Vec<CursorRow>> {
        match self {
            HistoryStore::Pg(db) => sqlx::query(
                "SELECT year, direction, category, through_block, listed_late, last_error, listings, listed_at, settled, unstored, listed_to_block \
                 FROM wallet_scan_cursors WHERE network = $1 AND wallet = $2",
            )
            .bind(HISTORY_NETWORK)
            .bind(wallet)
            .fetch_all(db)
            .await?
            .iter()
            .map(|r| {
                Ok(CursorRow {
                    year: r.try_get("year")?,
                    direction: r.try_get("direction")?,
                    category: r.try_get("category")?,
                    through: r.try_get("through_block")?,
                    listed_to: r.try_get("listed_to_block")?,
                    listed_late: r.try_get("listed_late")?,
                    last_error: r.try_get("last_error")?,
                    listings: r.try_get("listings")?,
                    listed_at: r.try_get("listed_at")?,
                    settled: r.try_get("settled")?,
                    unstored: serde_json::from_value(r.try_get("unstored")?)?,
                })
            })
            .collect(),
            #[cfg(test)]
            HistoryStore::Mem(m) => Ok(open(m)?.cursors.clone()),
        }
    }

    pub(crate) async fn save_cursor(&self, wallet: &str, c: &CursorRow) -> Result<()> {
        match self {
            HistoryStore::Pg(db) => {
                sqlx::query(
                    "INSERT INTO wallet_scan_cursors (network, wallet, year, direction, category, through_block, listed_late, last_error, \
                        listings, listed_at, settled, unstored, listed_to_block) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) \
                     ON CONFLICT (network, wallet, year, direction, category) DO UPDATE SET \
                        through_block = EXCLUDED.through_block, listed_late = EXCLUDED.listed_late, last_error = EXCLUDED.last_error, \
                        listings = EXCLUDED.listings, listed_at = EXCLUDED.listed_at, settled = EXCLUDED.settled, unstored = EXCLUDED.unstored, \
                        listed_to_block = EXCLUDED.listed_to_block, updated_at = NOW()",
                )
                .bind(HISTORY_NETWORK)
                .bind(wallet)
                .bind(c.year)
                .bind(&c.direction)
                .bind(&c.category)
                .bind(c.through)
                .bind(c.listed_late)
                .bind(&c.last_error)
                .bind(c.listings)
                .bind(c.listed_at)
                .bind(c.settled)
                .bind(json!(c.unstored))
                .bind(c.listed_to)
                .execute(db)
                .await?;
                Ok(())
            }
            #[cfg(test)]
            HistoryStore::Mem(m) => {
                let mut t = open(m)?;
                t.cursors.retain(|k| (k.year, &k.direction, &k.category) != (c.year, &c.direction, &c.category));
                t.cursors.push(c.clone());
                Ok(())
            }
        }
    }

    pub(crate) async fn years(&self, wallet: &str) -> Result<Vec<YearRow>> {
        match self {
            HistoryStore::Pg(db) => sqlx::query(
                "SELECT year, first_block, last_block, checked_block, balance_block, nonce_start, nonce_end, balance_start_wei, balance_end_wei, \
                        nonces_without_transaction, not_on_chain, check_error \
                 FROM wallet_scan_years WHERE network = $1 AND wallet = $2 ORDER BY year",
            )
            .bind(HISTORY_NETWORK)
            .bind(wallet)
            .fetch_all(db)
            .await?
            .iter()
            .map(|r| {
                let balance = |k: &str| -> Result<Option<u128>> { r.try_get::<Option<String>, _>(k)?.map(|s| wei(s, k)).transpose() };
                let used: Value = r.try_get("nonces_without_transaction")?;
                Ok(YearRow {
                    year: r.try_get("year")?,
                    first_block: r.try_get("first_block")?,
                    last_block: r.try_get("last_block")?,
                    checked_block: r.try_get("checked_block")?,
                    balance_block: r.try_get("balance_block")?,
                    nonce_start: r.try_get("nonce_start")?,
                    nonce_end: r.try_get("nonce_end")?,
                    balance_start_wei: balance("balance_start_wei")?,
                    balance_end_wei: balance("balance_end_wei")?,
                    nonces_without_transaction: serde_json::from_value(used)?,
                    not_on_chain: serde_json::from_value(r.try_get("not_on_chain")?)?,
                    check_error: r.try_get("check_error")?,
                })
            })
            .collect(),
            #[cfg(test)]
            HistoryStore::Mem(m) => Ok(open(m)?.years.clone()),
        }
    }

    pub(crate) async fn save_year(&self, wallet: &str, y: &YearRow) -> Result<()> {
        match self {
            HistoryStore::Pg(db) => {
                sqlx::query(
                    "INSERT INTO wallet_scan_years (network, wallet, year, first_block, last_block, checked_block, nonce_start, nonce_end, \
                        balance_start_wei, balance_end_wei, nonces_without_transaction, check_error, not_on_chain, balance_block) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14) \
                     ON CONFLICT (network, wallet, year) DO UPDATE SET \
                        first_block = EXCLUDED.first_block, last_block = EXCLUDED.last_block, checked_block = EXCLUDED.checked_block, \
                        nonce_start = EXCLUDED.nonce_start, nonce_end = EXCLUDED.nonce_end, balance_start_wei = EXCLUDED.balance_start_wei, \
                        balance_end_wei = EXCLUDED.balance_end_wei, nonces_without_transaction = EXCLUDED.nonces_without_transaction, \
                        check_error = EXCLUDED.check_error, not_on_chain = EXCLUDED.not_on_chain, balance_block = EXCLUDED.balance_block, updated_at = NOW()",
                )
                .bind(HISTORY_NETWORK)
                .bind(wallet)
                .bind(y.year)
                .bind(y.first_block)
                .bind(y.last_block)
                .bind(y.checked_block)
                .bind(y.nonce_start)
                .bind(y.nonce_end)
                .bind(y.balance_start_wei.map(|v| v.to_string()))
                .bind(y.balance_end_wei.map(|v| v.to_string()))
                .bind(json!(y.nonces_without_transaction))
                .bind(&y.check_error)
                .bind(json!(y.not_on_chain))
                .bind(y.balance_block)
                .execute(db)
                .await?;
                Ok(())
            }
            #[cfg(test)]
            HistoryStore::Mem(m) => {
                let mut t = open(m)?;
                t.years.retain(|k| k.year != y.year);
                t.years.push(y.clone());
                Ok(())
            }
        }
    }

    pub(crate) async fn scan(&self, wallet: &str) -> Result<Option<ScanRow>> {
        match self {
            HistoryStore::Pg(db) => sqlx::query("SELECT pinned_block, last_error, last_stored, last_read_at, known FROM wallet_scan_state WHERE network = $1 AND wallet = $2")
                .bind(HISTORY_NETWORK)
                .bind(wallet)
                .fetch_optional(db)
                .await?
                .map(|r| {
                    Ok(ScanRow {
                        pinned_block: r.try_get("pinned_block")?,
                        last_error: r.try_get("last_error")?,
                        last_stored: r.try_get("last_stored")?,
                        last_read_at: r.try_get("last_read_at")?,
                        known: r.try_get::<Option<Value>, _>("known")?.map(serde_json::from_value).transpose()?,
                    })
                })
                .transpose(),
            #[cfg(test)]
            HistoryStore::Mem(m) => {
                let mut t = open(m)?;
                let scan = t.scan.clone();
                if let Some(then) = t.after_scan.0.take() {
                    then(&mut t);
                }
                Ok(scan)
            }
        }
    }

    /// Save how a read ended. A read that reached no block, or not the hashes other
    /// tables hold, keeps what the one before it said of them. The time of a read is kept
    /// with its block: a failed try's time beside an older block would say that the wallet
    /// was checked up to that time.
    pub(crate) async fn save_scan(&self, wallet: &str, s: &ScanRow) -> Result<()> {
        match self {
            HistoryStore::Pg(db) => {
                sqlx::query(
                    "INSERT INTO wallet_scan_state (network, wallet, pinned_block, last_error, last_stored, last_read_at, known) VALUES ($1, $2, $3, $4, $5, $6, $7) \
                     ON CONFLICT (network, wallet) DO UPDATE SET pinned_block = COALESCE(EXCLUDED.pinned_block, wallet_scan_state.pinned_block), \
                        last_error = EXCLUDED.last_error, last_stored = EXCLUDED.last_stored, \
                        last_read_at = CASE WHEN EXCLUDED.pinned_block IS NULL AND wallet_scan_state.pinned_block IS NOT NULL \
                            THEN wallet_scan_state.last_read_at ELSE EXCLUDED.last_read_at END, \
                        known = COALESCE(EXCLUDED.known, wallet_scan_state.known)",
                )
                .bind(HISTORY_NETWORK)
                .bind(wallet)
                .bind(s.pinned_block)
                .bind(&s.last_error)
                .bind(s.last_stored)
                .bind(s.last_read_at)
                .bind(s.known.as_ref().map(|k| json!(k)))
                .execute(db)
                .await?;
                Ok(())
            }
            #[cfg(test)]
            HistoryStore::Mem(m) => {
                let mut t = open(m)?;
                let kept = t.scan.as_ref().filter(|o| s.pinned_block.is_none() && o.pinned_block.is_some());
                let (pinned_block, last_read_at) = kept.map_or((s.pinned_block, s.last_read_at), |o| (o.pinned_block, o.last_read_at));
                let known = s.known.clone().or(t.scan.as_ref().and_then(|o| o.known.clone()));
                t.scan = Some(ScanRow { pinned_block, last_read_at, known, ..s.clone() });
                Ok(())
            }
        }
    }

    /// Hashes other tables already hold for this wallet: buys, harvests, NOCK that arrived,
    /// position deposits and NFTs received. One the index did not list proves a gap in it.
    pub(crate) async fn known_hashes(&self, wallet: &str) -> Result<Vec<String>> {
        match self {
            HistoryStore::Pg(db) => Ok(sqlx::query(
                "SELECT DISTINCT CASE WHEN h ~ '^[0-9A-Fa-f]{64}$' THEN '0x' || LOWER(h) ELSE LOWER(h) END AS h FROM ( \
                    SELECT tx_hash AS h FROM accumulation_events \
                    UNION ALL SELECT tx_hash FROM harvest_events WHERE LOWER(recipient) = $1 \
                    UNION ALL SELECT tx_hash FROM accumulation_candidates WHERE LOWER(wallet) = $1 \
                    UNION ALL SELECT deposit_tx FROM tracked_positions WHERE LOWER(wallet) = $1 \
                    UNION ALL SELECT received_tx FROM position_candidates WHERE LOWER(wallet) = $1 \
                 ) k WHERE h IS NOT NULL ORDER BY 1",
            )
            .bind(wallet)
            .fetch_all(db)
            .await?
            .iter()
            .map(|r| r.try_get("h"))
            .collect::<std::result::Result<Vec<String>, _>>()?),
            #[cfg(test)]
            HistoryStore::Mem(m) => Ok(open(m)?.known.clone()),
        }
    }
}
