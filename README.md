# Real-Time Prediction-Market Trading System

A production automated trading system for short-horizon binary prediction markets (Polymarket BTC up/down markets), built in Rust and operated live on AWS for ~4 months across several strategy generations.

This repo is an **architecture case study**: it documents the system's design, operational lessons, and the market-microstructure research that came out of running it against real order books with real capital. Selected non-proprietary modules are included; live strategy parameters are not.

---

## System overview

```
 Binance WebSocket ──► Volatility/momentum state ──┐
 (BTCUSDT trades)                                  │
                                                   ▼
 Polymarket CLOB WS ──► Order-book mirror ──► Strategy engine ──► Execution (FAK/GTC)
 (10-level depth,      (UP/DOWN tokens)      (entry gates,       │
  best bid/ask)                               risk rails)        ▼
                                                   ▲         Position manager
 Chainlink oracle feed ─► Resolution tracking ─────┘         (stops, targets,
                                                              oracle settlement)
```

**Stack:** Rust (tokio async), AWS EC2, WebSocket market data (Binance + Polymarket CLOB), REST order execution with EIP-712 signed orders, tmux-based ops.

## Key engineering components

- **Sub-second execution path.** Signal-to-order latency ~355ms median (measured, fill-timestamped). Order building, signing, and POST kept off the hot path via pre-warmed request bodies.
- **DRY/live parity architecture.** Every strategy runs identically in dry-run and live mode from a single flag; dry fills are simulated against the real order-book mirror, enabling apples-to-apples validation before capital exposure.
- **Oracle-settlement accounting.** Positions held to expiry are settled against the market's resolution source (verified to match Binance close in 110/110 tracked windows), with a wallet-vs-ledger reconciliation loop: internal P&L is treated as untrusted until it matches on-chain balances.
- **Tick-level depth capture.** A 5Hz depth logger recording 10-level ladders on both tokens (~400k rows/day), built to replay any historical moment for fill-realism analysis: entry latency, ladder-walking VWAP, stop-fill slippage.
- **Risk rails.** Server-side stops placed with entry, per-window position limits, daily kill-switch, volatility-scaled thresholds (fixed-dollar gates fail across vol regimes; measured twice).

## Research findings (the expensive lessons)

Running this system produced original empirical work on how 5-minute binary markets actually behave: findings that are hard to obtain without live execution:

1. **The quadratic fee treadmill.** Taker fees follow `fee = q·c·p·(1−p)`, maximal (~1.75%) exactly at p=0.50, where short-horizon strategies naturally trade. Fee-aware EV analysis kills most naive edges: strategies that backtest positive at mid-book prices are structurally negative after the fee's curvature is applied.
2. **Settlement-time liquidity collapse ("strike vacuum").** As expiry approaches with price near strike, market makers withdraw and the book hollows at peak gamma. Stop orders decided at 0.60+ can fill at 0.04. Any stop-based risk management on near-expiry binaries fires into this vacuum; the only robust exits are structural (hold-to-resolution or hedge), not price-triggered.
3. **Touch vs. hold payoff asymmetry.** "The contract touched +X%" probabilities are high for both sides simultaneously (intraday two-sidedness) and are already priced. Take-profit-at-touch structures cap winners and carry the fee treadmill; hold-to-resolution structures keep the payoff tail. Measured breakeven accuracy differs by ~30+ points between the two structures on identical signals.
4. **Fill realism is the whole game.** Across every strategy generation, edges of +2-5c/share at snapshot prices reduced to ≈0 after measured entry latency and ladder-walking were applied. Backtests were accepted only after replaying against recorded tick ladders with real latency baked in.

A full write-up is in [`docs/microstructure-notes.md`](docs/microstructure-notes.md).

## Operational history

- ~4 months live/dry operation on AWS, multiple strategy generations (market-making-adjacent cushion entries, momentum/breakout, hedge structures)
- 16k+ lines of Rust at final form; ~600 live executions across venues in the broader research program
- Final disposition: the 5-minute binary format was determined to be structurally unprofitable for taker strategies at retail scale (fee curvature + settlement vacuum), so the system was retired and the research redirected to perpetual-futures venues. The negative result is documented because it is the useful one.

## What's not here

Live strategy parameters, signing keys, and account-specific configuration. The included modules are the generic engineering: WebSocket session management with resubscribe-on-reconnect, order execution wrappers, the fee model, and the depth logger.

---

*Built and operated 2026. Questions welcome: andrew.bat7@gmail.com*
