// SPDX-License-Identifier: AGPL-3.0-only

//! BGS WebSocket server — accepts WSS connections with subprotocol
//! `v1.rpc.battle.net`, dispatches RPC frames to service handlers.
//!
//! Milestone 17: transport + ConnectionService.Connect
//! Milestone 18: AuthenticationService, GameUtilitiesService, AccountService

mod game_utilities;
mod tcp_transport;

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::routing::get;
use futures_util::{SinkExt, StreamExt};
use prost::Message as _;
use prost::bytes::{Bytes, BytesMut};
use tavern_bgs::frame::{parse_frame, serialize_frame};
use tavern_bgs::service_hash;
use tavern_bgs::{
    ConnectRequest, ConnectResponse, CreateSessionRequest, CreateSessionResponse,
    DestroySessionRequest, Header, LogonRequest, LogonResult, ProcessId, SessionId,
    SessionVariables, VerifyWebCredentialsRequest,
};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tracing::{info, warn};

/// Per-client BGS session state.
#[derive(Debug, Default)]
pub struct BgsSession {
    pub client_id: Option<String>,
    pub authenticated: bool,
    pub _account_id: Option<u64>,
    pub battle_tag: Option<String>,
    pub game_accounts: Vec<tavern_bgs::GameAccountHandle>,
    pub platform: Option<String>,
    pub locale: Option<String>,
    pub build: Option<i32>,
}

/// Shared BGS server state.
pub struct BgsState {
    pub db: sqlx::PgPool,
    pub sessions: Mutex<std::collections::HashMap<String, BgsSession>>,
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
    let (mut sender, mut receiver) = ws.split();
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
                            let responses = dispatch_frame(
                                &state,
                                &session_id,
                                &frame.header,
                                frame.body.as_deref(),
                            )
                            .await;

