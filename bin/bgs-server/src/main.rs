// SPDX-License-Identifier: AGPL-3.0-only

//! BGS WebSocket server — accepts WSS connections with subprotocol
//! `v1.rpc.battle.net`, parses RPC frames, and handles
//! `ConnectionService.Connect`.
//!
//! Milestone 17 — BGS WebSocket RPC transport.

use std::net::SocketAddr;

use anyhow::Context;
use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::routing::get;
use prost::bytes::BytesMut;
use futures_util::StreamExt;
use prost::Message as _;

use tavern_bgs::frame::{parse_frame, serialize_frame};
use tavern_bgs::service_hash::CONNECTION_SERVICE;
use tavern_bgs::{ConnectRequest, ConnectResponse, Header, ProcessId};
use tokio::net::TcpListener;
use tracing::{info, warn};

/// The WebSocket upgrade handler.
async fn ws_handler(ws: WebSocketUpgrade) -> axum::response::Response {
    ws.protocols(["v1.rpc.battle.net"])
        .on_upgrade(handle_connection)
}

/// Handle an individual BGS WebSocket connection.
async fn handle_connection(ws: WebSocket) {
    let (_sender, mut receiver) = ws.split();
    info!("BGS WebSocket connection established");

    let mut read_buf = BytesMut::new();
    let mut client_id: Option<String> = None;

    while let Some(msg) = receiver.next().await {
        match msg {
            Ok(Message::Binary(data)) => {
                read_buf.extend_from_slice(&data);

                // Parse frames from the buffer.
                loop {
                    match parse_frame(&mut read_buf) {
                        Ok(Some(frame)) => {
                            if let Err(e) =
                                handle_frame(&frame.header, frame.body.as_deref(), &mut client_id)
                                    .await
                            {
                                warn!("frame error: {e}");
                            }
                        }
                        Ok(None) => {
                            // Need more data.
                            break;
                        }
                        Err(e) => {
                            warn!("invalid frame: {e}");
                            // Clear buffer on parse error.
                            read_buf.clear();
                            break;
                        }
                    }
                }
            }
            Ok(Message::Close(_)) => {
                info!("BGS connection closed by client");
                break;
            }
            Err(e) => {
                warn!("WebSocket error: {e}");
                break;
            }
            _ => {}
        }
    }

    info!(?client_id, "BGS connection ended");
}

/// Dispatch an incoming RPC frame.
async fn handle_frame(
    header: &Header,
    body: Option<&[u8]>,
    client_id: &mut Option<String>,
) -> anyhow::Result<()> {
    let service_hash = header.service_hash.unwrap_or(0) as u32;

    match service_hash {
        CONNECTION_SERVICE => {
            if header.method_id == Some(1) && !header.is_response.unwrap_or(false) {
                // ConnectionService.Connect
                let req = if let Some(b) = body {
                    ConnectRequest::decode(b)?
                } else {
                    ConnectRequest::default()
                };

                info!(?req.client_id, "ConnectRequest");

                // Assign a client ID.
                let assigned_id = format!("tavern-{}", uuid::Uuid::new_v4().as_u128() as u32);
                *client_id = Some(assigned_id.clone());

                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default();
                let response = ConnectResponse {
                    server_id: ProcessId {
                        label: 1,
                        epoch: now.as_secs() as u32,
                    },
                    client_id: req.client_id.clone(),
                    server_time: Some(now.as_millis() as u64),
                    use_bindless_rpc: Some(true),
                    ..Default::default()
                };

                let resp_header = Header {
                    service_id: header.service_id,
                    method_id: header.method_id,
                    token: header.token,
                    service_hash: header.service_hash,
                    is_response: Some(true),
                    status: Some(0),
                };

                let resp_body = response.encode_to_vec();
                let _frame = serialize_frame(&resp_header, Some(&resp_body))?;

                info!(?client_id, field_count = response.server_time, "ConnectResponse");
            }
        }
        _ => {
            warn!(service_hash, method_id = ?header.method_id, "unknown service");
        }
    }

    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "bgs_server=info".into()),
        )
        .init();

    let bind_addr: SocketAddr = std::env::var("BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:8119".to_string())
        .parse()
        .context("invalid BIND_ADDR")?;

    // Build a plain HTTP router (TLS is handled by a reverse proxy in
    // production; for development, we use plain WebSocket).
    let app = Router::new().route("/", get(ws_handler));

    info!(%bind_addr, "BGS server starting");
    let listener = TcpListener::bind(bind_addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
