# Transaction inventory fixture (#56)

- `real_nonces_1256_1271.json`: real, unedited. The 16 consecutive transactions the tracked
  wallet sent on Base with nonces 1256 to 1271 (blocks 63,626,575 to 63,654,115,
  2026-11-29), each as `eth_getTransactionByHash` and `eth_getTransactionReceipt` answered,
  with `eth_getBalance` before and after each block and `eth_getTransactionCount` at both
  ends. Read from `https://base-rpc.publicnode.com` on 2026-12-23. Six of them (1259, 1261,
  1263, 1264, 1267, 1270) were in none of the earlier receipt sweeps and were found by
  bisecting the transaction count. 1261 failed. 1264 and 1265 share a block.

There is no recorded page of `alchemy_getAssetTransfers` here: it needs the operator's key.
`tests_history.rs` assembles those pages from the receipts above, in the shape Alchemy
documents and `../fills/alchemy_getAssetTransfers_nock_in.json` (real) shows. It also alters
real transactions to make an unsolicited token, a moved receipt and an earlier year; each
such place says so.