                            match responses {
                                Ok(frames) => {
                                    for frame_bytes in frames {
                                        if let Err(e) =
                                            sender.send(Message::Binary(frame_bytes)).await
                                        {
                                            warn!(session_id, "WS send error: {e}");
                                            break;
                                        }
                                    }
                                }
                                Err(e) => {
                                    warn!(session_id, "frame dispatch error: {e}");
                                }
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
///
/// Returns zero or more response frame bytes to write to the transport.
/// Most handlers return a single response frame. The authentication push
/// path (VerifyWebCredentials → OnLogonComplete) returns two frames:
/// the NoData response to the request, plus the OnLogonComplete push.
pub async fn dispatch_frame(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let service_hash = header.service_hash.unwrap_or(0);
    let method_id = header.method_id.unwrap_or(0);

    match service_hash {
        // ConnectionService — same hash in v1 and v2.
        service_hash::CONNECTION_SERVICE => {
            handle_connection_service(state, session_id, header, method_id, body).await
        }
        // Authentication — v1 (game client) and v2 (desktop app).
        service_hash::AUTHENTICATION_SERVER_V1 | service_hash::AUTHENTICATION_SERVICE => {
            handle_authentication_service(state, session_id, header, method_id, body).await
        }
        // GameUtilities — v1 (game client) and v2 (desktop app).
        service_hash::GAME_UTILITIES_V1 | service_hash::GAME_UTILITIES_SERVICE => {
            handle_game_utilities(state, session_id, header, method_id, body).await
        }
        // AccountService — same hash in v1 and v2.
        service_hash::ACCOUNT_SERVICE => {
            handle_account_service(state, session_id, header, method_id, body).await
        }
        // SessionService — v2 only (desktop app).
        service_hash::SESSION_SERVICE => {
            handle_session_service(state, session_id, header, method_id, body).await
        }
        // ChallengeNotify — S→C listener, no C→S messages expected.
        service_hash::CHALLENGE_NOTIFY_V1 => {
            info!(
                session_id,
                method_id, "ChallengeNotify (listener, ignoring)"
            );
            Ok(Vec::new())
        }
        // Known v1 services — not yet implemented, log and ignore.
        //
        // 1.14.0 changes: PresenceService lost Ownership(5) and
        // SubscribeNotification(7). AccountService lost IsIgrAddress(15)
        // and UpdateParentalControlsAndCAIS.
        // GameUtilities lost GetPlayerVariables(3) and
        // GetAchievementsFile(9); gained RegisterUtilities(11) and
        // UnregisterUtilities(12).
        service_hash::USER_MANAGER_SERVICE_V1
        | service_hash::USER_MANAGER_NOTIFY_V1
        | service_hash::FRIENDS_SERVICE_V1
        | service_hash::FRIENDS_NOTIFY_V1
        | service_hash::PRESENCE_SERVICE_V1
        | service_hash::PRESENCE_LISTENER_V1
        | service_hash::REPORT_SERVICE_V1
        | service_hash::RESOURCES_V1
        | service_hash::CLUB_MEMBERSHIP_SERVICE_V1
        | service_hash::CLUB_MEMBERSHIP_LISTENER_V1 => {
            info!(
                session_id,
                method_id, service_hash, "known v1 service (not implemented)"
            );
            Ok(Vec::new())
        }
        _ => {
            warn!(service_hash, method_id, "unknown service");
            Ok(Vec::new())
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
) -> anyhow::Result<Vec<Bytes>> {
    if method_id != 1 || header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
        ..Default::default()
    };

    let frame = serialize_frame(&resp_header, Some(&response.encode_to_vec()))?;
    info!(session_id, "ConnectResponse");

    Ok(vec![frame])
}

// --- AuthenticationService ---

async fn handle_authentication_service(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
    }

    match method_id {
        // Logon (method 1) — lean request, returns NoData.
        1 => handle_logon(state, session_id, header, body).await,
        // GenerateSSOToken (method 5) — issues SSO session ID + secret.
        5 => handle_generate_sso_token(state, session_id, header, body).await,
        // VerifyWebCredentials (method 7) — submits login ticket from
        // in-client or launcher login. On success, pushes OnLogonComplete.
        7 => handle_verify_web_credentials(state, session_id, header, body).await,
        // GenerateWebCredentials (method 8) — issues WEB_TOKEN for
        // launcher-login handoff (desktop app → game client).
        8 => handle_generate_web_credentials(state, session_id, header, body).await,
        // SelectGameAccount (method 9) — client picks a game account.
        9 => handle_select_game_account(state, session_id, header, body).await,
        // LogonUpdate (method 10) — server pushes auth state updates.
        10 => {
            info!(session_id, "LogonUpdate (no-op)");
            Ok(Vec::new())
        }
        _ => {
            warn!(method_id, "unknown auth method");
            Ok(Vec::new())
        }
    }
}

async fn handle_logon(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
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
        "LogonRequest (lean, returning NoData)"
    );

    // Validate program (only "WoW" is supported).
    if req.program.as_deref() != Some("WoW") {
        let resp_header = Header {
            service_id: header.service_id,
            method_id: header.method_id,
            token: header.token,
            service_hash: header.service_hash,
            is_response: Some(true),
            status: Some(1),
            ..Default::default()
        };
        let frame = serialize_frame(&resp_header, None)?;
        return Ok(vec![frame]);
    }

    // Store the logon metadata in the session for later use by
    // VerifyWebCredentials.
    {
        let mut sessions = state.sessions.lock().await;
        if let Some(s) = sessions.get_mut(session_id) {
            s.platform = req.platform;
            s.locale = req.locale;
            s.build = req.application_version;
        }
    }

    // Return NoData — the actual authentication result is pushed later via
    // OnLogonComplete after VerifyWebCredentials succeeds.
    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
        ..Default::default()
    };
    let frame = serialize_frame(&resp_header, None)?;

    Ok(vec![frame])
}

