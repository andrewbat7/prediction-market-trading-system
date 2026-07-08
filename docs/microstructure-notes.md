# Microstructure of Short-Horizon Binary Prediction Markets

**Empirical notes from ~4 months of live systematic trading on Polymarket's BTC 5-minute up/down markets (H1 2026).**

These observations come from operating an automated trading system against these markets with real capital: order-book data recorded at 5Hz, fills timestamped, and every finding checked against exchange-recorded price history. Most of what follows was learned by losing money to it first and measuring it second. Findings are period-specific and not investment advice.

---

## 1. The market

Polymarket's short-horizon crypto markets are binary contracts on a 5-minute window: "Will BTC close this 5-minute candle above its open?" Each market has UP and DOWN tokens trading on a central limit order book, with UP + DOWN ≈ $1.00 by construction. At window close, an oracle resolves the market: the winning side redeems at $1.00, the losing side at $0.

Structural features that matter for trading:

- **A fresh market every 5 minutes**, ~288/day, each with its own book that must attract liquidity from scratch.
- **Oracle resolution** (Chainlink-based) matched the Binance 1-minute close in **110 of 110** windows we tracked; for modeling purposes, resolution equals spot close.
- **Contract pricing** approximately follows a Gaussian digital-option model: price ≈ Φ(d) where d = (spot − strike) / σ√tte. Observed deviations: quotes lag the underlying by 10-30% of the move, and the lag is asymmetric (down-moves reprice slower than up-moves).

## 2. The fee treadmill

Taker fees are dynamic and quadratic in price:

```
fee = quantity × 0.072 × p × (1 − p)
```

This is maximal (~1.75% of notional) at p = 0.50 and vanishes toward the extremes (~0.3% at p = 0.96).

The design is elegant and brutal: **fees peak exactly where short-horizon strategies naturally trade.** Any strategy engaging mid-range prices (momentum entries around 0.50-0.70, dip-buying at 0.50) pays the maximum toll per round trip. A strategy needs a gross edge exceeding ~2-3.5 points per trade at mid-range prices just to reach breakeven, before slippage.

Worked example from our testing: after a strong favorite (≥0.90) retraced to 0.50, buying the dip and holding won 43.9% of the time, against a fee-inclusive breakeven near 54%. The dip was a real reversal signal more often than a false alarm, and the fee structure ensured that even the marginal cases lost. Every mid-range mean-reversion variant we tested reproduced this pattern.

**Implication:** the fee curvature effectively reserves mid-range prices for makers and pushes viable taker activity to the extremes, where a second problem waits.

## 3. Settlement-time liquidity collapse ("the strike vacuum")

As expiry approaches with spot near the strike, the contract's gamma concentrates: tiny spot moves imply large fair-value swings. Market makers respond rationally: **they withdraw**. The book hollows out precisely when hedging demand peaks.

Measured consequences from live operation:

- Quotes oscillated between 0.04 and 0.90 within seconds in the final minute of near-strike windows.
- Stop-loss orders **decided** at bids of 0.61 and 0.87 **filled** at 0.04 and 0.43 respectively. The decision price and the achievable price diverged by 20-60 points in the vacuum.

**Implication:** price-triggered exits (stop-losses) are structurally unreliable in the endgame of these markets. Any strategy whose risk management depends on selling near expiry inherits catastrophic fill risk. The only robust exit designs we found were *structural*: hold to resolution (accepting binary payoff), or hedge by buying the opposite token (which converts the position's tail risk into a known cost, and never faces the vacuum, because one leg always redeems at $1).

## 4. Touch probabilities vs. hold outcomes

A recurring modeling error in these markets (and in our own early backtests): treating "the contract traded at a favorable price at some point" as capturable profit.

Intraday two-sidedness is extreme at short horizons: *both* sides' tokens routinely touch prices far above their resolution value within a window. Strategies designed to take profit at touches systematically:

1. cap their winners at the take-profit level,
2. pay the fee treadmill on the exit leg, and
3. leave the full binary tail risk on the losing trades.

Hold-to-resolution structures invert this: fee is paid once (settlement is free), winners capture the full move to $1.00, and the payoff asymmetry does the work. In our measurements across strategy variants, the effective breakeven win-rate gap between touch-taking and hold-to-resolution structures on identical entry signals was on the order of tens of points, enough to flip the same signal between unviable and viable. (A companion study we ran on short-dated equity options found the same structural gap, suggesting this is general to convex instruments, not a Polymarket quirk.)

## 5. Fill realism, or: how paper edges die

The most expensive lesson, measured three separate ways:

- **Snapshot optimism.** Backtests priced at observed best-bid/ask snapshots overstated achievable P&L consistently. A strategy showing +$120 across a month of 5-second snapshots reconciled to approximately zero once modeled against recorded full-depth ladders with real latency.
- **Latency.** Our measured signal-to-fill latency was ~355ms median. At the volatilities involved (σ on the order of $6/second in busy regimes), sub-second latency consumed 1-3 points of edge on momentum entries.
- **Depth.** Modest size (500-1,000 shares) walked multiple book levels in these thin books; VWAP-to-fill degraded quoted edges by a further 1-2 points.

Even after all of this was modeled (entries replayed at t+0.4s against recorded 5Hz ladders, fills walked level-by-level), a strategy that survived the modeling still underperformed live. The residual gap is the part of microstructure you cannot record: the correlation between your desire to trade and the book's decision to be elsewhere.

**Methodological takeaway:** in thin, fast markets, treat any backtest not built on full-depth recorded ladders as an upper bound, and treat even those as optimistic.

## 6. What survives

Our conclusion after testing taker strategies across mean-reversion, momentum/breakout, and hedged structures: **short-horizon binary prediction markets at retail scale are structurally hostile to taker strategies.** The quadratic fee owns the mid-range; the settlement vacuum owns the endgame; fill degradation owns whatever is left.

The configurations that remain theoretically interesting, but untested or unavailable to us:

- **Maker-side liquidity provision**, capturing rather than paying the fee curvature (requires infrastructure and adverse-selection management beyond this project's scope);
- **Structural hedges held to resolution** (both-sides positions at favorable combined pricing), which sidestep the vacuum entirely and pay fees on entry only;
- **Cross-venue information flow.** The 10-30% repricing lag versus spot is real, persistent, and directional, but sits inside the taker fee at feasible size.

## 7. Data & methods

- Order books recorded at 5Hz (10 levels × both tokens) across several weeks of sessions; ~400k rows/day.
- Underlying reference: Binance BTCUSDT (1-second and 1-minute klines, spot-verified against strike captures).
- All P&L accounting reconciled against on-chain wallet balances rather than internal ledgers; an accounting-bug incident mid-project (ledger +$21 vs wallet −$200) converted us permanently to wallet-truth accounting.
- Analysis: Python/Pandas; system: Rust on AWS EC2 (see repository root for architecture).

---

*Andrew Bat, 2026 · andrew.bat7@gmail.com · Written up with AI assistance; findings, data, and tuition costs are the author's own.*
