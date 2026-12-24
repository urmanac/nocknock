# Harvest ledger reconciliation, 2026-12-23

*A record for the operator and their CPA of what the tax export was missing, how that was
found, what was added, and what is still not in it. It states facts and gives no tax
advice. At the time of writing nothing for tax year 2026 has been filed. Tracking issue:
#222. The tables were generated from the saved answers of the worker, the exports taken
before and after, and the receipts; the raw files are on the operator's workstation, not in
this repository.*

## What was wrong

`GET /v1/tax/export` lists the claims recorded with `POST /v1/execute/record-harvest`, and
nothing else. A claim made in the Uniswap or Aero app is not in it until someone records it,
and nothing compared the ledger with the chain. On 2026-12-23 it held 18 transactions and
$42.11 of income. Its only AERO row was the claim of 2026-11-17; every later AERO claim was
missing.

## Method

- Wallet `0xeE114cC97eC5adeB34bA5645e315B497D8487a45` on Base. Every USDC, NOCK, WETH and
  AERO transfer into it in blocks 61,068,415 to 74,418,415 (about 2026-11-23 03:20 to
  2026-12-24 01:00 UTC), read with `eth_getLogs` in 268 windows from a public node with no
  failed window, then each transaction's receipt by hash.
- For the time before that, the worker's own list of incoming NOCK transfers, which reaches
  back to 2026-11-14.
- Each claim found was recorded through `record-harvest`. The worker reads the receipt from
  the chain, takes returned principal out, and prices each token at the claim's block.
- Checked afterwards: every row's date is its block's time; every AERO amount equals the
  receipt's; every row has a USD value; the 35 rows already in the ledger did not change.

## Before and after

| | Before | After |
|---|---|---|
| Transactions | 18 | 66 |
| Rows (one per token per transaction) | 35 | 90 |
| Income, USD at each claim's block | $42.11 | $100.53 |
| AERO | 17.654015228100787903 ($7.75) | 151.421730989079348228 ($57.14) |
| NOCK | 1208.2385606410211743 ($15.21) | 1669.4649814420467688 ($20.78) |
| USDC | 12.095112 ($12.09) | 13.400607 ($13.40) |
| WETH | 0.003008798242953177 ($5.24) | 0.003221102394525183 ($5.61) |
| ETH | 0.000999503373414842 ($1.82) | 0.002186084790172882 ($3.60) |

48 transactions and 55 rows were added, worth $58.4250 at their blocks.

## The 48 transactions recorded on 2026-12-23

Times are UTC block times. USD is the value at the claim's block, per token: USDC at $1,
NOCK at the worker's stored price nearest the block time, ETH and WETH from the ETH price
pool, AERO from the AERO price pool.