/// Handle `VerifyWebCredentials` (method 7): validate the login_ticket bytes
/// and push `OnLogonComplete` on success.
///
/// Returns two frames: the NoData response to VerifyWebCredentials, and the
/// OnLogonComplete push frame.
async fn handle_verify_web_credentials(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let req = if let Some(b) = body {
        VerifyWebCredentialsRequest::decode(b)?
    } else {
        warn!(session_id, "VerifyWebCredentials with empty body");
        return Ok(Vec::new());
    };

    let web_credentials = req.web_credentials.as_deref().unwrap_or(&[]);

    // Try to decode as a UTF-8 login ticket string.
    let ticket_str = match std::str::from_utf8(web_credentials) {
        Ok(s) => s,
        Err(_) => {
            warn!(
                session_id,
                "VerifyWebCredentials: invalid UTF-8 credentials"
            );
            return Ok(Vec::new());
        }
    };

    info!(session_id, ticket = ticket_str, "VerifyWebCredentials");

    // Validate the ticket against the service_tickets table.
    let consumed = tavern_db::service_tickets::consume(&state.db, ticket_str).await?;
    let account_id = match consumed {
        Some(ticket) => {
            info!(
                session_id,
                account_id = ticket.account_id,
                "ticket validated"
            );
            ticket.account_id
        }
        None => {
            warn!(
                session_id,
                "VerifyWebCredentials: ticket not found, expired, or already used"
            );
            let err_header = Header {
                service_id: header.service_id,
                method_id: header.method_id,
                token: header.token,
                service_hash: header.service_hash,
                is_response: Some(true),
                status: Some(1),
                ..Default::default()
            };
            let frame = serialize_frame(&err_header, None)?;
            return Ok(vec![frame]);
        }
    };

    // Generate session key and complete the authentication.
    let session_key: [u8; 64] =
        std::array::from_fn(|_| (uuid::Uuid::new_v4().as_u128() & 0xFF) as u8);

    {
        let mut sessions = state.sessions.lock().await;
        if let Some(s) = sessions.get_mut(session_id) {
            s.authenticated = true;
            s._account_id = Some(account_id as u64);
            s.game_accounts.push(tavern_bgs::GameAccountHandle {
                id: 1,
                program: 0x576f57, // "WoW"
                region: 1,
            });
        }
    }

    // Build the NoData response for VerifyWebCredentials.
    let verify_resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
        ..Default::default()
    };
    let verify_response = serialize_frame(&verify_resp_header, None)?;

    // Build the OnLogonComplete push frame.
    let on_complete_frame =
        build_on_logon_complete(state, session_id, 0, Some(&session_key)).await?;

    info!(
        session_id,
        "OnLogonComplete pushed after VerifyWebCredentials"
    );

    Ok(vec![verify_response, on_complete_frame])
}

/// Handle `GenerateSSOToken` (method 5): issues SSO session credentials.
///
/// The client calls this after successful `VerifyWebCredentials` to get
/// sso_id + sso_secret for the realm-join handoff. The sso_secret is
/// used as the client `secret` field in `Param_ClientInfo` during
/// `Command_RealmListTicketRequest_v1`.
async fn handle_generate_sso_token(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let req = if let Some(b) = body {
        tavern_bgs::GenerateSsoTokenRequest::decode(b)?
    } else {
        tavern_bgs::GenerateSsoTokenRequest::default()
    };

    info!(session_id, program = req.program, "GenerateSSOToken");

    // Check that the session is authenticated.
    let is_authenticated = {
        let sessions = state.sessions.lock().await;
        sessions
            .get(session_id)
            .map(|s| s.authenticated)
            .unwrap_or(false)
    };

    if !is_authenticated {
        warn!(session_id, "GenerateSSOToken: not authenticated");
        let err_header = Header {
            service_id: header.service_id,
            method_id: header.method_id,
            token: header.token,
            service_hash: header.service_hash,
            is_response: Some(true),
            status: Some(1),
            ..Default::default()
        };
        let frame = serialize_frame(&err_header, None)?;
        return Ok(vec![frame]);
    }

    // Generate SSO credentials.
    let sso_id = uuid::Uuid::new_v4().as_u128().to_le_bytes().to_vec();
    let sso_secret: Vec<u8> = (0..32)
        .map(|_| (uuid::Uuid::new_v4().as_u128() & 0xFF) as u8)
        .collect();

    let response = tavern_bgs::GenerateSsoTokenResponse {
        sso_id: Some(sso_id),
        sso_secret: Some(sso_secret),
    };

    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
        ..Default::default()
    };
    let frame = serialize_frame(&resp_header, Some(&response.encode_to_vec()))?;
    Ok(vec![frame])
}

