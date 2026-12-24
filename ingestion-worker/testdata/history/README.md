# Transaction inventory fixture (#56)

- `real_nonces_1256_1271.json`: real, unedited. The 16 consecutive transactions the tracked
  wallet sent on Base with nonces 1256 to 1271 (blocks 63,626,575 to 63,654,115,
  2026-11-29), each as `eth_getTransactionByHash` and `eth_getTransactionReceipt` answered,
  with `eth_getBalance` before and after each block and `eth_getTransactionCount` at both
  ends. Read from `https://base-rpc.publicnode.com` on 2026-12-23. Six of them (1259, 1261,
  1263, 1264, 1267, 1270) were in none of the earlier receipt sweeps and were found by
  bisecting the transaction count. 1261 failed. 1264 and 1265 share a block.

- `real_eip7702_block_74429853.json`: real. One type 0x4 transaction of Base block
  74,429,853 that has nothing to do with the tracked wallet, as `eth_getBlockByNumber`
  answered, and `accounts`: the signer of each of its three authorizations with
  `eth_getTransactionCount` at the block before and at the block. Each count passed the
  authorization's nonce there. Read from `https://base-rpc.publicnode.com` on 2026-12-23. The
  addresses were recovered by `authorization_signer`; the node's counts, and the delegation
  code each account carries, confirm them.

- `card_*.json`: what `GET /v1/history/status` and `POST /v1/history/backfill` answer in each
  state the dashboard's card shows (#232), written by the worker's own handlers in
  `src/tests_history_card.rs` after reads of the local test node, and pinned there. The
  dashboard's tests read these files (`frontend/src/inventory.fixture.ts`), so there is no
  copy. The transactions are the sixteen above with their nonces altered to 0 to 15, and the
  made ones each test names; `last_read_at` and the time of a failed try are fixed. After an
  intended change:
  `NOCKNOCK_BLESS_HISTORY=1 SQLX_OFFLINE=true cargo test tests_history::card`, review the
  diff, then run the frontend's tests.

There is no recorded page of `alchemy_getAssetTransfers` here: it needs the operator's key.
`tests_history.rs` assembles those pages from the receipts above, in the shape Alchemy
documents and `../fills/alchemy_getAssetTransfers_nock_in.json` (real) shows. It also alters
real transactions to make an unsolicited token, a moved receipt and an earlier year; each
such place says so.
