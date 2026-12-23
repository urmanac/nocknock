/**
 * What the volatility readouts are, in words that match the code (#193, the wording audit
 * of 2026-12-06). Text only: no figure changes.
 *
 * The channel chart is `compute_structural_channels_sync` (advice.rs): a 20-row moving
 * average of the stored total portfolio value with its 1σ and 2σ bands, over the last 50
 * stored rows. It fits no regression, and its rows are as far apart as the cycles were.
 * It detects no breakout either: the channel's `is_active` (true), `end_time` (null) and
 * `break_point` (null) are constants (#200), and the chart reads none of them.
 * The old caption also claimed that band squeezes precede volatility expansion; nothing
 * in the repo tests that, and the audit found it does not hold on NOCK's hourly closes.
 * The second chip is RSI(14) over stored rows, not over 5-minute candles.
 */
export const CHANNEL_PANEL_TITLE = 'Structural Channels (20-Row SMA ± 1σ/2σ Bands)';

export const CHANNEL_CAPTION =
  '20-row moving average of total portfolio value (NOCK, USDC, ETH, AERO) with 1σ and 2σ bands. Rows are 5 to 30 minutes apart. Not a NOCK price band.';

export const RSI_ROWS_LABEL = 'RSI(14 ROWS)';

export const RSI_ROWS_TITLE = 'RSI(14) over the last stored rows, which are 5 to 30 minutes apart. Not 5-minute candles.';