| # | Block time (UTC) | Block | Transaction | Platform | Received | USD |
|---|---|---|---|---|---|---|
| 1 | 2026-11-14 21:19:30 | 57503975 | `0x8f0b3cbb7669831181cabf9c3db8932780e0ac118a77f0834a86ee1756c78228` | uniswap-v4 | 0.025169 USDC<br>18.8069029912843037 NOCK | 0.0252<br>0.2042 |
| 2 | 2026-11-14 21:19:58 | 57504113 | `0x1d5660018d280d320e6c07aa4edf292dcde0f6425627623499047f7857a374b1` | uniswap-v3 | 0.000212304151572006 WETH<br>33.7767545239314948 NOCK | 0.3759<br>0.3668 |
| 3 | 2026-11-17 23:14:58 | 58834616 | `0x08362a713458ab6b8d9fb7cafa4a0ba92baaed41ca10263390c9fc6732dec893` | uniswap-v4 | 0.516842 USDC<br>28.6673622038527043 NOCK | 0.5168<br>0.4379 |
| 4 | 2026-11-23 04:00:17 | 61080207 | `0x6f0ea2203e81029d3a603050884d6684b231a41eb6f64dfda1b02d33258c5f93` | aerodrome-cl | 1.956338988892877376 AERO | 0.8343 |
| 5 | 2026-11-23 04:00:34 | 61080293 | `0x2b723be5d4cedd00bf2793a200b847d6af5f143cfeeed294c1eb4ca0111aefc6` | aerodrome-cl | 3.251714378448160151 AERO | 1.3868 |
| 6 | 2026-11-23 04:00:50 | 61080373 | `0x77aefb210576134eafa026f9f48d7f4205b674adcd9eb30236495311c410a0ce` | aerodrome | 2.05054480358017573 AERO | 0.8745 |
| 7 | 2026-11-24 18:55:00 | 61780622 | `0x1125481eb9b2397d248f526c2bd2400643b4d7cb2fa7a93bd6ee684f2bc06368` | uniswap-v4 | 0.118258 USDC<br>118.7080521493929729 NOCK | 0.1183<br>1.7138 |
| 8 | 2026-11-25 19:02:49 | 62214967 | `0x9abb6de388726cec745ebb3a0f2cb87488df3455e6f34606a8f8241243accdbf` | aerodrome-cl | 6.441273045205373724 AERO | 2.5787 |
| 9 | 2026-11-27 02:37:28 | 62783366 | `0x6384cffedbe6613b89fb86011d5a04783cbef67cfcb90b3d1a6b1f64b31d66c1` | aerodrome-cl | 2.798960678857081122 AERO | 1.1473 |
| 10 | 2026-11-27 02:39:48 | 62784063 | `0x2b4c988f57c90c0d8e6a882a8d0006c0942440f9e97225787a46e0b3536a17ea` | aerodrome-cl | 1.470520968414431289 AERO | 0.6028 |
| 11 | 2026-11-29 01:30:19 | 63627221 | `0xc1cfa45d5f2d8f68f48fc88a9a3b5e323e2b3cf1b97e1fe06bb8160219fc9177` | uniswap-v4 | 0.323383 USDC<br>70.8201137524384799 NOCK | 0.3234<br>0.9372 |
| 12 | 2026-11-29 01:31:26 | 63627553 | `0x7837edf13506274fce4e5d468c923f731c475e1e5e15b44b515ebb46119ab4ca` | uniswap-v3 | 0.00019490187296183 ETH<br>0.321843 USDC | 0.3195<br>0.3218 |
| 13 | 2026-11-29 01:33:34 | 63628193 | `0x33b5e93bdf97e4174519068f139da87fbd66852af242800f923323a16c6d577d` | aerodrome-cl | 0.905118682101680564 AERO | 0.3419 |
| 14 | 2026-11-29 01:34:27 | 63628457 | `0x78f96f8cbe620c2cef52949b0a84d15d60fddf64fb03fa19243824ebebf69cec` | aerodrome-cl | 0.000027900256161033 AERO | 0.0000 |
| 15 | 2026-12-02 04:09:21 | 64970930 | `0x9bf1b11138f9e02cab487fa736ede9810cb35df6fa77638c03774441c1b797d1` | aerodrome-cl | 8.970658675298416435 AERO | 3.5195 |
| 16 | 2026-12-02 04:09:34 | 64970995 | `0x543c6ac77e329666bf9eba2e6075dc399f1fb982a80f549481bcef19fe7d691e` | aerodrome-cl | 7.166009018979770627 AERO | 2.8115 |
| 17 | 2026-12-03 13:52:09 | 65577769 | `0x341354cf3e8549d6108f098cb2391e4c4e7cb974f296a746f6559e1d0f54ff6d` | aerodrome-cl | 4.175397214550476948 AERO | 1.5059 |
| 18 | 2026-12-03 13:52:22 | 65577833 | `0x1a48346c248f7cc94ecf18b544c75c9b8e8cc695d85a9a53cf07cc4e9e69e750` | aerodrome-cl | 0.295874741493536583 AERO | 0.1067 |
| 19 | 2026-12-03 13:52:32 | 65577883 | `0x603f15f2a2892b778367162b74bd2810184705ddecb9bd43b9f08498adcabfce` | aerodrome-cl | 4.938554325479406419 AERO | 1.7812 |
| 20 | 2026-12-04 00:57:23 | 65777341 | `0xffccd305f64a49088825c0a49429c633a7b0a8394e99076d6e60c69443fd60ea` | aerodrome-cl | 11.238181535505243427 AERO | 4.1641 |
| 21 | 2026-12-04 22:18:44 | 66161745 | `0x0821c62ec102fd7ccf6103978724eecbb32c674db1f9e3aa075e4628b14fb8ef` | aerodrome-cl | 0.586842382810668364 AERO | 0.1988 |
| 22 | 2026-12-05 18:16:10 | 66520976 | `0x80f3278afebaa35d4302fe277193d42b5b0c70eacc05b6579da4d847c37fd4a5` | aerodrome-cl | 3.012847351876295108 AERO | 0.9221 |
| 23 | 2026-12-05 18:16:44 | 66521142 | `0x559fea54f16da93693bad78553f22b017c72b94ba378be4912187784abec3632` | aerodrome-cl | 1.528978845107503658 AERO | 0.4680 |
| 24 | 2026-12-07 00:13:00 | 67060024 | `0x3503f3d898ab601a8c7fe2922d2581106d91193495b88a727a4d5a67ddae6b5d` | aerodrome-cl | 0.010656259314203126 AERO | 0.0035 |
| 25 | 2026-12-07 00:13:13 | 67060091 | `0x66bcf980f6b795a5388bb74aa2a1260b522ad7dfa83247d870a9371c9756e335` | aerodrome-cl | 3.428162402388744478 AERO | 1.1174 |
| 26 | 2026-12-07 00:13:28 | 67060165 | `0x0dfdf929a3e21d7355ad2dd981eaa1fb57d6390b87a5a82d7aaf0b5820db9151` | aerodrome-cl | 3.419924807478189045 AERO | 1.1147 |
| 27 | 2026-12-07 01:28:20 | 67082625 | `0xdf0efe5227dfa38ef060cf631fb1add7848b4cc0645f384cf5461e1963f756b1` | aerodrome-cl | 1.614054700085962871 AERO | 0.5261 |
| 28 | 2026-12-09 03:10:11 | 67977177 | `0xd705c6ecd383a4c9a9491e2001ff1717671f74521e0d1d8d5a0fb4e5c4d70c04` | aerodrome-cl | 6.947092942955723662 AERO | 2.1259 |
| 29 | 2026-12-09 14:56:08 | 68188966 | `0xc9bc37f1a010a49d7a2a55219aecb17dbe5d5bace5d8d3083a4d8f2ea1a629a7` | aerodrome-cl | 1.71080685479657317 AERO | 0.5879 |
| 30 | 2026-12-11 13:49:06 | 69032855 | `0xa0e48dc31913df2a4bcafa9555c26d32802656d6116f064f816446f1b1eea70c` | aerodrome-cl | 3.167062035204255058 AERO | 1.0528 |
| 31 | 2026-12-11 13:49:21 | 69032931 | `0xcdeedcce5a5b8f8efadc62201cf61b29e17f5754f7d9829de5c9148ad82b1469` | aerodrome-cl | 5.395374126444894032 AERO | 1.7935 |
| 32 | 2026-12-13 01:45:20 | 69679725 | `0xc3c848672ff101e5f802034a427d737ea5631c9d1f31d16b6f976b2f62d513f4` | aerodrome-cl | 0.192989752912419945 AERO | 0.0664 |
| 33 | 2026-12-13 01:45:59 | 69679919 | `0xd024f5a1f422eba9c8895410536d92d2869cd0b9bd93242713bdfb9e74a1cf39` | aerodrome-cl | 1.173205277495549985 AERO | 0.4039 |
| 34 | 2026-12-13 01:46:19 | 69680020 | `0xea7d1f843e122409ed44fba86b3334954cd781d16a9dd61f9ddfeacb6bf63e36` | aerodrome-cl | 0.07760487569415906 AERO | 0.0267 |
| 35 | 2026-12-13 03:19:44 | 69708044 | `0x233aac786abe90d6d29327a87d488943d4b749db5d11a1554f7b164a122d2098` | aerodrome-cl | 1.907580718050232081 AERO | 0.6599 |
| 36 | 2026-12-15 03:38:41 | 70577730 | `0xb02a60379fd3670b88736f930bb6c690a3861981fed41e09626f3123587a6d1d` | aerodrome-cl | 5.012931897043438899 AERO | 1.5924 |
| 37 | 2026-12-15 20:43:58 | 70885315 | `0x127e32646ff1f0a3d46de462e9e3be9cb767304ce56ce30c9e09f88effd340d6` | aerodrome-cl | 1.704374899480125801 AERO | 0.5579 |
| 38 | 2026-12-16 21:28:22 | 71330633 | `0x16fc1dae99abe1df0aba22b4dc7bddfaf7f082c37e33094ea83929670a6835d1` | aerodrome-cl | 3.116477595928014089 AERO | 1.0099 |
| 39 | 2026-12-19 18:44:57 | 72577609 | `0x296ef1fa076d69472d5407d7c660e4810bd8ef8540ec5faae61c084d7bf68b8c` | aerodrome-cl | 1.03473024087336869 AERO | 0.4132 |
| 40 | 2026-12-19 18:45:13 | 72577688 | `0xced8633e7ff57116926f4673356dfdedd2ec13edad862404320fd2e52c90946d` | aerodrome-cl | 8.090928823235691475 AERO | 3.2307 |
| 41 | 2026-12-19 19:26:21 | 72590029 | `0xcc506eccb6196748e1415839dc8fbc17a53f1affbb1d2e216571d9c8bf9d0845` | aerodrome-cl | 7.260739728895701604 AERO | 2.8992 |
| 42 | 2026-12-19 19:27:29 | 72590371 | `0x0efd61a3325a7f80ac2a60b25a88a4f9ca7a8493116c2601b9e9f3bb95c42be6` | aerodrome-cl | 5.521025146667753121 AERO | 2.2045 |
| 43 | 2026-12-20 02:03:42 | 72709235 | `0x47fdf30e8de4e00eb6e7de1fd8e09bdc73749799cdc8fe83bf674c1058169b54` | aerodrome-cl | 3.939588369235208356 AERO | 1.6352 |
| 44 | 2026-12-20 02:04:19 | 72709420 | `0x5ac881beb17a51f6b014f5b975ef983d4f2700b3872ff58bcbe533e13f15cdd2` | aerodrome-cl | 0.000686255426358278 AERO | 0.0003 |
| 45 | 2026-12-22 14:59:43 | 73806041 | `0xbc4e39731c09f50a35959be95016ad73aeffd87f3b9c315d3bea49cb93bcedd5` | aerodrome-cl | 1.343957142555404788 AERO | 0.5088 |
| 46 | 2026-12-22 14:59:54 | 73806096 | `0xb90c1040b2faaaff1d3f3413b8d1b210f1e15e9a27cb38d446f78a8449ba9955` | aerodrome-cl | 6.909917371959330153 AERO | 2.6161 |
| 47 | 2026-12-22 15:00:44 | 73806344 | `0x9c31e3e2c997b27e8e41a76d0e45fba12564171cd636bd16b44599fa083cf064` | uniswap-v3 | 0.00099167954379621 ETH<br>176.2829161968995291 NOCK | 1.4609<br>1.7701 |
| 48 | 2026-12-23 23:16:39 | 74387117 | `0x75d2805d06fec5a8db1649b7a878add270075e39aaf291402d2b070600c2dcd5` | uniswap-v3 | 14.1643189832261098 NOCK | 0.1422 |

