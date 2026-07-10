// Fee model for Polymarket CLOB taker orders on short-horizon binary markets.
// Excerpt from a private production system; illustrative, not buildable standalone.
//
// The taker fee is quadratic in contract price: maximal near p = 0.50 and
// vanishing toward the extremes. Section 2 of docs/microstructure-notes.md
// covers what this curvature does to short-horizon taker strategies. Every
// entry decision in the live system priced this in before quoting an edge.

/// Base fee rate for 5-minute crypto binaries (exchange-published, 2026).
const CRYPTO_FEE_RATE: f64 = 0.072;

/// Fee curve exponent. 1 yields the quadratic p * (1 - p) profile.
const CRYPTO_FEE_EXPONENT: i32 = 1;

/// Taker fee in dollars for a fill of `qty` shares at contract price `price`.
/// At p = 0.50 this is about 1.8% of notional; at p = 0.96, about 0.3%.
fn poly_fee(price: f64, qty: f64) -> f64 {
    qty * CRYPTO_FEE_RATE
        * price.powi(CRYPTO_FEE_EXPONENT)
        * (1.0 - price).powi(CRYPTO_FEE_EXPONENT)
}

/// Breakeven resolution probability for a hold-to-resolution taker buy.
/// Winning tokens redeem at $1.00 and settlement itself is fee-free, so the
/// entry fee is the only toll: the market must resolve in your favor at
/// least (ask + fee) of the time before the trade is neutral.
fn breakeven_win_prob(ask: f64) -> f64 {
    ask + poly_fee(ask, 1.0)
}

/// Fee-inclusive net edge for a round trip that exits on the book rather
/// than holding to resolution. Exiting pays the fee curve a second time,
/// which is the "fee treadmill" of the research notes: two touches of the
/// mid-range fee peak can consume 3+ points of gross edge on their own.
fn net_round_trip_edge(gross_edge_per_share: f64, entry_price: f64, exit_price_est: f64) -> f64 {
    gross_edge_per_share - poly_fee(entry_price, 1.0) - poly_fee(exit_price_est, 1.0)
}
