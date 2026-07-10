// Order execution transport with settlement guards.
// Excerpt from a private production system; illustrative, not buildable standalone.
// All credentials load from environment variables in the live system; nothing
// secret appears in code.
//
// Two hard-won lessons live in this file:
//
//   1. The exit path must be FAST. Signing and HTTP setup are kept off the
//      hot path (pre-warmed connections, pre-serialized bodies), and a
//      background heartbeat keeps the Cloudflare connection warm so an
//      urgent exit never pays a TLS handshake.
//   2. The exchange's response is NOT the truth. A response can carry a
//      non-zero fill amount for an order that never settled on chain.
//      Trusting it books phantom fills, and phantom fills silently corrupt
//      the ledger. Every fill claim is corroborated, and position size is
//      reconciled against the on-chain wallet at resolution time.

/// Pre-warmed poster for the order endpoint. Built once at startup;
/// credentials come from the environment, never from source.
struct FastExitPoster {
    http: reqwest::Client,
    address: String,    // env: POLY_ADDRESS
    api_key: String,    // env: POLY_API_KEY
    passphrase: String, // env: POLY_PASSPHRASE
    secret_b64: String, // env: POLY_SECRET
}

const POLY_CLOB_HOST: &str = "https://clob.polymarket.com";
const ORDER_PATH: &str = "/order";

/// POST a pre-serialized order body with a freshly computed HMAC signature.
/// Takes the body as a String so the panic-exit path can skip serialization
/// entirely: the body for an emergency flatten is built ahead of time.
async fn post_body_with_hmac(poster: &FastExitPoster, body_str: String) -> Result<ExitSubmitResult> {
    let timestamp = now_i64();
    let signature =
        build_poly_hmac_signature(&poster.secret_b64, timestamp, "POST", ORDER_PATH, &body_str)?;

    let resp = poster
        .http
        .post(format!("{POLY_CLOB_HOST}{ORDER_PATH}"))
        .header("Content-Type", "application/json")
        .header("POLY_ADDRESS", &poster.address)
        .header("POLY_API_KEY", &poster.api_key)
        .header("POLY_PASSPHRASE", &poster.passphrase)
        .header("POLY_SIGNATURE", signature)
        .header("POLY_TIMESTAMP", timestamp.to_string())
        .body(body_str)
        .send()
        .await?;

    let status_code = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status_code.is_success() {
        anyhow::bail!("order POST failed ({}): {}", status_code, text);
    }

    let json: serde_json::Value = serde_json::from_str(&text)?;
    let filled_qty = parse_fill_amount(&json, &["makingAmount", "making_amount"]);
    let proceeds = parse_fill_amount(&json, &["takingAmount", "taking_amount"]);

    // SETTLEMENT GUARD. Do not trust fill amounts as evidence of a real,
    // settled fill unless the exchange corroborates with either a matched
    // or filled status, or non-empty transaction-hash arrays. A response
    // with a fill amount but no on-chain settlement (relay failure, stale
    // cache) would otherwise be booked as real. The hash field name varies
    // across API versions, so every observed variant is checked.
    let status_str = string_field(&json, &["status"]);
    let status_matched = status_str.eq_ignore_ascii_case("matched")
        || status_str.eq_ignore_ascii_case("filled");
    let tx_hashes_present = array_nonempty(
        &json,
        &[
            "transactionsHashes", "transaction_hashes", "transactionHashes",
            "txHashes", "tx_hashes",
            "settlementHashes", "settlement_hashes",
            "orderHashes", "order_hashes",
        ],
    );
    let corroborated = status_matched || tx_hashes_present;

    Ok(ExitSubmitResult {
        filled_qty: if corroborated { filled_qty } else { 0.0 },
        proceeds: if corroborated { proceeds } else { 0.0 },
        raw_status: status_str,
    })
}

/// Wallet-truth reconciliation, called at oracle resolution before booking
/// P&L. The bot's internal position size is treated as a claim, not a fact:
/// this queries the wallet's actual on-chain position and the smaller number
/// wins. This function is why an accounting bug that once showed the ledger
/// up while the wallet was down could never recur silently.
async fn query_wallet_position_size(
    http: &reqwest::Client,
    address: &str,
    token_id: &str,
) -> Result<f64> {
    let url = format!("https://data-api.polymarket.com/positions?user={}", address);
    let resp = http
        .get(&url)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await?;
    let positions: serde_json::Value = resp.json().await?;
    let size = positions
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p.get("asset").and_then(|a| a.as_str()) == Some(token_id))
        .and_then(|p| p.get("size"))
        .and_then(|s| s.as_f64())
        .unwrap_or(0.0);
    Ok(size)
}
