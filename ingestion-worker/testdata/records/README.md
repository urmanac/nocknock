# Record fixtures (#188)

Real chain data for the position records. Nothing here is edited or invented.

- `receipt_0x<10 hex>.json` (97 files): the `result` of `eth_getTransactionReceipt` for one
  transaction on Base, read by hash from `https://base-rpc.publicnode.com` on 2026-12-23.
  The file name holds the first ten hex characters of the transaction hash; the whole hash
  is the receipt's `transactionHash`. 90 were sent by the tracked wallet. Seven were sent by
  other addresses: five NOCK swaps, and the mint and exit of the Aero manager's NFT #6991992,
  whose id the wallet's Uniswap v3 position shares. A receipt can be read again by hash at
  any age. 96 are the receipts of the build plan's Appendix A. The other is
  `receipt_0xdb652beb10.json`, the withdrawal of #3372643 in block 71,454,846, which the
  plan missed.
- `swap_logs.json`: six raw `Swap` logs of the Uniswap v4 USDC/NOCK 3% pool, each the pool's
  last swap before a ladder withdrawal. They are cut unedited from an `eth_getLogs` scan of
  the same node on 2026-12-23. The file is assembled from those logs; it is not one answer
  of the node.
- `eth_getLogs_swaps_<from>_<to>.json` (three files): the node's whole answer to one
  `eth_getLogs` for that pool's `Swap` logs over the 45,000 blocks that end at a two-sided
  withdrawal, recorded on 2026-12-23. The public node refuses logs older than about 31 days,
  so these cannot be recorded there again.
- `golden_range_records.json`: written by `tests_records_range.rs`, not read from the chain.
  #3163450 reads as open in it because its withdrawals are not among these receipts. It was
  minted before the opening basis, so it is listed and never counted.

The mint of NFT #3163450 is not here: its receipt is in
`../position_detect/chain_fixture.json`.