## Refused that day, and not in the totals above

### 1. AERO paid inside a transaction that also moves liquidity

Eight transactions, 7.119379259437577484 AERO. `record-harvest` refused each whole transaction
because the rest of it is returned or added liquidity. The AERO in them is stated by the
gauge's own claim event and minted to the wallet for the same amount. With the change that
carries this record (#222, first half) the worker books that AERO alone and names every leg
it left out. The eight had not been recorded when this was written: that needs the new
version deployed.

| Block time (UTC) | Transaction | What else it does | AERO |
|---|---|---|---|
| 2026-11-29 01:39:44 | `0xd943595402aaa90ee31832b307984a60b7ce6003d96dd62425294d2277a1af75` | basic pool withdrawal | 1.597185512980669779 |
| 2026-12-02 04:13:22 | `0x949521f56edd52cb0017b227540d25b2fcad98af4fc3efae678a1c927d249168` | bet top-up | 0.006567125191719233 |
| 2026-12-02 04:14:53 | `0xffb5af2dceebbd5429d5a33410b1918b5dbd289be97e68ceb9e0e9f7c5a5573e` | bet top-up | 0.00856890295257134 |
| 2026-12-03 13:56:02 | `0x3523b7d8ca82ad4f80d75f3716fc4817716a716e42ab70fe1f2bfa9c8a0fb137` | basic pool withdrawal | 0.870617128177908435 |
| 2026-12-05 18:15:15 | `0x048b5120f8e20b49f9de84a308292fac448ae69774c365c3958533487cad7479` | basic pool withdrawal | 0.232725246044984013 |
| 2026-12-13 03:35:42 | `0x273556a5c57ef5e1ba2571349128b61f77e913c3e2b9ee5091debf8e295dd415` | basic pool withdrawal | 2.300881789222782621 |
| 2026-12-16 22:08:02 | `0x3145a6d254478e6e6dae76bf66c00a87739879cac79a522c02346c2e7cc40e2d` | basic pool withdrawal | 0.514032379542428419 |
| 2026-12-23 23:19:24 | `0xac295320f3bd065ed7fbe138b9d5fad3b8d98f586161be073676b3fda61bda3f` | basic pool withdrawal | 1.588801175324513644 |

### 2. Fees paid out inside a Uniswap v4 withdrawal

Fifteen withdrawals. Twelve carry fees as well as principal, about 2.56 USDC and 3,057 NOCK
in all (exact figures per transaction: the addendum at the end). That figure is an estimate made outside the worker for #222 (principal computed from
the liquidity, the ticks and the pool's last swap before each withdrawal); it is not in the
ledger. On the day of the reconciliation the worker refused all fifteen with
`PRINCIPAL_NOT_SEPARABLE`, because the event of a v4 withdrawal states no amounts. The change
described in the addendum computes the split and ends that refusal for them. This is the second
half of #222.

| Block time (UTC) | Transaction |
|---|---|
| 2026-11-24 01:22:24 | `0xf0841e90781ca39faaf1e5f2c7c42f914d9a78d54195f560cf4e08a97803fca2` |
| 2026-11-25 19:01:06 | `0xf3a561a72f674645b204d98b228a89cdaf1dc5b56b616d490271c5bc8f9992e4` |
| 2026-11-29 01:28:10 | `0x77fbba67cf53ac18902c36799044620dfd2fef283d8a5de4bd76f05168f8e726` |
| 2026-11-29 01:38:06 | `0x762510cfb1534389abc2ef095509ca49c2613d6781b977fad56cd9d4e159c76b` |
| 2026-12-03 13:56:21 | `0xace312a9459a0d9b87d76f2162e090a32f203b48a85c3bd0333fe9b477f36b82` |
| 2026-12-04 22:19:38 | `0x3e392c317c2f9884f90414f037ff9b38566639241234869a0aec1a5a92e824da` |
| 2026-12-05 18:14:18 | `0x2015866362dadbdf691a6650e4c7a33bfb86701e714a82a32e5ca1e86e0d4e18` |
| 2026-12-13 03:36:26 | `0x2ae5e0ada7b1096aa2477cef2ca7178688b532eac6a6b55d7006bfc528c2a2f1` |
| 2026-12-15 22:49:53 | `0x3aa1bdbd64cbcb7674f68c5fed96e6f839b250157d66a394e87a3516d7fe20e2` |
| 2026-12-15 22:53:47 | `0xbe63b082c88af0fe671594bc02ef43b5e401112842c4564e0ed3c653f899fdfc` |
| 2026-12-16 17:52:17 | `0xa6b3330258174d6eaf364e9503d56283b18dc11af84e1b52042ff8b0876a6f7b` |
| 2026-12-16 22:07:19 | `0xbcede2a14e2bdf59b0b274edf80c61450da10eddc2fe44acc43ce3a3f218e3ef` |
| 2026-12-17 04:22:24 | `0xdb652beb1058e36cbea255790803c6feeeea409776d0cfffcffc41ac99ec6ed2` |
| 2026-12-19 00:48:44 | `0xb27ecf58858dfa2ca27a297e115bfac4926f629cd2294f496364e2499ca2e4da` |
| 2026-12-23 23:20:22 | `0x9de8ae8897f8ac46269b3b02be0ff906b08c8ce84d8a9f0c39d4568e599ce4e2` |

## What this reconciliation does not cover

- **Fees netted into a deposit.** When liquidity is added to an open Uniswap v4 range, the pool
  takes the fees the range had earned off what the wallet pays. Nothing is sent to the wallet, so
  the method above, which reads transfers into it, cannot see them, and on the day of the
  reconciliation `record-harvest` refused the transaction (`NOT_A_CLAIM`). Two such deposits in the period netted 0.507962 USDC and
  29.4971011263748511 NOCK, and there were earlier ones. None of it is in the ledger. The second
  addendum lists them; #229 tracks them.
- **Claims before about 2026-11-23 that paid no NOCK.** The public node does not serve logs
  that old, and the worker's own list holds NOCK transfers only.
- **Anything before NockNock started on 2026-11-13**, the rest of 2026 included (#56, #186).
- **Disposals.** The export is an income ledger and has never listed sales. In the window the
  wallet sold AERO in 8 swaps for USDC or NOCK (92.603237720371026134 AERO in
  all), and it made other swaps.
- **Koinly's own import.** Whether Koinly already imported the same transactions from the
  wallet was not checked. If it did, importing this export as well could count them twice.

## The dates of the rows

Before the change that carries this record, `record-harvest` dated a row by the time of
recording when the block's time could not be read (#218). It had not happened to any stored
row: the dates of all 66 transactions, the 18 earlier ones included, were compared with
their blocks' times read from the chain and are equal. Such a claim is now refused (503
`RPC_UNAVAILABLE`) and nothing is recorded.

## Addendum, 2026-12-23: the fees inside the Uniswap v4 withdrawals, computed

This replaces the estimate in "Fees paid out inside a Uniswap v4 withdrawal" above, and the
refusal described there. The change
that carries this addendum (#222, second half) lets the worker compute the principal of a v4
USDC/NOCK withdrawal, so `record-harvest` can book the fees alone. **None of these fees had been
recorded when this was written:** that needs the version with this change deployed, and each
transaction sent to `record-harvest`. The totals under "Before and after" do not include them.

Over the fifteen withdrawals the fees are 2.555798 USDC and 3057.2772305530460147 NOCK. Twelve
carry fees. Three pay principal only, equal to it in both tokens to the last raw unit.

How each was computed:

- Principal is what the pool returns for the withdrawn liquidity on its ticks at the pool's
  price, rounded down as the pool rounds it. The price is the one its last swap before the
  withdrawal left it at, read from the pool's logs. Fees are what the wallet received less the
  principal, in raw units.
- Five withdrawals paid out one token only. The range was then entirely in that token and no
  price is needed.
- Checked a second way, from the pool's own bookkeeping at the block before each withdrawal: the
  position's liquidity times the growth of the pool's fees inside its ticks since the position
  last changed. All fifteen agree to the last raw unit in both tokens. The price stored in the
  pool at that block is the same as the swap's in all fifteen.
- The earlier estimate (about 2.56 USDC and 3,057 NOCK) used floating point and agrees with
  these figures to its own precision.

Amounts are USDC on the first line and NOCK on the second. No USD value is given: the worker
prices each token at the withdrawal's block when it is recorded.

| Block time (UTC) | Transaction | Position | Principal | Fees | Price from the swap in block, USDC per NOCK |
|---|---|---|---|---|---|
| 2026-11-24 01:22:24 | `0xf0841e90781ca39faaf1e5f2c7c42f914d9a78d54195f560cf4e08a97803fca2` | #3244700 | 111.089999<br>0 | 0<br>0 | not needed |
| 2026-11-25 19:01:06 | `0xf3a561a72f674645b204d98b228a89cdaf1dc5b56b616d490271c5bc8f9992e4` | #3249844 | 63.949106<br>3112.3584157257894777 | 0<br>0 | 62213722, 0.0145931906 |
| 2026-11-29 01:28:10 | `0x77fbba67cf53ac18902c36799044620dfd2fef283d8a5de4bd76f05168f8e726` | #3244699 | 7.147714<br>1530.891514174381421 | 0.257353<br>64.1168609292303402 | 63601273, 0.0132338355 |
| 2026-11-29 01:38:06 | `0x762510cfb1534389abc2ef095509ca49c2613d6781b977fad56cd9d4e159c76b` | #3163450 | 141.146652<br>12977.5816131249070185 | 0<br>0 | 63601273, 0.0132338355 |
| 2026-12-03 13:56:21 | `0xace312a9459a0d9b87d76f2162e090a32f203b48a85c3bd0333fe9b477f36b82` | #3163450 | 98.563088<br>14058.8045724434818594 | 1.21129<br>162.948518590180442 | 65577532, 0.0111983134 |
| 2026-12-04 22:19:38 | `0x3e392c317c2f9884f90414f037ff9b38566639241234869a0aec1a5a92e824da` | #3244701 | 29.183036<br>57132.5711385678033828 | 0.498755<br>1813.5693231175600713 | 66152726, 0.010066875 |
| 2026-12-05 18:14:18 | `0x2015866362dadbdf691a6650e4c7a33bfb86701e714a82a32e5ca1e86e0d4e18` | #3163450 | 87.91897<br>24145.0853615583753649 | 0<br>126.5290581482754275 | 66514087, 0.0089615916 |
| 2026-12-13 03:36:26 | `0x2ae5e0ada7b1096aa2477cef2ca7178688b532eac6a6b55d7006bfc528c2a2f1` | #3163450 | 164.705647<br>17011.8597182615863863 | 0.35079<br>66.5602089872834845 | 69710748, 0.0126498291 |
| 2026-12-15 22:49:53 | `0x3aa1bdbd64cbcb7674f68c5fed96e6f839b250157d66a394e87a3516d7fe20e2` | #3356084 | 0<br>19249.9031584943986977 | 0<br>93.408592833951967 | not needed |
| 2026-12-15 22:53:47 | `0xbe63b082c88af0fe671594bc02ef43b5e401112842c4564e0ed3c653f899fdfc` | #3356093 | 0<br>3166.6143189809974614 | 0<br>97.9365253293091998 | not needed |
| 2026-12-16 17:52:17 | `0xa6b3330258174d6eaf364e9503d56283b18dc11af84e1b52042ff8b0876a6f7b` | #3356096 | 0<br>19638.7052549002081005 | 0<br>607.3826367494909722 | not needed |
| 2026-12-16 22:07:19 | `0xbcede2a14e2bdf59b0b274edf80c61450da10eddc2fe44acc43ce3a3f218e3ef` | #3163450 | 119.552518<br>21071.1709715922502037 | 0.043441<br>0 | 71333294, 0.0103769885 |
| 2026-12-17 04:22:24 | `0xdb652beb1058e36cbea255790803c6feeeea409776d0cfffcffc41ac99ec6ed2` | #3372643 | 3.395142<br>0 | 0.088989<br>0 | not needed |
| 2026-12-19 00:48:44 | `0xb27ecf58858dfa2ca27a297e115bfac4926f629cd2294f496364e2499ca2e4da` | #3372645 | 1.651436<br>124.5894864083378055 | 0.10518<br>14.2277481174185749 | 72232995, 0.0101955461 |
| 2026-12-23 23:20:22 | `0x9de8ae8897f8ac46269b3b02be0ff906b08c8ce84d8a9f0c39d4568e599ce4e2` | #3163450 | 112.956868<br>21878.4476165343935444 | 0<br>10.5977577503455353 | 74379596, 0.0100423522 |

The receipts, the logs and the pool's stored state are kept in
`ingestion-worker/testdata/harvest/v4_withdrawals_2026-12.json`, because the public node drops
logs older than about 31 days.

## Addendum, 2026-12-23: fees netted into deposits

**Update, later on 2026-12-23 (#229).** The operator decided that these fees are income by default,
unless their CPA says otherwise. `record-harvest` can now book them for a deposit that is alone in
its transaction. **At the time of this update none of them had been recorded:** that needs the
version with this change deployed, and each transaction sent to `record-harvest`. Question for the
CPA: are fees that a pool took off the price of a deposit, and never paid out, income at the
deposit's block? Until she answers, the ledger treats them as income at that block.

What such a row means in the tax export:

- The amount stands under "Received Amount", because the export's columns did not change, but it
  never arrived in the wallet as a transfer. The description says so. Someone adding up wallet
  receipts will not find it.
- The deposit's cost is what the wallet paid plus the fees netted: the column "Cost of the
  liquidity" in the table below. Counting the payment alone would leave the fees out of it.

The rest of this addendum is as it was written before that change, except the sentence that said no
route records these fees.

Found while the change above was reviewed. Adding liquidity to an open Uniswap v4 range settles
the fees it has earned: the pool takes them off the payment, and the wallet pays less than the
added liquidity costs. No token reaches the wallet. `record-harvest` refuses such a transaction
with `NOT_A_CLAIM`, because the wallet pays out USDC and NOCK in it. **None of these fees are in
the ledger.** They are in no total of this document. Issue #229 tracks them; whether and how they
are reported is for the operator and their CPA.

All of them are on one position, #3163450. For the two below the amounts are exact. Two
computations agree to the last raw unit in both tokens: the liquidity before the deposit times the
growth of the pool's fees inside its ticks, and what the added liquidity cost at the pool's price,
rounded up as the pool rounds it, less what the wallet paid.

| Block time (UTC) | Block | Transaction | Cost of the liquidity | Paid by the wallet | Fees netted |
|---|---|---|---|---|---|
| 2026-11-25 19:04:14 | 62215393 | `0xfabebe9cdc01baef3af816a8ebb32704da6959c05367fc162cd0ab7253fceef3` | 12.806146 USDC<br>917.9999956467636088 NOCK | 12.368536 USDC<br>890.9476395502289538 NOCK | 0.43761 USDC<br>27.052356096534655 NOCK |
| 2026-11-26 14:40:51 | 62568378 | `0xfb5b07932e5b22b4f79407f5ea914e985c72b9cb37efba639ef6eec37f65e06f` | 16.085956 USDC<br>1135.9999388338900668 NOCK | 16.015604 USDC<br>1133.5551938040498707 NOCK | 0.070352 USDC<br>2.4447450298401961 NOCK |

Together 0.507962 USDC and 29.4971011263748511 NOCK.

These two are the only ones in blocks 61,068,415 to 74,440,907. Every liquidity change made
through the position manager in the two USDC/NOCK pools NockNock knows was read there, and every
USDC, NOCK and WETH transfer from the wallet to the PoolManager. All other deposits went into an
empty or a new range and paid exactly what the liquidity cost.

Before those blocks the public node serves neither logs nor state. The worker's own stored
readings of the position show three more additions. In each the liquidity rose between two
readings and the uncollected fees were zero afterwards. The figures are what the reading before
showed, to six places. The transactions are not identified, so these are readings and not
receipts:

| Reading before (UTC) | Reading after (UTC) | Liquidity before | Liquidity after | Uncollected before: USDC | Uncollected before: NOCK |
|---|---|---|---|---|---|
| 2026-11-17 12:24 | 2026-11-17 12:30 | 213911876218292 | 249864729574523 | 0.458312 | 28.059075 |
| 2026-11-17 23:16 | 2026-11-17 23:21 | 249864729574523 | 271959566532698 | 0.000000 | 0.000000 |
| 2026-11-18 20:36 | 2026-11-18 20:41 | 271959566532698 | 283687495614364 | 0.515197 | 17.357512 |

The second followed the claim of 2026-11-17 23:14:58, which is in the ledger.

At least one more addition came earlier. The mint, in block 53,008,241, put in 48295502692597, and
the first stored liquidity reading, 2026-11-14 15:23 UTC, shows 213911876218292. When it was made
and what it netted are not known.

The pool's state for the two exact cases is in
`ingestion-worker/testdata/harvest/v4_topups_2026-12.json`, and the stored readings are in
`ingestion-worker/testdata/fee_yield/history_v4_3163450.json`.
