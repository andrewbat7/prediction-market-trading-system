// WebSocket session management for the Polymarket CLOB market channel.
// Excerpt from a private production system; illustrative, not buildable standalone.
//
// The lifecycle is the point of this file. Two facts shape it:
//
//   1. Every 5-minute window is a brand new market with its own token pair,
//      so a subscription goes stale by design every 300 seconds. The task
//      must detect the window roll and resubscribe to the new market.
//   2. The connection WILL drop (host restarts, Cloudflare resets, network
//      blips). Recovery has to be automatic and unattended; this system ran
//      overnight sessions on a bare EC2 box.
//
// The strategy engine never touches the socket. It reads a local order-book
// mirror that this task maintains, which is also what makes dry-run and live
// mode behaviorally identical: both consume the same mirror.

use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio_tungstenite::{connect_async, tungstenite::Message};

const POLY_WS: &str = "wss://ws-subscriptions-clob.polymarket.com/ws/market";

async fn market_data_task(state: SharedState) {
    loop {
        // Resolve the market for the current window. If the clock has moved
        // to a new window since the last iteration, this picks up the new
        // token pair automatically.
        let market = match current_window_market(&state).await {
            Some(m) => m,
            None => {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                continue;
            }
        };

        // Connect with a flat backoff. A fancier schedule buys nothing here:
        // if the endpoint is down for minutes, the 5-minute market we wanted
        // is already dead, and the loop will resubscribe to a fresh one.
        let ws = match connect_async(POLY_WS).await {
            Ok((ws, _)) => ws,
            Err(e) => {
                eprintln!("[WS] connect error: {}; retrying in 5s", e);
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                continue;
            }
        };
        let (mut write, mut read) = ws.split();

        // One subscription covers both tokens of the binary pair; the book
        // mirror keeps them as two separate books keyed by asset id.
        let sub = serde_json::json!({
            "type": "Market",
            "assets_ids": [market.up_token_id.clone(), market.down_token_id.clone()],
        });
        if let Err(e) = write.send(Message::Text(sub.to_string().into())).await {
            eprintln!("[WS] subscribe error: {}", e);
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            continue;
        }
        println!("[WS] subscribed to {}", market.slug);

        // Read loop. Events arrive as single objects or arrays; both full
        // book snapshots and incremental price_change events are folded into
        // the mirror by parse_book_update.
        while let Some(msg) = read.next().await {
            let msg = match msg {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("[WS] read error: {}", e);
                    break; // outer loop reconnects
                }
            };

            if let Message::Text(txt) = msg {
                if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                    let events: Vec<Value> = if v.is_array() {
                        v.as_array().unwrap().clone()
                    } else {
                        vec![v]
                    };
                    for ev in events {
                        if let Some(asset_id) = ev.get("asset_id").and_then(|a| a.as_str()) {
                            if asset_id == market.up_token_id {
                                apply_book_update(&ev, &state.book_up).await;
                            } else if asset_id == market.down_token_id {
                                apply_book_update(&ev, &state.book_down).await;
                            }
                        }
                    }
                }
            }

            // Window-roll detection: when the 5-minute boundary passes, this
            // market is settling and the live one is a different subscription.
            // Breaking here sends us back through the outer loop, which
            // resolves the new market and resubscribes.
            if current_window_ts() != market.window_ts {
                println!(
                    "[WS] window rolled {} -> {}, resubscribing",
                    market.window_ts,
                    current_window_ts()
                );
                break;
            }
        }

        // Reached on read error or window roll. Brief pause, then the outer
        // loop reconnects. No state is lost: the mirror persists and the
        // strategy engine keeps reading its last-known books.
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
}
