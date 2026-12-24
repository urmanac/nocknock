-- The wallet's transactions on Base (#56, for the cross-check of #186 and the records of
-- #188), and the other tables v0.13.0 needs. One migration for the release: deploys are
-- forward-only, so later steps of the release fill these tables and add none.
--
-- Rebuildable: every row is read from the chain again by POST /v1/history/backfill after a
-- loss. Nothing here is an operator's entry, except when a parameter was first seen.
--
-- Vocabulary columns (time_source, found_by, direction, category) are checked in code, not
-- by a CHECK constraint, so a later release can add a value without a migration.
-- Amounts in wei and gas are decimal strings, as every uint in this database is.

-- One row per transaction the wallet took part in, failed ones included: they cost gas.
-- The two node answers are stored whole; the columns are read from them once, for the
-- status route and for paging. No class, record or value in dollars is stored.
CREATE TABLE IF NOT EXISTS wallet_transactions (
    network TEXT NOT NULL DEFAULT 'base',
    wallet TEXT NOT NULL,
    tx_hash TEXT NOT NULL,
    block_number BIGINT NOT NULL,
    block_hash TEXT NOT NULL,
    tx_index INTEGER NOT NULL,
    block_time TIMESTAMPTZ NOT NULL,
    -- 'receipt_logs' (blockTimestamp of the receipt's logs) | 'transaction' | 'header'
    time_source TEXT NOT NULL,
    -- The receipt's status: false is a transaction that failed and still paid its fee.
    succeeded BOOLEAN NOT NULL,
    from_address TEXT NOT NULL,
    -- NULL when the transaction created a contract.
    to_address TEXT,
    -- The sender's nonce. The wallet's own nonces, 0 to the account's count, prove that
    -- no transaction it sent is missing.
    nonce BIGINT NOT NULL,
    value_wei TEXT NOT NULL,
    gas_used TEXT NOT NULL,
    effective_gas_price_wei TEXT NOT NULL,
    -- What Base charges for posting to L1 (receipt l1Fee). NULL when the receipt states
    -- none: the fee is then not known, never zero.
    l1_fee_wei TEXT,
    -- The receipt states an operator fee other than zero. Base states none today; were it
    -- to, the fee is said to be not computed rather than understated.
    operator_fee_stated BOOLEAN NOT NULL DEFAULT FALSE,
    -- 'index' (the node's transfer index) | 'nonce_walk' (the index did not list it) |
    -- 'known_hash' (this database held the hash and the index did not list it)
    found_by TEXT NOT NULL,
    -- The index's own entries for this transaction and wallet. They are the only record of
    -- ETH paid to the wallet inside a contract call: a receipt does not show it.
    index_transfers JSONB NOT NULL DEFAULT '[]',
    receipt JSONB NOT NULL,          -- eth_getTransactionReceipt, the result as answered
    transaction_body JSONB NOT NULL, -- eth_getTransactionByHash, the result as answered
    fetched_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (network, wallet, tx_hash)
);
CREATE INDEX IF NOT EXISTS idx_wallet_transactions_order ON wallet_transactions (network, wallet, block_number, tx_index);

-- One cursor per UTC year, direction and category of the transfer index.
CREATE TABLE IF NOT EXISTS wallet_scan_cursors (
    network TEXT NOT NULL DEFAULT 'base',
    wallet TEXT NOT NULL,
    year INTEGER NOT NULL,
    direction TEXT NOT NULL,   -- 'to' | 'from'
    category TEXT NOT NULL,    -- 'external' | 'internal' | 'erc20' | 'erc721' | 'erc1155'
    -- Every transfer this query lists at or below it is stored.
    through_block BIGINT NOT NULL,
    -- The furthest block a listing has reached. Beyond through_block while a hash that is
    -- not stored holds that back.
    listed_to_block BIGINT NOT NULL,
    -- Transfers the index listed only after the cursor had passed their block.
    listed_late INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    -- How often it was listed to the end of its blocks, and the time of the finalized block
    -- the last such listing was read at.
    listings INTEGER NOT NULL DEFAULT 0,
    listed_at TIMESTAMPTZ,
    -- The year is closed, and a second whole listing a day or more after its end brought
    -- nothing new. Until then a read lists it again.
    settled BOOLEAN NOT NULL DEFAULT FALSE,
    -- [{tx_hash, block, reason, unlisted, absent}]: listed and not stored. Reason null: not
    -- asked for yet. Unlisted: the last listing of its blocks left it out. Absent: one read
    -- found neither a receipt nor the hash in its block.
    unstored JSONB NOT NULL DEFAULT '[]',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (network, wallet, year, direction, category)
);

-- One UTC year of blocks, and what the chain says the wallet's account was at its edges.
CREATE TABLE IF NOT EXISTS wallet_scan_years (
    network TEXT NOT NULL DEFAULT 'base',
    wallet TEXT NOT NULL,
    year INTEGER NOT NULL,
    first_block BIGINT NOT NULL,
    last_block BIGINT,         -- NULL while the year is still open
    -- eth_getTransactionCount and eth_getBalance before the first block, and at these two:
    -- the count at checked_block, the balance at balance_block. The node can give one and
    -- not the other.
    checked_block BIGINT,
    balance_block BIGINT,
    nonce_start BIGINT,
    nonce_end BIGINT,
    balance_start_wei TEXT,
    balance_end_wei TEXT,
    -- [[nonce, block]]: an EIP-7702 authorization the wallet signed used it there, and no
    -- transaction the wallet sent.
    nonces_without_transaction JSONB NOT NULL DEFAULT '[]',
    -- [[tx_hash, block]]: the index listed it there once and then no longer, and two reads
    -- found no receipt for it and the block, read whole, without it. No longer waited for,
    -- but each read asks for its receipt again; one that is stored after all counts no more.
    not_on_chain JSONB NOT NULL DEFAULT '[]',
    check_error TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (network, wallet, year)
);

CREATE TABLE IF NOT EXISTS wallet_scan_state (
    network TEXT NOT NULL DEFAULT 'base',
    wallet TEXT NOT NULL,
    pinned_block BIGINT,       -- the finalized block the last read stopped at
    last_error TEXT,           -- what the last read left undone, in words
    last_stored INTEGER NOT NULL DEFAULT 0,
    last_read_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    -- {checked_to_block, not_stored: [{tx_hash, reason}]}: the hashes other tables hold,
    -- when they were last compared, and those not stored (reason null: not asked for yet).
    -- NULL: never.
    known JSONB,
    PRIMARY KEY (network, wallet)
);

-- The pool's last Swap log before a withdrawal: the price of the principal-only reading
-- (#188). Filled by a later step of v0.13.0.
CREATE TABLE IF NOT EXISTS pool_price_evidence (
    network TEXT NOT NULL DEFAULT 'base',
    pool_id TEXT NOT NULL,
    tx_hash TEXT NOT NULL,     -- the withdrawal it prices
    swap_log JSONB,            -- NULL until found
    searched_from_block BIGINT NOT NULL,
    searched_to_block BIGINT NOT NULL,
    last_error TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (network, pool_id, tx_hash)
);

-- When this database first saw each operator parameter at each value (#196). Filled by a
-- later step of v0.13.0.
CREATE TABLE IF NOT EXISTS parameter_seen (
    name TEXT NOT NULL,
    value TEXT NOT NULL,       -- canonical JSON; 'null' when unset
    first_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (name, first_seen_at)
);
