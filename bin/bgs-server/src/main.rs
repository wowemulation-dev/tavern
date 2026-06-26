// SPDX-License-Identifier: AGPL-3.0-only

//! BGS WebSocket server — accepts WSS connections with subprotocol
//! `v1.rpc.battle.net`, dispatches RPC frames to service handlers.
//!
//! Milestone 17: transport + ConnectionService.Connect
//! Milestone 18: AuthenticationService, GameUtilitiesService, AccountService

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::routing::get;
use futures_util::StreamExt;
use prost::bytes::BytesMut;
use prost::Message as _;
use tavern_bgs::frame::{parse_frame, serialize_frame};
use tavern_bgs::service_hash;
use tavern_bgs::{
    CreateSessionRequest, CreateSessionResponse, DestroySessionRequest,
    SessionId,  SessionVariables,
    
    ConnectRequest, ConnectResponse, Header, LogonRequest, LogonResult, ProcessId,
};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tracing::{info, warn};

/// Per-client BGS session state.
#[derive(Debug, Default)]
struct BgsSession {
    client_id: Option<String>,
    authenticated: bool,
    _account_id: Option<u64>,
    battle_tag: Option<String>,
    game_accounts: Vec<tavern_bgs::GameAccountHandle>,
    platform: Option<String>,
    locale: Option<String>,
    build: Option<i32>,
}

/// Shared BGS server state.
struct BgsState {
    sessions: Mutex<std::collections::HashMap<String, BgsSession>>,
}

/// The WebSocket upgrade handler.
async fn ws_handler(
    axum::extract::State(app_state): axum::extract::State<Arc<BgsState>>,
    ws: WebSocketUpgrade,
) -> axum::response::Response {
    ws.protocols(["v1.rpc.battle.net"])
        .on_upgrade(move |socket| handle_connection(socket, app_state))
}

/// Handle an individual BGS WebSocket connection.
async fn handle_connection(ws: WebSocket, state: Arc<BgsState>) {
    let (_, mut receiver) = ws.split();
    info!("BGS connection established");

    let session_id = uuid::Uuid::new_v4().to_string();
    state
        .sessions
        .lock()
        .await
        .insert(session_id.clone(), BgsSession::default());

    let mut read_buf = BytesMut::new();

    while let Some(msg) = receiver.next().await {
        match msg {
            Ok(Message::Binary(data)) => {
                read_buf.extend_from_slice(&data);
                loop {
                    match parse_frame(&mut read_buf) {
                        Ok(Some(frame)) => {
                            let sid = session_id.clone();
                            let st = state.clone();
                            if let Err(e) = dispatch_frame(
                                &st,
                                &sid,
                                &frame.header,
                                frame.body.as_deref(),
                            )
                            .await
                            {
                                warn!(%sid, "frame dispatch error: {e}");
                            }
                        }
                        Ok(None) => break,
                        Err(e) => {
                            warn!("invalid frame: {e}");
                            read_buf.clear();
                            break;
                        }
                    }
                }
            }
            Ok(Message::Close(_)) => break,
            Ok(Message::Ping(data)) => {
                // Pong is handled automatically by axum's WebSocket.
                let _ = data;
            }
            Err(e) => {
                warn!("WebSocket error: {e}");
                break;
            }
            _ => {}
        }
    }

    state.sessions.lock().await.remove(&session_id);
    info!(session_id, "BGS connection ended");
}

