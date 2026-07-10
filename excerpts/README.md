# Code excerpts

Four modules excerpted from the production system (16k+ lines of Rust at final form). They are chosen to show the generic engineering rather than the trading logic: fee mathematics, WebSocket session lifecycle, depth capture for fill-realism research, and the order execution transport with its settlement guards.

What was removed or redacted, deliberately:

- All strategy logic: entry gates, thresholds, sizing, exit rules
- All credentials and key material (loaded from environment in the live system)
- Account-specific configuration

These files are illustrative excerpts, lightly edited so each reads standalone. They are not a buildable crate.