/// Handle `GenerateWebCredentials` (method 8): issues a WEB_TOKEN for
/// launcher-login handoff.
///
/// The desktop app (Phoenix, BGS v2) calls this after its own Logon to
/// get a transferable token that the game client can present via
/// `VerifyWebCredentials` (method 7). This bridges the two BGS protocol
/// versions: v2 (desktop) → token → v1 (game).
async fn handle_generate_web_credentials(
    _state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let req = if let Some(b) = body {
        tavern_bgs::GenerateWebCredentialsRequest::decode(b)?
    } else {
        tavern_bgs::GenerateWebCredentialsRequest::default()
    };

    info!(session_id, program = req.program, "GenerateWebCredentials");

    // The web credentials are an opaque token. For now, generate a
    // random token. In a full implementation, this would be stored
    // server-side and bound to: account, game_account, program FourCC,
    // and expiration time.
    let token = format!(
        "WC-{}-{}",
        uuid::Uuid::new_v4().to_string().replace('-', ""),
        session_id
    );

    let response = tavern_bgs::GenerateWebCredentialsResponse {
        web_credentials: Some(token.as_bytes().to_vec()),
    };

    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
        ..Default::default()
    };
    let frame = serialize_frame(&resp_header, Some(&response.encode_to_vec()))?;
    Ok(vec![frame])
}

/// Handle `SelectGameAccount` (method 9): client selects a game account.
///
/// The client sends the EntityId of the game account it wants to use.
/// The server acknowledges with NoData. This is a no-op for single-account
/// setups but must return success for clients that call it.
async fn handle_select_game_account(
    _state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let req = if let Some(b) = body {
        tavern_bgs::SelectGameAccountRequest::decode(b)?
    } else {
        return Ok(Vec::new());
    };

    info!(
    session_id,
    game_account_id = ?req.game_account_id,
    "SelectGameAccount"
    );

    // Acknowledge with NoData.
    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
        ..Default::default()
    };
    let frame = serialize_frame(&resp_header, None)?;
    Ok(vec![frame])
}

/// Build the `OnLogonComplete` push frame (not a response to any request).
///
/// Returns the serialized frame bytes for the transport to write.
async fn build_on_logon_complete(
    state: &Arc<BgsState>,
    session_id: &str,
    error_code: u32,
    session_key: Option<&[u8; 64]>,
) -> anyhow::Result<Bytes> {
    let sessions = state.sessions.lock().await;
    let session = sessions.get(session_id);

    let mut result = LogonResult {
        error_code,
        ..Default::default()
    };

    if error_code == 0 {
        if let Some(key) = session_key {
            result.session_key = Some(key.to_vec());
        }
        if let Some(s) = session {
            let gh = tavern_bgs::EntityId {
                high: 0x576f57, // "WoW"
                low: 1,
            };
            result.game_account_id.push(gh);
            result.battle_tag = s.battle_tag.clone();
        }
    }

    let on_complete_header = Header {
        service_id: 1,
        method_id: Some(5),
        token: 0,
        service_hash: Some(service_hash::AUTHENTICATION_CLIENT_V1),
        is_response: Some(false),
        ..Default::default()
    };

    serialize_frame(&on_complete_header, Some(&result.encode_to_vec())).map_err(Into::into)
}

// --- GameUtilitiesService (for 1.13.2 realm list) ---

async fn handle_game_utilities(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
    }

    match method_id {
        // ProcessClientRequest (method 1) — realm list, realm join, etc.
        1 => {
            let body = body.unwrap_or(&[]);
            game_utilities::handle_process_client_request(state, session_id, header, body).await
        }
        // Removed in 1.14.0:
        3 => {
            info!(session_id, "GetPlayerVariables (removed in 1.14.0)");
            Ok(Vec::new())
        }
        9 => {
            info!(session_id, "GetAchievementsFile (removed in 1.14.0)");
            Ok(Vec::new())
        }
        // Added in 1.14.0:
        11 => {
            info!(session_id, "RegisterUtilities");
            // Return a client_id string for instance routing.
            let client_id = uuid::Uuid::new_v4().to_string();
            let response = tavern_bgs::ClientResponse {
                attribute: vec![tavern_bgs::Attribute {
                    name: "Param_ClientId".to_string(),
                    value: tavern_bgs::Variant {
                        string_value: Some(client_id),
                        ..Default::default()
                    },
                }],
            };
            let resp_header = Header {
                service_id: header.service_id,
                method_id: header.method_id,
                token: header.token,
                service_hash: header.service_hash,
                is_response: Some(true),
                status: Some(0),
                ..Default::default()
            };
            let frame = serialize_frame(&resp_header, Some(&response.encode_to_vec()))?;
            Ok(vec![frame])
        }
        12 => {
            info!(session_id, "UnregisterUtilities");
            let resp_header = Header {
                service_id: header.service_id,
                method_id: header.method_id,
                token: header.token,
                service_hash: header.service_hash,
                is_response: Some(true),
                status: Some(0),
                ..Default::default()
            };
            let frame = serialize_frame(&resp_header, None)?;
            Ok(vec![frame])
        }
        _ => {
            info!(session_id, method_id, "GameUtilities — unknown method");
            let resp_header = Header {
                service_id: header.service_id,
                method_id: header.method_id,
                token: header.token,
                service_hash: header.service_hash,
                is_response: Some(true),
                status: Some(0),
                ..Default::default()
            };
            let frame = serialize_frame(&resp_header, None)?;
            Ok(vec![frame])
        }
    }
}