/// Dispatch an incoming RPC frame to the appropriate service handler.
async fn dispatch_frame(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<()> {
    let service_hash = header.service_hash.unwrap_or(0) as u32;
    let method_id = header.method_id.unwrap_or(0);

    match service_hash {
        service_hash::CONNECTION_SERVICE => {
            handle_connection_service(state, session_id, header, method_id, body).await
        }
        service_hash::AUTHENTICATION_SERVICE => {
            handle_authentication_service(state, session_id, header, method_id, body).await
        }
        service_hash::GAME_UTILITIES_SERVICE => {
            handle_game_utilities(state, session_id, header, method_id, body).await
        }
        service_hash::ACCOUNT_SERVICE => {
            handle_account_service(state, session_id, header, method_id, body).await
        }
        service_hash::SESSION_SERVICE => {
            handle_session_service(state, session_id, header, method_id, body).await
        }
        _ => {
            warn!(service_hash, method_id, "unknown service");
            Ok(())
        }
    }
}

// --- ConnectionService ---

async fn handle_connection_service(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<()> {
    if method_id != 1 || header.is_response.unwrap_or(false) {
        return Ok(());
    }

    let req = if let Some(b) = body {
        ConnectRequest::decode(b)?
    } else {
        ConnectRequest::default()
    };

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();

    let response = ConnectResponse {
        server_id: ProcessId {
            label: 1,
            epoch: now.as_secs() as u32,
        },
        client_id: req.client_id,
        server_time: Some(now.as_millis() as u64),
        use_bindless_rpc: Some(true),
        ..Default::default()
    };

    let mut sessions = state.sessions.lock().await;
    if let Some(s) = sessions.get_mut(session_id) {
        s.client_id = Some(session_id.to_string());
    }

    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
    };

    let _frame = serialize_frame(&resp_header, Some(&response.encode_to_vec()))?;
    info!(session_id, "ConnectResponse");

    Ok(())
}

// --- AuthenticationService ---

async fn handle_authentication_service(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<()> {
    if header.is_response.unwrap_or(false) {
        return Ok(());
    }

    match method_id {
        // Logon (method 1)
        1 => handle_logon(state, session_id, header, body).await?,
        _ => warn!(method_id, "unknown auth method"),
    }

    Ok(())
}

async fn handle_logon(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<()> {
    let req = if let Some(b) = body {
        LogonRequest::decode(b)?
    } else {
        LogonRequest::default()
    };

    info!(
        session_id,
        program = ?req.program,
        platform = ?req.platform,
        locale = ?req.locale,
        email = ?req.email,
        build = req.application_version,
        "LogonRequest"
    );

    // Validate program (only "WoW" is supported).
    if req.program.as_deref() != Some("WoW") {
        send_logon_result(state, session_id, header, 1, None).await?;
        return Ok(());
    }

    // For now, authenticate successfully for any connection.
    // In M18 full, this validates cached_web_credentials.
    let session_key: [u8; 64] = std::array::from_fn(|_| (uuid::Uuid::new_v4().as_u128() & 0xFF) as u8);
    let login_ticket = format!(
        "US-{}-{}",
        uuid::Uuid::new_v4().to_string().replace('-', ""),
        session_id
    );

    let mut sessions = state.sessions.lock().await;
    if let Some(s) = sessions.get_mut(session_id) {
        s.authenticated = true;
        s.platform = req.platform;
        s.locale = req.locale;
        s.build = req.application_version;
        s.game_accounts.push(tavern_bgs::GameAccountHandle {
            id: 1,
            program: 0x576f57, // "WoW"
            region: 1,
        });
    }
    drop(sessions);

    send_logon_result(
        state,
        session_id,
        header,
        0,
        Some((&session_key, &login_ticket)),
    )
    .await?;
    info!(session_id, "OnLogonComplete success");

    Ok(())
}

async fn send_logon_result(
    state: &Arc<BgsState>,
    session_id: &str,
    _header: &Header,
    error_code: u32,
    credentials: Option<(&[u8; 64], &str)>,
) -> anyhow::Result<()> {
    let sessions = state.sessions.lock().await;
    let session = sessions.get(session_id);

    let mut result = LogonResult {
        error_code,
        ..Default::default()
    };

    if error_code == 0 {
        if let Some((key, ticket)) = credentials {
            result.session_key = Some(key.to_vec());
            result.login_ticket = Some(ticket.to_string().into());
        }
        if let Some(s) = session {
            let gh = tavern_bgs::GameAccountHandle {
                id: 1,
                program: 0x576f57,
                region: 1,
            };
            result.game_account.push(gh);
            result.battle_tag = s.battle_tag.clone();
        }
    }

    let on_complete_header = Header {
        service_id: Some(1),
        method_id: Some(1),
        token: Some(0),
        service_hash: Some(service_hash::AUTHENTICATION_LISTENER as u64),
        is_response: Some(false),
        ..Default::default()
    };

    let _frame = serialize_frame(&on_complete_header, Some(&result.encode_to_vec()))?;

    Ok(())
}

// --- GameUtilitiesService (for 1.13.2 realm list) ---

async fn handle_game_utilities(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    method_id: u32,
    _body: Option<&[u8]>,
) -> anyhow::Result<()> {
    info!(session_id, method_id, "GameUtilities");
    // Stub for now — returns empty response.
    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
    };
    let _frame = serialize_frame(&resp_header, None)?;
    Ok(())
}

// --- AccountService ---

async fn handle_account_service(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    method_id: u32,
    _body: Option<&[u8]>,
) -> anyhow::Result<()> {
    info!(session_id, method_id, "AccountService");
    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
    };
    let _frame = serialize_frame(&resp_header, None)?;
    Ok(())
}

// --- SessionService ---

async fn handle_session_service(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<()> {
    if header.is_response.unwrap_or(false) {
        return Ok(());
    }

    match method_id {
        1 => handle_create_session(state, session_id, header, body).await?,
        3 => handle_destroy_session(state, session_id, header, body).await?,
        // 2 = RestoreSession, 4 = GetSessionState, 5 = MarkAlive
        _ => info!(session_id, method_id, "unknown session method"),
    }

    Ok(())
}

#[allow(unused_variables)]
async fn handle_create_session(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<()> {
    let req = if let Some(b) = body {
        CreateSessionRequest::decode(b)?
    } else {
        CreateSessionRequest::default()
    };

    let sid = SessionId {
        account_id: None,
        game_account: req.game_account.clone(),
        instance_id: Some(session_id.to_string()),
        region: Some(1),
    };

    let variables = SessionVariables {
        keep_alive_interval: Some(50),
        idle_timeout: Some(600),
    };

    let response = CreateSessionResponse {
        session_id: Some(sid),
        variables: Some(variables),
    };

    info!(session_id, ?req.game_account, "CreateSession");

    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
    };

    let _frame = serialize_frame(&resp_header, Some(&response.encode_to_vec()))?;
    Ok(())
}

async fn handle_destroy_session(
    state: &Arc<BgsState>,
    session_id: &str,
    _header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<()> {
    if let Some(b) = body {
        let _ = DestroySessionRequest::decode(b);
    }

    info!(session_id, "DestroySession");
    // Clean up client session state.
    let mut sessions = state.sessions.lock().await;
    sessions.remove(session_id);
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

    let state = Arc::new(BgsState {
        sessions: Mutex::new(std::collections::HashMap::new()),
    });

    let app = Router::new()
        .route("/", get(ws_handler))
        .with_state(state);

    info!(%bind_addr, "BGS server starting");
    let listener = TcpListener::bind(bind_addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
