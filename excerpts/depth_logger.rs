// Tick-level depth capture for fill-realism research.
// Excerpt from a private production system; illustrative, not buildable standalone.
//
// This logger exists because of the project's most expensive lesson: edges
// measured at quoted best-bid/ask evaporate once real latency and ladder
// walking are applied. To measure that honestly you need the full ladder,
// recorded continuously, so any historical moment can be replayed and asked:
// "what would a 100-share or 500-share order ACTUALLY have filled at?"
//
// Recording ran at 5Hz (every 200ms) on 10 levels of both tokens, roughly
// 400k rows per day. The sim_* columns are the key design decision: the
// simulated fill VWAPs are computed at capture time from the live ladder,
// so the stored dataset answers fill-realism questions directly without
// needing the raw ladder replayed at all.

/// One row of the depth log, captured per side per tick.
struct DepthLogEntry {
    ts: f64,
    side: String,
    best_ask: f64,
    best_bid: f64,
    // Tiered depth: quantity and dollar value within 3 cents of touch,
    // and across the whole visible ladder. The near-touch tier is what
    // a taker actually gets; the full-ladder tier measures how hollow
    // the book is behind the touch (see: settlement-time vacuum).
    ask_depth_3_qty: f64,
    ask_depth_3_usd: f64,
    bid_depth_3_qty: f64,
    bid_depth_3_usd: f64,
    ask_depth_all_qty: f64,
    ask_depth_all_usd: f64,
    bid_depth_all_qty: f64,
    bid_depth_all_usd: f64,
    // Simulated marketable fills at fixed sizes, walked level by level
    // against the current ladder. None means the ladder could not fill
    // the size at all, which near settlement is itself the finding.
    sim_buy_100: Option<f64>,
    sim_buy_500: Option<f64>,
    sim_sell_100: Option<f64>,
    sim_sell_500: Option<f64>,
}

/// Walk a ladder and return the volume-weighted average fill price for
/// `target_qty` shares, or None if visible depth cannot fill the size.
/// This tiny function is the difference between a backtest that says a
/// strategy earns +5c/share and one that says the same strategy is flat.
fn simulated_fill_vwap(levels: &[BookLevel], target_qty: f64) -> Option<f64> {
    let mut remaining = target_qty;
    let mut cost = 0.0;
    for level in levels {
        let take = remaining.min(level.size);
        cost += take * level.price;
        remaining -= take;
        if remaining <= 0.0 {
            return Some(cost / target_qty);
        }
    }
    None
}

/// Capture one snapshot of a book into a log row. Called on a 200ms cadence
/// from the market-data task; rows are buffered and flushed to CSV so a
/// process kill loses at most one buffer, not the session.
fn capture_depth(ts: f64, side: &str, book: &OrderBook) -> DepthLogEntry {
    let near = |levels: &[BookLevel], touch: f64, within: f64| -> (f64, f64) {
        levels
            .iter()
            .filter(|l| (l.price - touch).abs() <= within)
            .fold((0.0, 0.0), |(q, usd), l| (q + l.size, usd + l.size * l.price))
    };

    let touch_ask = book.best_ask.unwrap_or(1.0);
    let touch_bid = book.best_bid.unwrap_or(0.0);
    let (a3q, a3u) = near(&book.ask_levels, touch_ask, 0.03);
    let (b3q, b3u) = near(&book.bid_levels, touch_bid, 0.03);
    let all = |levels: &[BookLevel]| -> (f64, f64) {
        levels
            .iter()
            .fold((0.0, 0.0), |(q, usd), l| (q + l.size, usd + l.size * l.price))
    };
    let (aaq, aau) = all(&book.ask_levels);
    let (baq, bau) = all(&book.bid_levels);

    DepthLogEntry {
        ts,
        side: side.to_string(),
        best_ask: touch_ask,
        best_bid: touch_bid,
        ask_depth_3_qty: a3q,
        ask_depth_3_usd: a3u,
        bid_depth_3_qty: b3q,
        bid_depth_3_usd: b3u,
        ask_depth_all_qty: aaq,
        ask_depth_all_usd: aau,
        bid_depth_all_qty: baq,
        bid_depth_all_usd: bau,
        sim_buy_100: simulated_fill_vwap(&book.ask_levels, 100.0),
        sim_buy_500: simulated_fill_vwap(&book.ask_levels, 500.0),
        sim_sell_100: simulated_fill_vwap(&book.bid_levels, 100.0),
        sim_sell_500: simulated_fill_vwap(&book.bid_levels, 500.0),
    }
}