// --- AccountService ---

async fn handle_account_service(
    _state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    method_id: u32,
    _body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
    }

    // AccountService method IDs from RE docs (aurora-rpc-catalog.md):
    // 13 = ResolveAccount, 25 = Subscribe, 26 = Unsubscribe,
    // 30 = GetAccountState, 31 = GetGameAccountState, 32 = GetLicenses,
    // 33 = GetGameTimeRemainingInfo, 34 = GetGameSessionInfo,
    // 35 = GetCAISInfo, 37 = GetAuthorizedData,
    // 44 = GetSignedAccountState
    //
    // Removed in 1.14.0:
    // 15 = IsIgrAddress
    // (UpdateParentalControlsAndCAIS also removed — no method ID assigned)
    let method_name = match method_id {
        13 => "ResolveAccount",
        25 => "Subscribe",
        26 => "Unsubscribe",
        30 => "GetAccountState",
        31 => "GetGameAccountState",
        32 => "GetLicenses",
        33 => "GetGameTimeRemainingInfo",
        34 => "GetGameSessionInfo",
        35 => "GetCAISInfo",
        37 => "GetAuthorizedData",
        44 => "GetSignedAccountState",
        _ => "unknown",
    };
    info!(session_id, method_id, method_name, "AccountService");

    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
        ..Default::default()
    };
    let frame = serialize_frame(&resp_header, None)?;
    Ok(vec![frame])
}

// --- SessionService ---

async fn handle_session_service(
    state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
    }

    match method_id {
        1 => handle_create_session(state, session_id, header, body).await,
        3 => handle_destroy_session(state, session_id, header, body).await,
        // 2 = RestoreSession, 4 = GetSessionState, 5 = MarkAlive
        _ => {
            info!(session_id, method_id, "unknown session method");
            Ok(Vec::new())
        }
    }
}

async fn handle_create_session(
    _state: &Arc<BgsState>,
    session_id: &str,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let req = if let Some(b) = body {
        CreateSessionRequest::decode(b)?
    } else {
        CreateSessionRequest::default()
    };

    let sid = SessionId {
        account_id: None,
        game_account: req.game_account,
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
        ..Default::default()
    };

    let frame = serialize_frame(&resp_header, Some(&response.encode_to_vec()))?;
    Ok(vec![frame])
}

async fn handle_destroy_session(
    state: &Arc<BgsState>,
    session_id: &str,
    _header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if let Some(b) = body {
        let _ = DestroySessionRequest::decode(b);
    }

    info!(session_id, "DestroySession");
    let mut sessions = state.sessions.lock().await;
    sessions.remove(session_id);
    Ok(Vec::new())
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

    let database_url = std::env::var("DATABASE_URL").context("DATABASE_URL not set")?;
    let db = tavern_db::connect(&database_url).await?;

    let state = Arc::new(BgsState {
        db,
        sessions: Mutex::new(std::collections::HashMap::new()),
    });

    let app = Router::new()
        .route("/", get(ws_handler))
        .with_state(state.clone());

    info!(%bind_addr, "BGS WebSocket server starting");
    let listener = TcpListener::bind(bind_addr).await?;

    // Start raw TCP listener for WoW Classic 1.13.2 (port 1119).
    let tcp_bind_addr: SocketAddr = std::env::var("TCP_BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:1119".to_string())
        .parse()
        .context("invalid TCP_BIND_ADDR")?;
    let tcp_state = state.clone();
    tokio::spawn(async move {
        if let Err(e) =
            tcp_transport::start_tcp_listener(&tcp_bind_addr.to_string(), tcp_state).await
        {
            tracing::error!("TCP transport error: {e}");
        }
    });

    axum::serve(listener, app).await?;

    Ok(())
}
