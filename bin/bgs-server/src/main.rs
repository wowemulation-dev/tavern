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
use rand::RngCore as _;
use tavern_bgs::frame::{parse_frame, serialize_frame};
use tavern_bgs::method_id;
use tavern_bgs::service_hash;
use tavern_bgs::*;
use tavern_bgs::{
    AcceptInvitationRequest, AcceptInvitationRequestV2, AcceptInvitationRequestV3, AccountId,
    AccountLevelInfo, AccountState, AddRecentPlayersRequest, AddRecentPlayersRequestV2,
    AdvanceClearTimeNotification, AdvanceClearTimeRequest, AdvanceStreamMentionViewTimeRequest,
    AdvanceViewTimeNotification, AdvanceViewTimeRequest, AssignRoleRequest,
    AttributeChangedNotification, AttributeV2, BatchSubscribeRequest, BatchSubscribeRequestV2,
    BatchSubscribeResponse, BatchUnsubscribeRequest, BatchUnsubscribeRequestV2, BindResponse,
    BlockListState, BlockPlayerRequest, BlockPlayerRequestV2, BlockedPlayer,
    BlockedPlayerAddedNotification, BlockedPlayerAddedNotificationV2,
    BlockedPlayerRemovedNotification, BlockedPlayerRemovedNotificationV2, BlockedPlayerV2, Channel,
    ChannelAddedNotification, ChannelDescription, ChannelId, ChannelInvitation,
    ChannelMembershipState, ChannelMessage, ChannelRemovedNotification, ClearRecentPlayersRequest,
    ClearRecentPlayersRequestV2, ClubDescription, ClubInvitation, ClubMembershipDescription,
    ClubMembershipGetStateOptions, ClubMembershipState, ClubPosition, ClubSharedSettings,
    ClubSharedSettingsAssignment, ConnectRequest, ConnectResponse, ContentHandle,
    ContentHandleRequest, CreateChannelRequest, CreateChannelSttTokenRequest,
    CreateChannelSttTokenResponse, CreateFriendshipRequest, CreateLabelRequest,
    CreateLabelResponse, CreateLoginCredentialsRequest, CreateLoginCredentialsResponse,
    CreateSessionRequest, CreateSessionResponse, DeclineInvitationRequest,
    DeclineInvitationRequestV2, DestroySessionRequest, DisconnectNotification,
    DissolveChannelRequest, EncryptRequest, EntityId, EventOrder, ExternalChallengeNotification,
    Field, FieldKey, FieldOperation, Friend, FriendAddedNotification, FriendNotification,
    FriendOfFriend, FriendOfFriendV2, FriendRemovedNotification, FriendStateAssignment, FriendV2,
    GameAccountHandle, GameAccountHandleV2, GameAccountList, GameAccountState, GameLevelInfo,
    GameSessionInfo, GameStatus, GameTimeInfo, GenerateAuthTokenResponse, GetAccountStateResponse,
    GetChannelRequest, GetChannelResponse, GetFacebookAccountLinkStatusRequest,
    GetFacebookAccountLinkStatusResponse, GetFacebookAuthCodeRequest, GetFacebookAuthCodeResponse,
    GetFacebookBnetFriendsRequest, GetFacebookSettingsRequest, GetFacebookSettingsResponse,
    GetFriendListRequest, GetFriendListResponse, GetFriendsResponse, GetGameAccountStateResponse,
    GetGameSessionInfoResponse, GetGameTimeRemainingInfoResponse, GetJoinVoiceTokenResponse,
    GetLabelsResponse, GetLicensesResponse, GetPublicChannelTypesResponse,
    GetReceivedInvitationsResponse, GetSentInvitationsResponse, GetStateRequest, GetStateRequestV2,
    GetStateRequestV3, GetStateRequestV4, GetStateResponse, GetStateResponseV2, GetStateResponseV3,
    GetStateResponseV4, GetStreamMentionsRequest, GetStreamMentionsResponse, GetVarRequest,
    GetVarResponse, GetWhisperHistoryRequest, GetWhisperHistoryResponse, Header, Identity,
    IgnoreInvitationRequest, IgnoreInvitationRequestV2, InvitationAddedNotification,
    InvitationNotification, InvitationRemovedNotification, IsFriendRequest, IsFriendResponse,
    JoinRequest, KickRequest, Label, LabelAssignment, LabelCreatedNotification,
    LabelRemovedNotification, LabelUpdatedNotification, LeaveRequest, LogonCompleteNotification,
    LogonQueueUpdateRequest, LogonRecord, LogonRequest, LogonRequestV2, LogonResult, Member,
    MemberAddedNotification, MemberAttributeChangedNotification, MemberDescriptionV2, MemberId,
    MemberRemovedNotification, MemberRoleChangedNotification, MessageId, MessageOrigin,
    Notification, NotificationReceivedNotification, NotificationV1, OperationType,
    OwnershipRequest, PassExternalBlockListRequest, PresenceField, PresenceFieldKey,
    PresenceFieldState, PresenceState, PresenceStateUpdatedNotification,
    PrivacyLevelChangedNotification, ProcessId, PublicChannelType, QueryRequest, QueryRequestV2,
    QueryRequestV3, QueryResponse, QueryResponseV2, QueryResponseV3, ReceivedInvitation,
    ReceivedInvitationAddedNotificationV2, ReceivedInvitationAddedNotificationV3,
    ReceivedInvitationRemovedNotificationV2, ReceivedInvitationRemovedNotificationV3,
    ReceivedInvitationV2, RecentPlayer, RecentPlayerRemovedAssignment, RecentPlayerV2,
    RecentPlayersAddedNotification, RecentPlayersAddedNotificationV2,
    RecentPlayersRemovedNotification, RecentPlayersRemovedNotificationV2, RecentPlayersState,
    RemoveFriendRequest, RemoveFriendRequestV2, RemoveLabelRequest, RemoveStreamMentionsRequest,
    RemovedFriendAssignment, RemovedInvitationAssignment, RenameLabelRequest,
    ResolveAccountResponse, RestoreSessionRequest, RestoreSessionResponse, RevokeInvitationRequest,
    RevokeInvitationRequestV2, RevokeInvitationRequestV3, SendInvitationRequest,
    SendInvitationRequestV2, SendInvitationRequestV3, SendInvitationTarget,
    SendMessageNotification, SendMessageRequest, SendNotificationRequest, SendReportRequest,
    SendSuggestionRequest, SendWhisperRequest, SendWhisperResponse, SentInvitation,
    SentInvitationAddedNotification, SentInvitationAddedNotificationV2,
    SentInvitationRemovedNotification, SentInvitationRemovedNotificationV2, SentInvitationV2,
    SessionCreatedNotification, SessionDestroyedNotification, SessionId, SessionKey,
    SessionQueueEndNotification, SessionQueueUpdatedNotification, SessionVariables,
    SetAttributeRequest, SetMemberAttributeRequest, SetPrivacyLevelRequest,
    SetTypingIndicatorRequest, SetTypingIndicatorRequestV2, SetVarRequest,
    SharedSettingsChangedNotification, StateChangedNotification, StreamMention,
    StreamMentionAdvanceViewTimeNotification, StreamMentionRemovedNotification,
    SubmitReportRequest, SubmitReportRequestV2, SubmitReportRequestV3, SubscribeNotification,
    SubscribeNotificationRequest, SubscribeRequestV4, SubscribeRequestV6, SubscribeResponse,
    SubscribeResponseV2, SubscribeResponseV3, SubscribeResponseV4, SubscribeResponseV5,
    SubscribeResponseV6, SubscribeResponseV7, SubscribeResponseV8, Suggestion,
    SuggestionAddedNotification, TitleTag, TypingIndicatorNotification,
    TypingIndicatorNotificationV2, UnassignRoleRequest, UnblockPlayerAssignment,
    UnblockPlayerRequest, UnblockPlayerRequestV2, UnsubscribeRequestV4, UnsubscribeRequestV6,
    UpdateClubSharedSettingsRequest, UpdateFriendStateNotification,
    UpdateFriendStateNotificationV2, UpdateFriendStateRequest, UpdateFriendStateRequestV2,
    UpdateRequest, UpdateRequestV2, UserDescriptionV2, VerifyAuthTokenRequest,
    VerifyWebCredentialsRequest, ViewFriendsRequest, ViewFriendsRequestV2, ViewFriendsResponse,
    ViewFriendsResponseV2, ViewMarker, Whisper, WhisperNotification, WhisperView,
};
use tokio::net::TcpListener;
use tracing::{info, warn};

static AUTH_SUCCESS: std::sync::OnceLock<opentelemetry::metrics::Counter<u64>> =
    std::sync::OnceLock::new();
static AUTH_FAILURE: std::sync::OnceLock<opentelemetry::metrics::Counter<u64>> =
    std::sync::OnceLock::new();
static BUILD_COUNTER: std::sync::OnceLock<opentelemetry::metrics::Counter<u64>> =
    std::sync::OnceLock::new();
static KICKED_COUNTER: std::sync::OnceLock<opentelemetry::metrics::Counter<u64>> =
    std::sync::OnceLock::new();
static LICENSE_COUNTER: std::sync::OnceLock<opentelemetry::metrics::Counter<u64>> =
    std::sync::OnceLock::new();
static GAME_TIME_HISTOGRAM: std::sync::OnceLock<opentelemetry::metrics::Histogram<f64>> =
    std::sync::OnceLock::new();
static STATUS_COUNTER: std::sync::OnceLock<opentelemetry::metrics::Counter<u64>> =
    std::sync::OnceLock::new();

/// Transport a BGS session arrived over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    /// Raw TCP/TLS 1119 (WoW banner + opcode multiplexer).
    Tcp,
    /// `v1.rpc.battle.net` WebSocket (desktop app).
    WebSocket,
}

/// The client dialect a session speaks. Drives the message shapes,
/// listener hashes, and push frames — not a version number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    /// v1 game client (1.13.0-1.15.8, 2.5.3, 3.4.3, 4.4.2, 5.5.3).
    V1Game,
    /// v2 game client (1.15.9+, 1.60.1.x Forever, 2.5.6+, 5.5.4+).
    V2Game,
    /// v2 desktop app (bna 2.50.6 Phoenix).
    V2Desktop,
}

impl Dialect {
    /// True for both v2 dialects (game client and desktop app).
    fn is_v2(self) -> bool {
        self != Dialect::V1Game
    }
}

/// Per-game-account state loaded from the database at auth time.
#[derive(Debug, Clone)]
pub struct GameAccountInfo {
    pub id: i64,
    pub name: String,
    pub region: i16,
    pub is_suspended: bool,
    pub is_banned: bool,
    pub suspension_expires: Option<i64>,
    pub game_time_expires: Option<i64>,
}

/// Per-client BGS session state.
#[derive(Debug)]
pub struct BgsSession {
    pub id: String,
    pub client_id: Option<String>,
    pub authenticated: bool,
    pub _account_id: Option<u64>,
    pub battle_tag: Option<String>,
    pub game_accounts: Vec<tavern_bgs::GameAccountHandle>,
    pub game_account_info: Vec<GameAccountInfo>,
    pub licenses: Vec<tavern_bgs::AccountLicense>,
    pub per_game_account_licenses: std::collections::HashMap<i64, Vec<tavern_bgs::AccountLicense>>,
    pub platform: Option<String>,
    pub locale: Option<String>,
    pub build: Option<i32>,
    pub queued: bool,
    /// Detected client dialect (v1 game, v2 game, v2 desktop).
    pub dialect: Option<Dialect>,
    /// Transport the session arrived over.
    pub transport: Transport,
    /// v2 auth token state: the challenge token minted at
    /// `LogonRequestV2` (consumed at `VerifyAuthToken`) or the cached
    /// token minted at `GenerateAuthToken` (presented at the next
    /// logon). Both are persisted in `v2_auth_tokens` by kind.
    pub pending_auth_token: Option<String>,
    /// BGS session key (64 bytes) generated at VerifyWebCredentials. Sent
    /// back to the client as `Param_BnetSessionKey` in the realm-join
    /// response (game-server TLS material for the world handshake).
    pub session_key: Option<[u8; 64]>,
}

impl BgsSession {
    fn new(id: String, transport: Transport) -> Self {
        Self {
            id,
            client_id: None,
            authenticated: false,
            _account_id: None,
            battle_tag: None,
            game_accounts: Vec::new(),
            game_account_info: Vec::new(),
            licenses: Vec::new(),
            per_game_account_licenses: std::collections::HashMap::new(),
            platform: None,
            locale: None,
            build: None,
            queued: false,
            dialect: None,
            transport,
            pending_auth_token: None,
            session_key: None,
        }
    }
}

/// Presence v2 field key: (title_id, group, field, unique_id).
type PresenceFieldKeyTuple = (u32, u32, u32, u64);

/// Presence v2 per-account field map.
type PresenceFieldMap = dashmap::DashMap<PresenceFieldKeyTuple, tavern_bgs::PresenceField>;

/// Presence v1 field key: (program, group, field, unique_id).
type PresenceV1FieldKey = (u32, u32, u32, u64);

/// Presence v1 per-entity field map.
type PresenceV1FieldMap = dashmap::DashMap<PresenceV1FieldKey, Field>;

/// Friends v2 invitation record (in-memory).
#[derive(Debug, Clone)]
pub struct FriendInvitationRecord {
    pub id: u64,
    pub from: u64,
    pub to: u64,
    pub level: u32,
    pub program: u32,
    pub attributes: Vec<AttributeV2>,
    pub creation_time_s: u64,
    pub note: Option<String>,
    pub title_tag: Option<TitleTag>,
    pub target_name: Option<String>,
    pub inviter_battle_tag: Option<String>,
    pub inviter_full_name: Option<String>,
}

/// Friends v1 invitation record (in-memory).
///
/// `SendInvitationRequest.params` carries only `InvitationParams`
/// (message/expiration). Role and attributes travel in the client's
/// proto2 extension (`FriendInvitationParams`, field 103); prost has no
/// proto2 extensions, so those stay empty for v1 invitations.
#[derive(Debug, Clone)]
pub struct FriendInvitationRecordV1 {
    pub id: u64,
    pub from: u64,
    pub to: u64,
    pub inviter_name: Option<String>,
    pub invitee_name: Option<String>,
    pub invitation_message: Option<String>,
    pub creation_time: u64,
    pub expiration_time: Option<u64>,
    pub program: u32,
}

/// Channel v2 invitation record (in-memory): invitation plus target account.
#[derive(Debug, Clone)]
pub struct ChannelInvitationRecord {
    pub from: u64,
    pub to: u64,
    pub invitation: ChannelInvitation,
}

/// An entry in the login or session queue.
pub struct QueueEntry {
    push_tx: tokio::sync::mpsc::UnboundedSender<prost::bytes::Bytes>,
    /// Identifies the queued session so `complete_authentication` stores
    /// its `OnLogonComplete` frame in the right entry (not the first one
    /// with a free slot).
    session_id: String,
    dialect: Dialect,
    /// `true` for a desktop session-queue entry (a queued `RestoreSession`),
    /// which is notified through `SessionListener.OnSessionQueueUpdated` /
    /// `OnSessionQueueEnd` (REA: bna `BattleNetSessions::RegisterServices`
    /// registers session-queue lambdas on `0xBCA72135` methods 5/6). `false`
    /// for a logon-queue entry, notified through the dialect's logon-queue
    /// listener (`AuthenticationListener` v2 / `AuthenticationClient` v1).
    session_queue: bool,
    /// Pre-computed frame(s) delivered to the client on dequeue. A logon
    /// entry carries its single `OnLogonComplete` push, stored later by
    /// `complete_authentication`; a session-queue entry carries the
    /// `RestoreSessionResponse` + `OnSessionCreated` frames computed when the
    /// restore was queued. Empty while a logon client has not yet verified
    /// credentials.
    completion_frames: Vec<prost::bytes::Bytes>,
}

pub struct BgsState {
    pub db: sqlx::PgPool,
    pub active_logins: std::sync::atomic::AtomicU64,
    pub max_logins: u64,
    pub login_queue: std::sync::Mutex<std::collections::VecDeque<QueueEntry>>,
    pub push_channels:
        dashmap::DashMap<String, tokio::sync::mpsc::UnboundedSender<prost::bytes::Bytes>>,
    /// active_accounts: account_id → session_id. Enforces one session per account.
    pub active_accounts: dashmap::DashMap<u64, String>,
    /// Presence v2 fields: account id → field key (title, group, field,
    /// unique) → current `PresenceField`.
    pub presence_state: dashmap::DashMap<u64, PresenceFieldMap>,
    /// Presence v2 subscriptions: session id → subscribed account ids.
    pub presence_subscriptions: dashmap::DashMap<String, Vec<u64>>,
    /// Friends v2: account id → friend account id → Friend (per-account view).
    pub friends: dashmap::DashMap<u64, dashmap::DashMap<u64, FriendV2>>,
    /// Friends v2 invitations by id.
    pub friend_invitations: dashmap::DashMap<u64, FriendInvitationRecord>,
    /// Friends v2 labels: account id → label id → Label.
    pub friend_labels: dashmap::DashMap<u64, dashmap::DashMap<u32, Label>>,
    /// Sessions subscribed to FriendsListener notifications.
    pub friends_subscriptions: dashmap::DashMap<String, ()>,
    /// Next Friends v2 invitation id.
    pub next_friend_invitation_id: std::sync::atomic::AtomicU64,
    /// Next Friends v2 label id.
    pub next_friend_label_id: std::sync::atomic::AtomicU64,
    /// Friends v1: account id → friend account id → Friend (per-account view).
    pub friends_v1: dashmap::DashMap<u64, dashmap::DashMap<u64, Friend>>,
    /// Friends v1 invitations by id.
    pub friend_invitations_v1: dashmap::DashMap<u64, FriendInvitationRecordV1>,
    /// Sessions subscribed to FriendsNotify notifications.
    pub friends_v1_subscriptions: dashmap::DashMap<String, ()>,
    /// Next Friends v1 invitation id.
    pub next_friend_v1_invitation_id: std::sync::atomic::AtomicU64,
    /// Whisper v2 messages by generated MessageId.position.
    pub whispers: dashmap::DashMap<u64, Whisper>,
    /// Sessions subscribed to WhisperListener notifications.
    pub whisper_subscriptions: dashmap::DashMap<String, ()>,
    /// Next Whisper v2 MessageId.position.
    pub next_whisper_id: std::sync::atomic::AtomicU64,
    /// Whisper v2 view markers: (reader account, peer account) -> view time us.
    pub whisper_view_markers: dashmap::DashMap<(u64, u64), u64>,
    /// BlockList: account id → blocked account id → BlockedPlayer.
    pub blocked_players: dashmap::DashMap<u64, dashmap::DashMap<u64, BlockedPlayer>>,
    /// BlockList session-scoped blocks (`BlockPlayerForSession`):
    /// session id → blocked account id → BlockedPlayer.
    pub session_blocked_players: dashmap::DashMap<String, dashmap::DashMap<u64, BlockedPlayer>>,
    /// Sessions subscribed to BlockListListener notifications.
    pub block_list_subscriptions: dashmap::DashMap<String, ()>,
    /// UserManager v1 blocked players: account id → target low id → BlockedPlayerV2.
    pub user_manager_blocked: dashmap::DashMap<u64, dashmap::DashMap<u64, BlockedPlayerV2>>,
    /// UserManager session-scoped blocks: session id → target low id → BlockedPlayerV2.
    pub user_manager_session_blocked:
        dashmap::DashMap<String, dashmap::DashMap<u64, BlockedPlayerV2>>,
    /// UserManager v1 recent players: account id → entity low id → RecentPlayer.
    pub user_manager_recent: dashmap::DashMap<u64, dashmap::DashMap<u64, RecentPlayer>>,
    /// Sessions subscribed to UserManagerNotify notifications.
    pub user_manager_subscriptions: dashmap::DashMap<String, ()>,
    /// Presence v1 fields: entity low id → field key → Field.
    pub presence_v1_fields: dashmap::DashMap<u64, PresenceV1FieldMap>,
    /// Presence v1 subscriptions: session id → (account id, subscribed entity lows).
    pub presence_v1_subscriptions: dashmap::DashMap<String, (u64, Vec<u64>)>,
    /// DiagService variables: name → value.
    pub diag_vars: dashmap::DashMap<String, String>,
    /// RecentPlayers v1: account id → player account id → RecentPlayerV2.
    pub recent_players: dashmap::DashMap<u64, dashmap::DashMap<u64, RecentPlayerV2>>,
    /// Sessions subscribed to RecentPlayersListener notifications.
    pub recent_players_subscriptions: dashmap::DashMap<String, ()>,
    /// Channel v2 channels keyed by ChannelId.id.
    pub channels: dashmap::DashMap<u32, Channel>,
    /// Channel v2 message history: channel id → messages.
    pub channel_messages: dashmap::DashMap<u32, Vec<ChannelMessage>>,
    /// ChannelListener subscriptions: session id → channel ids.
    pub channel_subscriptions: dashmap::DashMap<String, Vec<u32>>,
    /// ChannelMembershipListener subscriptions: session id → ().
    pub channel_membership_subscriptions: dashmap::DashMap<String, ()>,
    /// Channel v2 invitations by id.
    pub channel_invitations: dashmap::DashMap<u64, ChannelInvitationRecord>,
    /// Next channel id.
    pub next_channel_id: std::sync::atomic::AtomicU32,
    /// Next channel invitation id.
    pub next_channel_invitation_id: std::sync::atomic::AtomicU64,
    /// Club membership v1 clubs by id.
    pub clubs: dashmap::DashMap<u64, ClubDescription>,
    /// Club members: club id → account ids.
    pub club_members: dashmap::DashMap<u64, Vec<u64>>,
    /// Club invitations by id → (target account, invitation).
    pub club_invitations: dashmap::DashMap<u64, (u64, ClubInvitation)>,
    /// Club shared settings per account.
    pub club_shared_settings: dashmap::DashMap<u64, ClubPosition>,
    /// Club stream mention view marker per account (microseconds).
    pub club_mention_view: dashmap::DashMap<u64, u64>,
    /// Club stream mentions per account.
    pub club_stream_mentions: dashmap::DashMap<u64, Vec<StreamMention>>,
    /// Sessions subscribed to ClubMembershipListener notifications.
    pub club_membership_subscriptions: dashmap::DashMap<String, ()>,
    /// ClubService v1 detail state: club id → full `Club` message.
    pub club_details: dashmap::DashMap<u64, Club>,
    /// ClubService streams: club id → stream id → Stream.
    pub club_streams: dashmap::DashMap<u64, dashmap::DashMap<u64, Stream>>,
    /// ClubService stream messages: (club id, stream id) → messages.
    pub club_stream_messages: dashmap::DashMap<(u64, u64), Vec<StreamMessage>>,
    /// ClubService member roles: (club id, account id) → role ids.
    pub club_member_roles: dashmap::DashMap<(u64, u64), Vec<u32>>,
    /// ClubService member state assignments: (club id, account id) → state.
    pub club_member_states: dashmap::DashMap<(u64, u64), MemberStateAssignment>,
    /// ClubService bans: club id → target account id → ClubBan.
    pub club_bans: dashmap::DashMap<u64, dashmap::DashMap<u64, ClubBan>>,
    /// ClubService tickets: club id → ticket id → ClubTicket.
    pub club_tickets: dashmap::DashMap<u64, dashmap::DashMap<String, ClubTicket>>,
    /// ClubService suggestions: club id → suggestion id → ClubSuggestion.
    pub club_suggestions: dashmap::DashMap<u64, dashmap::DashMap<u64, ClubSuggestion>>,
    /// ClubService settings: club id → ClubSettings.
    pub club_settings: dashmap::DashMap<u64, ClubSettings>,
    /// Sessions subscribed to ClubListener notifications: session → club ids.
    pub club_subscriptions: dashmap::DashMap<String, Vec<u64>>,
    /// Next ClubService club id.
    pub next_club_id: std::sync::atomic::AtomicU64,
    /// Next ClubService stream id.
    pub next_club_stream_id: std::sync::atomic::AtomicU64,
    /// Next ClubService stream message id.
    pub next_club_message_id: std::sync::atomic::AtomicU64,
    /// Next ClubService invitation id.
    pub next_club_invitation_id: std::sync::atomic::AtomicU64,
    /// Next ClubService suggestion id.
    pub next_club_suggestion_id: std::sync::atomic::AtomicU64,
    /// Next ClubService ticket id.
    pub next_club_ticket_id: std::sync::atomic::AtomicU64,
    /// World-server address handed to clients via `Param_ServerAddresses`
    /// in the `Command_RealmJoinRequest_v1` response (env `REALM_ADDRESS`,
    /// `REALM_PORT`). The realm server itself is an external integration;
    /// tavern stops at the join handoff.
    pub realm_ip: String,
    pub realm_port: u16,
    /// Base URL of the account server's web login, used to build the v2
    /// `OnExternalChallenge` login URL (env `WEB_LOGIN_BASE_URL`).
    pub web_login_base_url: String,
}

/// Build a rustls server config from a PEM certificate chain and private key.
///
/// Used for the 1.13.2 TCP listener (BGS_TLS_CERT / BGS_TLS_KEY); the
/// real client dials the BGS port over TLS, mirroring TrinityCore's
/// bnetserver. Left unset, the listener stays plaintext for the synthetic
/// test clients.
fn load_tls_server_config(cert_path: &str, key_path: &str) -> anyhow::Result<rustls::ServerConfig> {
    use std::io::BufReader;

    let certs = rustls_pemfile::certs(&mut BufReader::new(std::fs::File::open(cert_path)?))
        .collect::<Result<Vec<_>, _>>()?;
    let key = rustls_pemfile::private_key(&mut BufReader::new(std::fs::File::open(key_path)?))?
        .ok_or_else(|| anyhow::anyhow!("no private key found in {key_path}"))?;
    // Explicit provider: `ServerConfig::builder()` is deprecated in rustls
    // 0.23.49. The ring provider's own deprecation (no post-quantum key
    // agreement) is accepted — see `install_crypto_provider()`.
    #[allow(deprecated)]
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    Ok(rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(certs, key)?)
}

/// Install the ring crypto provider as the process default.
///
/// ring is a dependency-policy requirement (AGENTS.md: no `-sys` crates,
/// no aws-lc). `default_provider()` is deprecated in rustls 0.23.48+
/// because ring lacks post-quantum key agreement; that is an accepted
/// limitation — the WoW Classic clients do not negotiate PQ suites — and
/// aws-lc-rs is not an option under the dependency policy.
#[allow(deprecated)]
fn install_crypto_provider() {
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("install rustls CryptoProvider");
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
    let session_id = uuid::Uuid::new_v4().to_string();
    let mut session = BgsSession::new(session_id.clone(), Transport::WebSocket);
    let (mut sender, mut receiver) = ws.split();
    info!(session_id, "BGS connection established");

    let (push_tx, mut push_rx) = tokio::sync::mpsc::unbounded_channel();
    state.push_channels.insert(session_id.clone(), push_tx);

    let mut read_buf = BytesMut::new();

    loop {
        tokio::select! {
            msg = receiver.next() => {
                match msg {
                    Some(Ok(Message::Binary(data))) => {
                        read_buf.extend_from_slice(&data);
                        loop {
                            match parse_frame(&mut read_buf) {
                                Ok(Some(frame)) => {
                                    let responses = dispatch_frame(
                                        &state,
                                        &mut session,
                                        &frame.header,
                                        frame.body.as_deref(),
                                    )
                                    .await;

                                    match responses {
                                        Ok(frames) => {
                                            for fb in frames {
                                                if let Err(e) =
                                                    sender.send(Message::Binary(fb)).await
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
                    Some(Ok(Message::Close(_))) => break,
                    Some(Ok(Message::Ping(data))) => { let _ = data; }
                    Some(Err(e)) => {
                        warn!("WebSocket error: {e}");
                        break;
                    }
                    None => break,
                    _ => {}
                }
            }
            frame = push_rx.recv() => {
                match frame {
                    Some(data) => {
                        if let Err(e) = sender.send(Message::Binary(data)).await {
                            warn!(session_id, "push send error: {e}");
                            break;
                        }
                    }
                    None => break,
                }
            }
        }
    }

    state.push_channels.remove(&session_id);
    state.presence_subscriptions.remove(&session_id);
    state.friends_subscriptions.remove(&session_id);
    state.friends_v1_subscriptions.remove(&session_id);
    state.whisper_subscriptions.remove(&session_id);
    state.block_list_subscriptions.remove(&session_id);
    state.session_blocked_players.remove(&session_id);
    state.user_manager_subscriptions.remove(&session_id);
    state.user_manager_session_blocked.remove(&session_id);
    state.presence_v1_subscriptions.remove(&session_id);
    state.recent_players_subscriptions.remove(&session_id);
    state.channel_subscriptions.remove(&session_id);
    state.channel_membership_subscriptions.remove(&session_id);
    state.club_membership_subscriptions.remove(&session_id);
    state.club_subscriptions.remove(&session_id);
    // Remove from active_accounts if this was the active session for an account.
    if let Some(aid) = session._account_id {
        state
            .active_accounts
            .remove_if(&aid, |_, sid| sid == &session_id);
    }
    // Decrement the active login counter. Use a saturating decrement so an
    // uncounted connection (e.g. a restore-session or queued connection that
    // never incremented) cannot wrap the counter to u64::MAX and wedge the
    // login queue.
    state
        .active_logins
        .try_update(
            std::sync::atomic::Ordering::AcqRel,
            std::sync::atomic::Ordering::Acquire,
            |v| Some(v.saturating_sub(1)),
        )
        .unwrap_or_default();
    dequeue_next(&state);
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
    session: &mut BgsSession,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let service_hash = header.service_hash.unwrap_or(0);
    let method_id = header.method_id.unwrap_or(0);

    // Dialect detection: v1 and v2 use different service hashes and
    // message shapes. A differentiating frame refines a tentative v2
    // dialect (SessionService marks the desktop app; the v2 account and
    // game-utilities hashes mark the game client).
    update_dialect(session, service_hash);

    match service_hash {
        // ConnectionService — same hash in v1 and v2.
        service_hash::CONNECTION_SERVICE => {
            handle_connection_service(state, session, header, method_id, body).await
        }
        // Authentication — v1 (game client) and v2 (game client + desktop).
        service_hash::AUTHENTICATION_SERVER_V1 | service_hash::AUTHENTICATION_SERVICE_V2 => {
            handle_authentication_service(state, session, header, method_id, body).await
        }
        // GameUtilities — v1 (game client) and v2 (game client).
        service_hash::GAME_UTILITIES_V1 | service_hash::GAME_UTILITIES_V2 => {
            handle_game_utilities(state, session, header, service_hash, method_id, body).await
        }
        // AccountService — v1 and v2 desktop share the hash; the v2 game
        // client uses the v2 account service. Dispatch keys on the service
        // hash: the v1 (0x62DA0891) and v2 (0x22DC2464) method numbering
        // are distinct and must not cross arms.
        service_hash::ACCOUNT_SERVICE | service_hash::ACCOUNT_SERVICE_V2 => {
            handle_account_service(state, session, header, service_hash, method_id, body).await
        }
        // SessionService — v2 only (desktop app).
        service_hash::SESSION_SERVICE_V2 => {
            handle_session_service(state, session, header, method_id, body).await
        }
        // ChallengeNotify — S→C listener, no C→S messages expected.
        service_hash::CHALLENGE_NOTIFY_V1 => {
            info!(
                session_id = %session.id,
                method_id, "ChallengeNotify (listener, ignoring)"
            );
            Ok(Vec::new())
        }
        // AccountNotify — S→C listener for account state updates.
        // The server pushes OnAccountStateUpdated when subscribed.
        service_hash::ACCOUNT_NOTIFY_V1 => {
            info!(
                session_id = %session.id,
                method_id, "AccountNotify (listener, ignoring)"
            );
            Ok(Vec::new())
        }
        // Resources — v1 title icons (1.14.4+). GetTitleIcons (2) gets
        // a valid empty response; other methods keep the not-implemented
        // behavior.
        service_hash::RESOURCES_V1 => {
            handle_resources_service(session, header, method_id, body).await
        }
        // ClubMembership — all client generations (G0-G6).
        service_hash::CLUB_MEMBERSHIP_SERVICE_V1 => {
            handle_club_membership_service(state, session, header, method_id, body).await
        }
        // ClubMembershipListener — push service (S→C only).
        service_hash::CLUB_MEMBERSHIP_LISTENER_V1 => {
            info!(
                session_id = %session.id,
                method_id, "ClubMembershipListener (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // ClubService v1 — binary-only service (PLAN §E7).
        service_hash::CLUB_SERVICE_V1 => {
            handle_club_service(state, session, header, method_id, body).await
        }
        // ClubListener v1 — binary-only push service (S→C only). The
        // server sends notifications from the club handlers.
        service_hash::CLUB_LISTENER_V1 => {
            info!(
                session_id = %session.id,
                method_id, "ClubListener (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // Presence — v1 game client (G0-G3).
        service_hash::PRESENCE_SERVICE_V1 => {
            handle_presence_v1_service(state, session, header, method_id, body).await
        }
        // PresenceListener v1 — push service (S→C only).
        service_hash::PRESENCE_LISTENER_V1 => {
            info!(
                session_id = %session.id,
                method_id, "PresenceListener v1 (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // Presence — v2 game client and desktop (G4-G6).
        service_hash::PRESENCE_SERVICE_V2 => {
            handle_presence_service(state, session, header, method_id, body).await
        }
        // UserManager — v1 game client (G0-G2).
        service_hash::USER_MANAGER_SERVICE_V1 => {
            handle_user_manager_service(state, session, header, method_id, body).await
        }
        // UserManagerNotify — v1 push service (S→C only).
        service_hash::USER_MANAGER_NOTIFY_V1 => {
            info!(
                session_id = %session.id,
                method_id, "UserManagerNotify (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // Report v1 and v2 legacy — v1 game client (G0-G3).
        service_hash::REPORT_SERVICE_V1 => {
            handle_report_v1_service(state, session, header, method_id, body).await
        }
        service_hash::REPORT_SERVICE_V2_LEGACY => {
            handle_report_v2_legacy_service(state, session, header, method_id, body).await
        }
        // Report v3 — v2 game client and desktop (G4-G6).
        service_hash::REPORT_SERVICE_V2 => {
            handle_report_v3_service(state, session, header, method_id, body).await
        }
        // Channel — desktop app (G6).
        service_hash::CHANNEL_SERVICE_V2 => {
            handle_channel_service(state, session, header, method_id, body).await
        }
        // ChannelListener — desktop push service (S→C only).
        service_hash::CHANNEL_LISTENER_V2 => {
            info!(
                session_id = %session.id,
                method_id, "ChannelListener (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // ChannelMembership — desktop app (G6).
        service_hash::CHANNEL_MEMBERSHIP_SERVICE_V2 => {
            handle_channel_membership_service(state, session, header, method_id, body).await
        }
        // ChannelMembershipListener — desktop push service (S→C only).
        service_hash::CHANNEL_MEMBERSHIP_LISTENER_V2 => {
            info!(
                session_id = %session.id,
                method_id, "ChannelMembershipListener (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // SocialNetwork — desktop app (G6).
        service_hash::SOCIAL_NETWORK_SERVICE_V2 => {
            handle_social_network_service(state, session, header, method_id, body).await
        }
        // SocialNetworkListener — desktop push service (S→C only).
        service_hash::SOCIAL_NETWORK_LISTENER_V2 => {
            info!(
                session_id = %session.id,
                method_id, "SocialNetworkListener (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // RecentPlayers — desktop app (G6).
        service_hash::RECENT_PLAYERS_SERVICE_V2 => {
            handle_recent_players_service(state, session, header, method_id, body).await
        }
        // RecentPlayersListener — desktop push service (S→C only).
        service_hash::RECENT_PLAYERS_LISTENER_V2 => {
            info!(
                session_id = %session.id,
                method_id, "RecentPlayersListener (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // Diag — desktop app (G6).
        service_hash::DIAG_SERVICE_V2 => {
            handle_diag_service(state, session, header, method_id, body).await
        }
        // PublicationListener — desktop push service (S→C only).
        service_hash::PUBLICATION_LISTENER_V2 => {
            info!(
                session_id = %session.id,
                method_id, "PublicationListener (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // Voice — desktop app (G6).
        service_hash::VOICE_SERVICE_V2 => {
            handle_voice_service(state, session, header, method_id, body).await
        }
        // BlockList — v2 game client and desktop (G3-G6).
        service_hash::BLOCK_LIST_SERVICE_V2 => {
            handle_block_list_service(state, session, header, method_id, body).await
        }
        // BlockListListener — server push service (S→C only).
        service_hash::BLOCK_LIST_LISTENER_V2 => {
            info!(
                session_id = %session.id,
                method_id, "BlockListListener (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // Notification — v2 game client and desktop (G4-G6).
        service_hash::NOTIFICATION_SERVICE_V2 => {
            handle_notification_service(state, session, header, method_id, body).await
        }
        // NotificationListener — v2 push service (S→C only).
        service_hash::NOTIFICATION_LISTENER_V2 => {
            info!(
                session_id = %session.id,
                method_id, "NotificationListener (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // Legacy NotificationService v1 — binary-only service (PLAN §E7).
        // SendNotification is verified; Subscribe/Unsubscribe/Publish
        // request/response bindings remain unproven.
        service_hash::NOTIFICATION_SERVICE_V1_LEGACY => {
            handle_notification_v1_service(state, session, header, method_id, body).await
        }
        // Legacy NotificationListener v1 — binary-only push service (S→C
        // only); OnNotificationReceived is sent by the handler.
        service_hash::NOTIFICATION_LISTENER_V1_LEGACY => {
            info!(
                session_id = %session.id,
                method_id, "legacy NotificationListener v1 (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // Whisper — v2 game client and desktop (G4-G6).
        service_hash::WHISPER_SERVICE_V2 => {
            handle_whisper_service(state, session, header, method_id, body).await
        }
        // WhisperListener — v2 push service (S→C only). Frames arriving on
        // it are ignored.
        service_hash::WHISPER_LISTENER_V2 => {
            info!(
                session_id = %session.id,
                method_id, "WhisperListener (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // Friends — v1 game client (G0-G3).
        service_hash::FRIENDS_SERVICE_V1 => {
            handle_friends_v1_service(state, session, header, method_id, body).await
        }
        // FriendsNotify — v1 push service (S→C only). Frames arriving on
        // it are ignored.
        service_hash::FRIENDS_NOTIFY_V1 => {
            info!(
                session_id = %session.id,
                method_id, "FriendsNotify (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // Friends — v2 game client and desktop (G4-G6).
        service_hash::FRIENDS_SERVICE_V2 => {
            handle_friends_service(state, session, header, method_id, body).await
        }
        // SessionListener — v2 desktop push service (S→C only). The
        // server sends OnSessionCreated/OnSessionDestroyed on this
        // hash; frames arriving on it are ignored.
        service_hash::SESSION_LISTENER_V2 => {
            info!(
                session_id = %session.id,
                method_id, "SessionListener (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        // Listener push services (S→C only); frames arriving on them are
        // ignored. The server sends the actual pushes from the handlers.
        service_hash::FRIENDS_LISTENER_V2 | service_hash::PRESENCE_LISTENER_V2 => {
            info!(
                session_id = %session.id,
                method_id, service_hash, "listener service (S→C, ignoring)"
            );
            Ok(Vec::new())
        }
        _ => {
            warn!(service_hash, method_id, "unknown service");
            Ok(Vec::new())
        }
    }
}

/// Detect (or refine) the session dialect from an incoming service hash.
///
/// The v2 auth hash (`0xC02F8216`) is shared by the v2 game client and the
/// desktop app, so a tentative dialect is refined as differentiating frames
/// arrive: a `SessionService` frame marks the desktop app, and the v2
/// account / game-utilities hashes mark the game client.
fn update_dialect(session: &mut BgsSession, service_hash: u32) {
    use tavern_bgs::service_hash as sh;

    // Refine a tentative v2 dialect with a differentiating frame.
    if let Some(current) = session.dialect {
        match (current, service_hash) {
            (Dialect::V2Game, sh::SESSION_SERVICE_V2) => {
                session.dialect = Some(Dialect::V2Desktop);
            }
            (Dialect::V2Desktop, sh::ACCOUNT_SERVICE_V2 | sh::GAME_UTILITIES_V2) => {
                session.dialect = Some(Dialect::V2Game);
            }
            _ => {}
        }
    }

    if session.dialect.is_none() {
        // Only definitive hashes set the dialect. Shared hashes
        // (ConnectionService, the v1/v2-shared AccountService) leave it
        // unset until a differentiating frame arrives.
        let definitive = match service_hash {
            sh::AUTHENTICATION_SERVER_V1 | sh::GAME_UTILITIES_V1 => Some(Dialect::V1Game),
            // Desktop-only session services.
            sh::SESSION_SERVICE_V2 | sh::SESSION_LISTENER_V2 => Some(Dialect::V2Desktop),
            // Game-client-only v2 services.
            sh::ACCOUNT_SERVICE_V2 | sh::GAME_UTILITIES_V2 => Some(Dialect::V2Game),
            // Shared v2 auth hash — game or desktop. WebSocket transport
            // marks the desktop app; otherwise assume the game client and
            // refine when a differentiating frame arrives.
            sh::AUTHENTICATION_SERVICE_V2 | sh::AUTHENTICATION_LISTENER_V2 => {
                Some(if session.transport == Transport::WebSocket {
                    Dialect::V2Desktop
                } else {
                    Dialect::V2Game
                })
            }
            _ => None,
        };
        if let Some(d) = definitive {
            session.dialect = Some(d);
        }
    }
}

// --- ConnectionService ---

async fn handle_connection_service(
    _state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
    }

    match method_id {
        method_id::connection::CONNECT => handle_connect(session, header, body).await,
        method_id::connection::BIND => handle_connection_bind(header, body),
        method_id::connection::ECHO => handle_echo(header, body),
        method_id::connection::KEEP_ALIVE => handle_keep_alive(header),
        method_id::connection::ENCRYPT => handle_connection_encrypt(header, body),
        method_id::connection::REQUEST_DISCONNECT => handle_keep_alive(header),
        _ => Ok(Vec::new()),
    }
}

// --- ConnectionService handlers ---

/// ConnectionService Bind (2) — deprecated in bindless RPC mode. The
/// response is an empty BindResponse.
fn handle_connection_bind(header: &Header, body: Option<&[u8]>) -> anyhow::Result<Vec<Bytes>> {
    let req = if let Some(b) = body {
        tavern_bgs::BindRequest::decode(b)?
    } else {
        tavern_bgs::BindRequest::default()
    };
    info!(
        service_id = header.service_id,
        exported = req.exported_service.len(),
        imported = req.imported_service.len(),
        "ConnectionService Bind (obsolete)"
    );
    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
        ..Default::default()
    };
    let resp = BindResponse::default();
    Ok(vec![serialize_frame(
        &resp_header,
        Some(&resp.encode_to_vec()),
    )?])
}

/// ConnectionService Encrypt (6) — deprecated; returns NoData.
fn handle_connection_encrypt(header: &Header, body: Option<&[u8]>) -> anyhow::Result<Vec<Bytes>> {
    let _req = if let Some(b) = body {
        EncryptRequest::decode(b)?
    } else {
        EncryptRequest::default()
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
    Ok(vec![serialize_frame(&resp_header, None)?])
}

async fn handle_connect(
    session: &mut BgsSession,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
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

    session.client_id = Some(session.id.clone());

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
    info!(session_id = %session.id, "ConnectResponse");
    Ok(vec![frame])
}

fn handle_echo(header: &Header, body: Option<&[u8]>) -> anyhow::Result<Vec<Bytes>> {
    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
        ..Default::default()
    };
    let frame = serialize_frame(&resp_header, body)?;
    Ok(vec![frame])
}

fn handle_keep_alive(header: &Header) -> anyhow::Result<Vec<Bytes>> {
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

// --- AuthenticationService ---

async fn handle_authentication_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
    }

    match method_id {
        // Logon — v1 and v2 both use method 1, but the request shapes
        // differ (v1 `string program`, v2 `uint32 title_id`).
        method_id::authentication::LOGON => handle_logon(state, session, header, body).await,
        // v1: VerifyWebCredentials (method 7).
        method_id::authentication::VERIFY_CREDENTIALS => {
            handle_verify_web_credentials(state, session, header, body).await
        }
        // v2: VerifyAuthToken (method 2).
        method_id::authentication::VERIFY_AUTH_TOKEN => {
            handle_verify_auth_token(state, session, header, body).await
        }
        // v1: GenerateSSOToken (method 5).
        method_id::authentication::GENERATE_TOKEN => {
            handle_generate_sso_token(state, session, header, body).await
        }
        // v2: GenerateAuthToken (method 3).
        method_id::authentication::GENERATE_AUTH_TOKEN => {
            handle_generate_auth_token(state, session, header, body).await
        }
        // v1: GenerateWebCredentials (method 8) — launcher-login handoff.
        method_id::authentication::GENERATE_WEB_CREDENTIALS => {
            handle_generate_web_credentials(state, session, header, body).await
        }
        // v1: SelectGameAccount (method 6, deprecated).
        method_id::authentication::SELECT_GAME_ACCOUNT => {
            handle_select_game_account(state, session, header, body).await
        }
        method_id::authentication::LOGON_UPDATE => {
            info!(session_id = %session.id, "LogonUpdate (no-op)");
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
    session: &mut BgsSession,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let dialect = session.dialect.unwrap_or(Dialect::V1Game);
    // A1: a cached auth token presented in LogonOptions.auth_token
    // (issued by GenerateAuthToken after a previous logon). Checked
    // after metadata validation; a valid token completes the logon
    // without an external challenge.
    let mut v2_cached_token: Option<String> = None;
    let (platform, locale, build, allow_queue) = if dialect.is_v2() {
        let req = if let Some(b) = body {
            LogonRequestV2::decode(b)?
        } else {
            LogonRequestV2::default()
        };
        v2_cached_token = req
            .logon_options
            .as_ref()
            .and_then(|o| o.auth_token.as_ref())
            .map(|b| String::from_utf8_lossy(b).to_string());
        info!(
            session_id = %session.id,
            title_id = ?req.title_id,
            platform = ?req.platform,
            locale = ?req.locale,
            build = req.application_version,
            "LogonRequestV2"
        );
        // Validate title (only the WoW program FourCC "WoW" is supported).
        if req.title_id != Some(0x00576F57) {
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
        if req.application_version.is_none() || req.platform.is_none() || req.locale.is_none() {
            warn!(
                session_id = %session.id,
                "LogonRequestV2 missing mandatory client metadata"
            );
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
        (
            req.platform,
            req.locale,
            req.application_version.map(|v| v as i32),
            // v2 LogonOptions has no allow_logon_queue_notifications field.
            false,
        )
    } else {
        let req = if let Some(b) = body {
            LogonRequest::decode(b)?
        } else {
            LogonRequest::default()
        };
        info!(
            session_id = %session.id,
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
        if req.application_version.is_none() || req.platform.is_none() || req.locale.is_none() {
            warn!(
                session_id = %session.id,
                "LogonRequest missing mandatory client metadata"
            );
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
        (
            req.platform,
            req.locale,
            req.application_version,
            req.allow_logon_queue_notifications.unwrap_or(false),
        )
    };

    // Store the logon metadata in the session for later use by the
    // credential-verify step.
    if let Some(c) = BUILD_COUNTER.get() {
        let b = build.unwrap_or(0);
        let p = platform.clone().unwrap_or_else(|| "unknown".to_string());
        c.add(
            1,
            &[
                opentelemetry::KeyValue::new("build", b as i64),
                opentelemetry::KeyValue::new("platform", p),
            ],
        );
    }
    session.platform = platform;
    session.locale = locale;
    session.build = build;

    // Queue check: if opted in and at capacity, push queue update and enqueue.
    let queued = if allow_queue {
        let active = state
            .active_logins
            .load(std::sync::atomic::Ordering::Acquire);
        if active >= state.max_logins {
            let push_tx = state
                .push_channels
                .get(&session.id)
                .map(|r| r.value().clone())
                .unwrap();
            let position = {
                let mut q = state.login_queue.lock().unwrap();
                q.push_back(QueueEntry {
                    push_tx,
                    session_id: session.id.clone(),
                    dialect: session.dialect.unwrap_or(Dialect::V1Game),
                    session_queue: false,
                    completion_frames: Vec::new(),
                });
                q.len()
            };
            let frame = queue_update_frame(
                session.dialect.unwrap_or(Dialect::V1Game),
                position as u32,
                (position * 5) as u64,
                10,
            )?;
            // Push queue update through the push channel (server push).
            let _ = state.push_channels.get(&session.id).map(|r| r.send(frame));
            info!(
                session_id = %session.id,
                position,
                "client queued"
            );
            session.queued = true;
            true
        } else {
            state
                .active_logins
                .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
            false
        }
    } else {
        false
    };
    let _ = queued;

    // v2: mint an auth token and push OnExternalChallenge with the web
    // login URL. The account server binds the token to the account when
    // the web login completes; the client returns it via VerifyAuthToken.
    if dialect.is_v2() {
        // A1: cached-token logon. A valid cached token (GenerateAuthToken
        // after a previous logon) completes authentication without a
        // challenge; an invalid, revoked, or expired one falls through
        // to the challenge flow below.
        if let Some(tok) = v2_cached_token.as_deref() {
            if let Some(account_id) =
                tavern_db::v2_auth_tokens::validate_cached(&state.db, tok).await?
            {
                info!(
                    session_id = %session.id,
                    account_id, "cached auth token accepted — completing logon"
                );
                if let Some(c) = AUTH_SUCCESS.get() {
                    c.add(1, &[]);
                }
                return complete_authentication(state, session, account_id, header).await;
            }
            info!(
                session_id = %session.id,
                "cached auth token invalid, revoked, or expired — challenge flow"
            );
        }

        // Challenge token: single-use, short-lived, session-bound.
        // Persisted so VerifyAuthToken can enforce the session binding;
        // the account server binds it to the account at web login (A1).
        let token = hex::encode(rand::random::<[u8; 16]>());
        tavern_db::v2_auth_tokens::mint_challenge(&state.db, &token, &session.id).await?;
        session.pending_auth_token = Some(token.clone());
        let url = format!(
            "{}/client/login/external?externalChallenge=login&app=wow&authToken={}",
            state.web_login_base_url.trim_end_matches('/'),
            token
        );
        let (lh, _, _) = queue_push_params(dialect);
        let push_header = Header {
            service_id: 1,
            method_id: Some(method_id::authentication_listener::ON_EXTERNAL_CHALLENGE),
            token: 0,
            service_hash: Some(lh),
            is_response: Some(false),
            ..Default::default()
        };
        let body = ExternalChallengeNotification {
            request_token: Some(token),
            payload_type: Some("web_auth_url".to_string()),
            payload: Some(url.into_bytes()),
        };
        if let Ok(frame) = serialize_frame(&push_header, Some(&body.encode_to_vec())) {
            let _ = state.push_channels.get(&session.id).map(|r| r.send(frame));
        }
        info!(session_id = %session.id, "OnExternalChallenge pushed (v2)");
    }

    // Always return NoData — the LogonRequest is accepted.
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

/// If an existing session exists for this account, push a disconnect frame.
fn kick_existing_session(state: &Arc<BgsState>, account_id: u64, new_session_id: &str) {
    if let Some(old) = state
        .active_accounts
        .insert(account_id, new_session_id.to_string())
        .filter(|old| old != new_session_id)
        && let Some(tx) = state.push_channels.get(&old)
    {
        let dc = Header {
            service_id: 1,
            method_id: Some(method_id::connection::FORCE_DISCONNECT),
            token: 0,
            service_hash: Some(tavern_bgs::service_hash::CONNECTION_SERVICE),
            is_response: Some(false),
            ..Default::default()
        };
        let body = DisconnectNotification {
            error_code: tavern_bgs::result_code::ERROR_SESSION_DUPLICATE,
            reason: Some("logged in elsewhere".to_string()),
        };
        if let Ok(frame) = serialize_frame(&dc, Some(&body.encode_to_vec())) {
            let _ = tx.send(frame);
            if let Some(c) = KICKED_COUNTER.get() {
                c.add(1, &[]);
            }
        }
    }
}

/// Broadcast Boom to all connected clients during graceful shutdown.
fn broadcast_boom(state: &Arc<BgsState>) {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method_id::connection::FORCE_DISCONNECT),
        token: 0,
        service_hash: Some(tavern_bgs::service_hash::CONNECTION_SERVICE),
        is_response: Some(false),
        ..Default::default()
    };
    let body = DisconnectNotification {
        error_code: tavern_bgs::result_code::ERROR_SERVER_SHUTTING_DOWN,
        reason: Some("server shutting down".to_string()),
    };
    if let Ok(frame) = serialize_frame(&hdr, Some(&body.encode_to_vec())) {
        for entry in state.push_channels.iter() {
            let _ = entry.value().send(frame.clone());
        }
    }
}

/// Dequeue the next queue entry: push the queue-end frame for the entry's
/// queue kind, then its stored completion frame(s). A logon entry's single
/// `OnLogonComplete` push (if the client already verified credentials) rides
/// the dialect logon-queue listener; a session-queue entry carries the
/// pre-computed `RestoreSessionResponse` + `OnSessionCreated` frames on the
/// SessionListener. Restores do not consume a login slot, so only logon
/// admissions increment `active_logins`.
fn dequeue_next(state: &Arc<BgsState>) {
    let entry = {
        let mut q = state.login_queue.lock().unwrap();
        q.pop_front()
    };
    if let Some(entry) = entry {
        let end_frame = if entry.session_queue {
            session_queue_end_frame(0)
        } else {
            queue_end_frame(entry.dialect)
        };
        if let Ok(frame) = end_frame {
            let _ = entry.push_tx.send(frame);
        }
        if !entry.completion_frames.is_empty() {
            if !entry.session_queue {
                state
                    .active_logins
                    .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
            }
            for frame in entry.completion_frames {
                let _ = entry.push_tx.send(frame);
            }
        }
    }
}

/// `SessionListener.OnSessionQueueUpdated` (method 5) push for a queued
/// desktop session request. `avg_creation_time_ms`/`queued_time_ms` have no
/// Tavern source and stay unset.
fn session_queue_update_frame(position: u32) -> anyhow::Result<Bytes> {
    let note = SessionQueueUpdatedNotification {
        position: Some(position),
        avg_creation_time_ms: None,
        queued_time_ms: None,
    };
    session_listener_frame(method_id::session_listener::ON_SESSION_QUEUE_UPDATED, &note)
}

/// `SessionListener.OnSessionQueueEnd` (method 6) push. `status` semantics
/// are unproven (no capture); 0 is the neutral success value.
fn session_queue_end_frame(status: u32) -> anyhow::Result<Bytes> {
    let note = SessionQueueEndNotification {
        status: Some(status),
    };
    session_listener_frame(method_id::session_listener::ON_SESSION_QUEUE_END, &note)
}

fn queue_push_params(dialect: Dialect) -> (u32, u32, u32) {
    if dialect.is_v2() {
        (
            tavern_bgs::service_hash::AUTHENTICATION_LISTENER_V2,
            method_id::authentication_listener::ON_LOGON_QUEUE_UPDATE_V2,
            method_id::authentication_listener::ON_LOGON_QUEUE_END_V2,
        )
    } else {
        (
            tavern_bgs::service_hash::AUTHENTICATION_CLIENT_V1,
            method_id::authentication_listener::ON_LOGON_QUEUE_UPDATE,
            method_id::authentication_listener::ON_LOGON_QUEUE_END,
        )
    }
}

/// Encode a login-queue update push for the session's dialect.
///
/// v1 (AuthenticationClient `0x71240E35`, method 12): `LogonQueueUpdateRequest`
/// fields at the top level. v2 (AuthenticationListener `0x9DA8116B`, method
/// 2): `LogonQueueUpdateNotification { state = 1 }` wrapping a
/// `LogonQueueState` — verified in the 1.15.9.69722
/// `authentication_listener.proto`. The v1 body sent to a v2 client is a
/// shape error: the v2 notification has no top-level fields.
fn queue_update_frame(
    dialect: Dialect,
    position: u32,
    estimated_exit_s: u64,
    deviation_s: u64,
) -> anyhow::Result<Bytes> {
    let (hash, method, _) = queue_push_params(dialect);
    let push_header = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(hash),
        is_response: Some(false),
        ..Default::default()
    };
    let body = if dialect.is_v2() {
        tavern_bgs::LogonQueueUpdateNotification {
            state: Some(tavern_bgs::LogonQueueState {
                position: Some(position),
                estimated_queue_exit_time_s: Some(estimated_exit_s),
                exit_time_deviation_s: Some(deviation_s),
            }),
        }
        .encode_to_vec()
    } else {
        LogonQueueUpdateRequest {
            position,
            estimated_time: estimated_exit_s,
            eta_deviation_in_sec: deviation_s,
        }
        .encode_to_vec()
    };
    let frame = serialize_frame(&push_header, Some(&body))?;
    Ok(frame)
}

/// Encode a login-queue end push for the session's dialect. v2
/// `OnLogonQueueEnd` (method 3) takes `bgs.protocol.NoData` — an empty
/// body, not a v1 queue message (1.15.9.69722 `authentication_listener.proto`).
fn queue_end_frame(dialect: Dialect) -> anyhow::Result<Bytes> {
    let (hash, _, method) = queue_push_params(dialect);
    let end_header = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(hash),
        is_response: Some(false),
        ..Default::default()
    };
    let frame = serialize_frame(&end_header, None)?;
    Ok(frame)
}

fn spawn_queue_ticker(state: Arc<BgsState>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(5));
        loop {
            tick.tick().await;
            let q = state.login_queue.lock().unwrap();
            for (i, entry) in q.iter().enumerate() {
                // Session-queue entries are notified on the SessionListener;
                // logon entries on the dialect's logon-queue listener.
                let frame = if entry.session_queue {
                    session_queue_update_frame((i + 1) as u32)
                } else {
                    queue_update_frame(entry.dialect, (i + 1) as u32, ((i + 1) * 5) as u64, 10)
                };
                if let Ok(frame) = frame {
                    let _ = entry.push_tx.send(frame);
                }
            }
        }
    });
}

/// Handle `VerifyWebCredentials` (method 7): validate the login_ticket bytes
/// and push `OnLogonComplete` on success.
///
/// Returns two frames: the NoData response to VerifyWebCredentials, and the
/// OnLogonComplete push frame.
async fn handle_verify_web_credentials(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let req = if let Some(b) = body {
        VerifyWebCredentialsRequest::decode(b)?
    } else {
        warn!(session_id = %session.id, "VerifyWebCredentials with empty body");
        return Ok(Vec::new());
    };

    let web_credentials = req.web_credentials.as_deref().unwrap_or(&[]);

    // Try to decode as a UTF-8 login ticket string.
    let ticket_str = match std::str::from_utf8(web_credentials) {
        Ok(s) => s,
        Err(_) => {
            warn!(
                session_id = %session.id,
                "VerifyWebCredentials: invalid UTF-8 credentials"
            );
            if let Some(c) = AUTH_FAILURE.get() {
                c.add(1, &[]);
            }
            return Ok(Vec::new());
        }
    };

    info!(session_id = %session.id, ticket = ticket_str, "VerifyWebCredentials");

    // Validate the ticket against the service_tickets table.
    let consumed = tavern_db::service_tickets::consume(&state.db, ticket_str).await?;
    let account_id = match consumed {
        Some(ticket) => {
            info!(
                session_id = %session.id,
                account_id = ticket.account_id,
                "ticket validated"
            );
            if let Some(c) = AUTH_SUCCESS.get() {
                c.add(1, &[]);
            }
            ticket.account_id
        }
        None => {
            warn!(
                session_id = %session.id,
                "VerifyWebCredentials: ticket not found, expired, or already used"
            );
            if let Some(c) = AUTH_FAILURE.get() {
                c.add(1, &[]);
            }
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

    complete_authentication(state, session, account_id, header).await
}

/// Complete a successful authentication for a session: mint the session
/// key, load the account's game accounts and licenses, enforce account
/// status, and push `OnLogonComplete`. Returns the NoData response frame
/// plus the OnLogonComplete push frame (or just the NoData frame if the
/// client is queued). Shared by `VerifyWebCredentials` (v1) and
/// `VerifyAuthToken` (v2).
async fn complete_authentication(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    account_id: i64,
    header: &Header,
) -> anyhow::Result<Vec<Bytes>> {
    // Generate session key and complete the authentication.
    let mut session_key = [0u8; 64];
    rand::thread_rng().fill_bytes(&mut session_key);
    session.session_key = Some(session_key);

    session.authenticated = true;
    session._account_id = Some(account_id as u64);
    kick_existing_session(state, account_id as u64, &session.id);
    // Load the account's battle tag: LogonRecord, the v1/v2 AccountInfo
    // responses, and the persisted bgs_sessions row all read
    // session.battle_tag, and the account row is the only source. The
    // restore path sets it from the row; without this a fresh logon
    // carries an empty battle tag everywhere.
    if let Some(account) = tavern_db::accounts::find_by_id(&state.db, account_id).await? {
        session.battle_tag = Some(account.battletag);
    }
    // v2: persist the restorable session row. The desktop
    // RestoreSessionRequest (bna 2.50.6) presents the session key issued
    // in OnSessionCreated and carries no SSO id, so the row must exist
    // before the key can be redeemed. The v1 line keeps its own insert
    // at GenerateSSOToken, where the client explicitly requests the
    // credential. The sso_id is a random primary key; the v2 restore
    // path never reads it back.
    if session.dialect.is_some_and(|d| d.is_v2()) {
        let sso_id = uuid::Uuid::new_v4().as_u128().to_le_bytes().to_vec();
        if let Err(e) = tavern_db::bgs_sessions::insert(
            &state.db,
            &sso_id,
            account_id,
            session.battle_tag.as_deref().unwrap_or(""),
            session.build,
            session.platform.as_deref(),
            session.locale.as_deref(),
            session.session_key.as_ref().map(|k| k.as_slice()),
        )
        .await
        {
            warn!(session_id = %session.id, "v2 session row persist failed: {e}");
        }
    }
    // Load game accounts from the database.
    let ga_rows = tavern_db::game_accounts::find_by_account(&state.db, account_id).await?;

    session.game_accounts = ga_rows
        .iter()
        .map(|r| tavern_bgs::GameAccountHandle {
            id: r.id as u32,
            program: 0x576f57, // "WoW"
            region: r.region as u32,
        })
        .collect();

    session.game_account_info = ga_rows
        .iter()
        .map(|r| GameAccountInfo {
            id: r.id,
            name: r.name.clone(),
            region: r.region,
            is_suspended: r.is_suspended,
            is_banned: r.is_banned,
            suspension_expires: r.suspension_expires.map(|t| t.timestamp_millis()),
            game_time_expires: r.game_time_expires.map(|t| t.timestamp_millis()),
        })
        .collect();

    // Load licenses: account-level grants plus per-game-account grants.
    let lic_rows = tavern_db::account_licenses::find_by_account(&state.db, account_id).await?;
    let mut per_game: std::collections::HashMap<i64, Vec<tavern_bgs::AccountLicense>> =
        std::collections::HashMap::new();
    session.licenses = lic_rows
        .into_iter()
        .filter_map(|r| {
            let lic = tavern_bgs::AccountLicense {
                id: r.license_id as u32,
                expires: None,
            };
            match r.game_account_id {
                Some(ga_id) => {
                    per_game.entry(ga_id).or_default().push(lic);
                    None // game-account grants do not appear in the account list
                }
                None => Some(lic),
            }
        })
        .collect();
    session.per_game_account_licenses = per_game;

    // Record license metrics.
    if let Some(lc) = LICENSE_COUNTER.get() {
        for lic in &session.licenses {
            lc.add(
                1,
                &[opentelemetry::KeyValue::new("license_id", lic.id as i64)],
            );
        }
    }

    // Record game time histogram.
    if let Some(gt) = GAME_TIME_HISTOGRAM.get()
        && let Some(first) = session.game_account_info.first()
        && let Some(expires) = first.game_time_expires
    {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        let remaining_min = ((expires - now_ms).max(0) / 60_000) as f64;
        gt.record(remaining_min, &[]);
    }

    // Record account status metric.
    if let Some(sc) = STATUS_COUNTER.get() {
        let status = if session.game_account_info.iter().any(|g| g.is_banned) {
            "banned"
        } else if session.game_account_info.iter().any(|g| g.is_suspended) {
            "suspended"
        } else if session.game_account_info.iter().any(|g| {
            g.game_time_expires.is_some_and(|exp| {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as i64;
                exp < now
            })
        }) {
            "expired"
        } else {
            "ok"
        };
        sc.add(1, &[opentelemetry::KeyValue::new("status", status)]);
    }

    // Enforce account status: reject banned, suspended, or expired accounts.
    if session.game_account_info.iter().any(|g| g.is_banned) {
        warn!(session_id = %session.id, account_id, "account banned — rejecting login");
        let kick_body = DisconnectNotification {
            error_code: tavern_bgs::result_code::ERROR_GAME_ACCOUNT_BANNED,
            reason: Some("account banned".to_string()),
        };
        let kick_header = Header {
            service_id: 1,
            method_id: Some(method_id::connection::FORCE_DISCONNECT),
            token: 0,
            service_hash: Some(tavern_bgs::service_hash::CONNECTION_SERVICE),
            is_response: Some(false),
            ..Default::default()
        };
        let kick_frame = serialize_frame(&kick_header, Some(&kick_body.encode_to_vec()))?;
        return Ok(vec![kick_frame]);
    }

    if session.game_account_info.iter().any(|g| g.is_suspended) {
        warn!(session_id = %session.id, account_id, "account suspended — rejecting login");
        let kick_body = DisconnectNotification {
            error_code: tavern_bgs::result_code::ERROR_GAME_ACCOUNT_SUSPENDED,
            reason: Some("account suspended".to_string()),
        };
        let kick_header = Header {
            service_id: 1,
            method_id: Some(method_id::connection::FORCE_DISCONNECT),
            token: 0,
            service_hash: Some(tavern_bgs::service_hash::CONNECTION_SERVICE),
            is_response: Some(false),
            ..Default::default()
        };
        let kick_frame = serialize_frame(&kick_header, Some(&kick_body.encode_to_vec()))?;
        return Ok(vec![kick_frame]);
    }

    // Check if ALL game accounts have expired (no active subscription).
    let all_expired = !session.game_account_info.is_empty()
        && session.game_account_info.iter().all(|g| {
            g.game_time_expires.is_none_or(|exp| {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as i64;
                exp < now
            })
        });
    if all_expired {
        warn!(session_id = %session.id, account_id, "game time expired — rejecting login");
        let kick_body = DisconnectNotification {
            error_code: tavern_bgs::result_code::ERROR_GAME_ACCOUNT_NO_TIME,
            reason: Some("game time expired".to_string()),
        };
        let kick_header = Header {
            service_id: 1,
            method_id: Some(method_id::connection::FORCE_DISCONNECT),
            token: 0,
            service_hash: Some(tavern_bgs::service_hash::CONNECTION_SERVICE),
            is_response: Some(false),
            ..Default::default()
        };
        let kick_frame = serialize_frame(&kick_header, Some(&kick_body.encode_to_vec()))?;
        return Ok(vec![kick_frame]);
    }

    // Build the NoData response for the credential-verify call.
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
    let on_complete_frame = push_on_logon_complete(state, session, 0, Some(&session_key)).await?;

    if session.queued {
        // Store the OnLogonComplete frame in THIS session's queue entry —
        // matching on the session id, not the first entry with a free slot
        // (which could deliver another session's completion frame).
        if let Some(q_entry) = state
            .login_queue
            .lock()
            .unwrap()
            .iter_mut()
            .find(|e| e.session_id == session.id)
        {
            q_entry.completion_frames = vec![on_complete_frame];
        }
        info!(
            session_id = %session.id,
            "OnLogonComplete stored in queue"
        );
        Ok(vec![verify_response])
    } else {
        info!(
            session_id = %session.id,
            "OnLogonComplete pushed"
        );
        Ok(vec![verify_response, on_complete_frame])
    }
}

/// Handle `VerifyAuthToken` (v2 method 2): validate the challenge token
/// minted at `LogonRequestV2` and complete the authentication.
///
/// The token was bound to an account by the account server when the web
/// login completed; consuming it here (single-use, session-consistent per
/// PLAN.md A1) completes the BGS logon. Cached tokens are a separate
/// kind and are validated at logon, not here.
async fn handle_verify_auth_token(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let req = if let Some(b) = body {
        VerifyAuthTokenRequest::decode(b)?
    } else {
        warn!(session_id = %session.id, "VerifyAuthToken with empty body");
        return Ok(Vec::new());
    };

    let token = req
        .auth_token
        .as_deref()
        .map(|b| String::from_utf8_lossy(b).to_string())
        .unwrap_or_default();
    info!(session_id = %session.id, "VerifyAuthToken");

    // Consume the token against the v2_auth_tokens table. The session
    // check rejects a challenge token minted for a different session
    // (PLAN.md A1); session-unbound legacy rows stay consumable.
    let account_id =
        match tavern_db::v2_auth_tokens::consume(&state.db, &token, &session.id).await? {
            Some(id) => {
                info!(session_id = %session.id, account_id = id, "token validated");
                if let Some(c) = AUTH_SUCCESS.get() {
                    c.add(1, &[]);
                }
                id
            }
            None => {
                warn!(
                    session_id = %session.id,
                    "VerifyAuthToken: token not found, expired, or already used"
                );
                if let Some(c) = AUTH_FAILURE.get() {
                    c.add(1, &[]);
                }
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

    complete_authentication(state, session, account_id, header).await
}

/// Handle `GenerateAuthToken` (v2 method 3): mint a long-lived cached
/// auth token for the authenticated account (PLAN.md A1). The client
/// stores it and presents it in `LogonOptions.auth_token` at the next
/// logon; a valid token completes the logon without an external
/// challenge. Unauthenticated callers are rejected — a cached token is
/// an account credential, not a session convenience.
async fn handle_generate_auth_token(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let _ = body;
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "GenerateAuthToken: not authenticated");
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
    };

    // 32 bytes of entropy: long-lived bearer credential, revocable via
    // tavern_db::v2_auth_tokens::revoke / revoke_account.
    let token = hex::encode(rand::random::<[u8; 32]>());
    tavern_db::v2_auth_tokens::mint_cached(&state.db, &token, account_id as i64, &session.id)
        .await?;
    session.pending_auth_token = Some(token.clone());
    let resp = GenerateAuthTokenResponse {
        auth_token: Some(token.into_bytes()),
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
    let frame = serialize_frame(&resp_header, Some(&resp.encode_to_vec()))?;
    Ok(vec![frame])
}

/// Handle `GenerateSSOToken` (method 5): issues SSO session credentials.
///
/// The client calls this after successful `VerifyWebCredentials` to get
/// sso_id + sso_secret for the realm-join handoff. The sso_secret is
/// used as the client `secret` field in `Param_ClientInfo` during
/// `Command_RealmListTicketRequest_v1`.
async fn handle_generate_sso_token(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let req = if let Some(b) = body {
        tavern_bgs::GenerateSsoTokenRequest::decode(b)?
    } else {
        tavern_bgs::GenerateSsoTokenRequest::default()
    };

    info!(session_id = %session.id, program = req.program, "GenerateSSOToken");

    // Check that the session is authenticated.
    if !session.authenticated {
        warn!(session_id = %session.id, "GenerateSSOToken: not authenticated");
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
    let mut sso_secret = vec![0u8; 32];
    rand::thread_rng().fill_bytes(&mut sso_secret);

    // Persist the session for RestoreSession.
    let _ = tavern_db::bgs_sessions::insert(
        &state.db,
        &sso_id,
        session._account_id.unwrap_or(0) as i64,
        session.battle_tag.as_deref().unwrap_or(""),
        session.build,
        session.platform.as_deref(),
        session.locale.as_deref(),
        session.session_key.as_ref().map(|k| k.as_slice()),
    )
    .await;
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
    session: &mut BgsSession,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let req = if let Some(b) = body {
        tavern_bgs::GenerateWebCredentialsRequest::decode(b)?
    } else {
        tavern_bgs::GenerateWebCredentialsRequest::default()
    };

    info!(session_id = %session.id, program = req.program, "GenerateWebCredentials");

    // The web credentials are an opaque token. For now, generate a
    // random token. In a full implementation, this would be stored
    // server-side and bound to: account, game_account, program FourCC,
    // and expiration time.
    let token = format!(
        "WC-{}-{}",
        uuid::Uuid::new_v4().to_string().replace('-', ""),
        session.id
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
    session: &mut BgsSession,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let req = if let Some(b) = body {
        tavern_bgs::SelectGameAccountRequest::decode(b)?
    } else {
        return Ok(Vec::new());
    };

    info!(
        session_id = %session.id,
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
    _state: &Arc<BgsState>,
    session: &BgsSession,
    error_code: u32,
    session_key: Option<&[u8; 64]>,
) -> anyhow::Result<Bytes> {
    let mut result = LogonResult {
        error_code,
        ..Default::default()
    };

    if error_code == 0 {
        if let Some(key) = session_key {
            result.session_key = Some(key.to_vec());
        }
        // Push game accounts from the session.
        for ga in &session.game_accounts {
            result.game_account_id.push(tavern_bgs::EntityId {
                high: 0x576f57, // "WoW"
                low: ga.id as u64,
            });
        }
        result.battle_tag = session.battle_tag.clone();
    }

    let on_complete_header = Header {
        service_id: 1,
        method_id: Some(method_id::authentication_listener::ON_LOGON_COMPLETE),
        token: 0,
        service_hash: Some(service_hash::AUTHENTICATION_CLIENT_V1),
        is_response: Some(false),
        ..Default::default()
    };

    serialize_frame(&on_complete_header, Some(&result.encode_to_vec())).map_err(Into::into)
}

/// Build the v2 `LogonCompleteNotification` push body.
///
/// The v2 game client and the desktop app both parse
/// `LogonCompleteNotification`/`LogonRecord` (bgs-dialects.md). Field
/// numbers verified in the client descriptors.
fn build_logon_complete_notification(
    session: &BgsSession,
    error_code: u32,
    session_key: Option<&[u8; 64]>,
) -> LogonCompleteNotification {
    let record = if error_code == 0 {
        let mut record = LogonRecord {
            account_id: session._account_id,
            battle_tag: session.battle_tag.clone(),
            ..Default::default()
        };
        if let Some(key) = session_key {
            record.session_key = Some(key.to_vec());
        }
        // One GameAccountHandleV2 per game account of the battle.net
        // account. title_id is the program FourCC "WoW".
        for ga in &session.game_accounts {
            record.game_account.push(GameAccountHandleV2 {
                id: Some(ga.id as u64),
                title_id: Some(0x00576F57),
                region: Some(ga.region),
            });
        }
        Some(record)
    } else {
        None
    };
    LogonCompleteNotification {
        error_code: Some(error_code),
        record,
    }
}

/// Dispatch to the correct OnLogonComplete push shape based on dialect.
///
/// v1 game clients receive `LogonResult` on the v1 listener
/// (`0x71240E35`, method 5). Both v2 dialects receive
/// `LogonCompleteNotification` on the v2 listener (`0x9DA8116B`, method 1).
async fn push_on_logon_complete(
    state: &Arc<BgsState>,
    session: &BgsSession,
    error_code: u32,
    session_key: Option<&[u8; 64]>,
) -> anyhow::Result<Bytes> {
    let dialect = session.dialect.unwrap_or(Dialect::V1Game);
    if dialect.is_v2() {
        let result = build_logon_complete_notification(session, error_code, session_key);
        let (lh, _, _) = queue_push_params(dialect);
        let hdr = Header {
            service_id: 1,
            method_id: Some(method_id::authentication_listener::ON_LOGON_COMPLETE_V2),
            token: 0,
            service_hash: Some(lh),
            is_response: Some(false),
            ..Default::default()
        };
        serialize_frame(&hdr, Some(&result.encode_to_vec())).map_err(Into::into)
    } else {
        build_on_logon_complete(state, session, error_code, session_key).await
    }
}

// --- GameUtilitiesService (for 1.13.2 realm list) ---

async fn handle_game_utilities(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    service_hash: u32,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
    }

    match (service_hash, method_id) {
        // ProcessClientRequest (v1 GameUtilities, method 1) — realm list,
        // realm join, etc.
        (service_hash::GAME_UTILITIES_V1, method_id::game_utilities::PROCESS_CLIENT_REQUEST) => {
            let body = body.unwrap_or(&[]);
            game_utilities::handle_process_client_request(state, session, header, body).await
        }
        // ProcessTask (v2 GameUtilities, method 1) — same realm commands,
        // v2 carrier.
        (service_hash::GAME_UTILITIES_V2, method_id::game_utilities::PROCESS_TASK) => {
            let body = body.unwrap_or(&[]);
            game_utilities::handle_process_task(state, session, header, body).await
        }
        // Removed in 1.14.0:
        (service_hash::GAME_UTILITIES_V1, method_id::game_utilities::GET_PLAYER_VARIABLES) => {
            info!(session_id = %session.id, "GetPlayerVariables (removed in 1.14.0)");
            Ok(Vec::new())
        }
        (service_hash::GAME_UTILITIES_V1, method_id::game_utilities::GET_ACHIEVEMENTS_FILE) => {
            info!(session_id = %session.id, "GetAchievementsFile (removed in 1.14.0)");
            Ok(Vec::new())
        }
        // Added in 1.14.0 — v1 GameUtilities (0x3FC1274D), per the 40618
        // descriptor. The v2 GameUtilities service has only ProcessTask (1)
        // and GetAllValuesForAttribute (2).
        (service_hash::GAME_UTILITIES_V1, method_id::game_utilities::REGISTER_UTILITIES) => {
            info!(session_id = %session.id, "RegisterUtilities");
            // RegisterUtilitiesResponse { client_id = 1 } — a client id for
            // instance routing, not a v1 ClientResponse attribute list.
            let client_id = uuid::Uuid::new_v4().to_string();
            let response = tavern_bgs::RegisterUtilitiesResponse {
                client_id: Some(client_id),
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
        // UnregisterUtilities returns NO_RESPONSE (1.14.0 descriptor):
        // fire-and-forget, no response frame.
        (service_hash::GAME_UTILITIES_V1, method_id::game_utilities::UNREGISTER_UTILITIES) => {
            info!(session_id = %session.id, "UnregisterUtilities");
            Ok(Vec::new())
        }
        // GetAllValuesForAttribute: v1 method 10 (1.14.0+), v2 method 2.
        // An empty attribute value list is a valid response (no stored
        // attributes yet).
        (
            service_hash::GAME_UTILITIES_V1,
            method_id::game_utilities::GET_ALL_VALUES_FOR_ATTRIBUTE,
        ) => {
            info!(session_id = %session.id, "GetAllValuesForAttribute (v1)");
            let body = tavern_bgs::GetAllValuesForAttributeResponse::default().encode_to_vec();
            let resp_header = Header {
                service_id: header.service_id,
                method_id: header.method_id,
                token: header.token,
                service_hash: header.service_hash,
                is_response: Some(true),
                status: Some(0),
                ..Default::default()
            };
            let frame = serialize_frame(&resp_header, Some(&body))?;
            Ok(vec![frame])
        }
        (
            service_hash::GAME_UTILITIES_V2,
            method_id::game_utilities::GET_ALL_VALUES_FOR_ATTRIBUTE_V2,
        ) => {
            info!(session_id = %session.id, "GetAllValuesForAttribute (v2)");
            let body = tavern_bgs::GetAllValuesForAttributeResponseV2::default().encode_to_vec();
            let resp_header = Header {
                service_id: header.service_id,
                method_id: header.method_id,
                token: header.token,
                service_hash: header.service_hash,
                is_response: Some(true),
                status: Some(0),
                ..Default::default()
            };
            let frame = serialize_frame(&resp_header, Some(&body))?;
            Ok(vec![frame])
        }
        _ => {
            info!(session_id = %session.id, method_id, "GameUtilities — unknown method");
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

// --- AccountService (0x62DA0891) ---
// Target: WoW Classic 1.13.2 (BGS v1). The 1.13.2 client calls only
// GetAccountState (30) + GetGameAccountState (31) in the pre-realm flow
// (caller scan, 2026-08-02); the other methods are stubs / retail
// leftovers. Responses use the 1.13.2 wire shapes (account_types.proto).

async fn handle_account_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    service_hash: u32,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
    }

    let method_name = match method_id {
        method_id::account::RESOLVE_ACCOUNT => "ResolveAccount",
        method_id::account::IS_IGR_ADDRESS => "IsIgrAddress (v1, 1.13.2-1.14.3)",
        method_id::account::SUBSCRIBE => "Subscribe",
        method_id::account::UNSUBSCRIBE => "Unsubscribe",
        method_id::account::GET_ACCOUNT_STATE => "GetAccountState",
        method_id::account::GET_GAME_ACCOUNT_STATE => "GetGameAccountState",
        method_id::account::GET_LICENSES => "GetLicenses",
        method_id::account::GET_GAME_TIME_REMAINING_INFO => "GetGameTimeRemainingInfo",
        method_id::account::GET_GAME_SESSION_INFO => "GetGameSessionInfo",
        method_id::account::GET_CAIS_INFO => "GetCAISInfo",
        method_id::account::GET_AUTHORIZED_DATA => "GetAuthorizedData",
        method_id::account::GET_SIGNED_ACCOUNT_STATE => "GetSignedAccountState",
        method_id::account::GET_ACCOUNT_INFO_V1 => "GetAccountInfo (v1, 1.14.4+)",
        method_id::account::GET_ACCOUNT_PLATFORM_RESTRICTIONS_V1 => {
            "GetAccountPlatformRestrictions (v1, 1.14.4+)"
        }
        // v2 AccountService (0x22DC2464) — distinct numbering. The v2
        // response shapes are not fully reverse-engineered; we serve the
        // closest v1 shape as a best-effort (bgs-dialects.md gap).
        method_id::account::GET_SIGNED_ACCOUNT_STATE_V2 => "GetSignedAccountState (v2)",
        method_id::account::GET_AUTHORIZED_DATA_V2 => "GetAuthorizedData (v2)",
        method_id::account::GET_ACCOUNT_INFO => "GetAccountInfo (v2)",
        method_id::account::GET_OPT_INS_V2 => "GetOptIns (v2)",
        method_id::account::GET_RESTRICTION_V2 => "GetRestriction (v2)",
        method_id::account::GET_SECURITY_STATUS_V2 => "GetSecurityStatus (v2)",
        method_id::account::GET_CAIS_V2 => "GetCAIS (v2)",
        method_id::account::GET_PARENTAL_CONTROL_V2 => "GetParentalControl (v2)",
        method_id::account::GET_GAME_ACCOUNT_LINKS_V2 => "GetGameAccountLinks (v2)",
        method_id::account::GET_GAME_ACCOUNT_INFO => "GetGameAccountInfo (v2)",
        method_id::account::GET_GAME_ACCOUNT_RESTRICTION => "GetGameAccountRestriction (v2)",
        _ => "unknown",
    };
    info!(session_id = %session.id, service_hash, method_id, method_name, "AccountService");

    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
        ..Default::default()
    };

    let body = build_account_response(state, session, service_hash, method_id, body).await?;
    let frame = serialize_frame(&resp_header, body.as_deref())?;
    Ok(vec![frame])
}

async fn build_account_response(
    state: &Arc<BgsState>,
    session: &BgsSession,
    service_hash: u32,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Option<Vec<u8>>> {
    // Helper: first game account from session, or a stub
    let first_ga = session
        .game_accounts
        .first()
        .cloned()
        .unwrap_or(GameAccountHandle {
            id: 20001,
            program: 0x576f57, // "WoW" as fixed32
            region: 1,
        });

    // Resolve the license list for a game account: per-account grants
    // (migration 0022) take precedence; otherwise fall back to the
    // account-level licenses.
    let licenses_for = |ga_id: i64| -> Vec<tavern_bgs::AccountLicense> {
        session
            .per_game_account_licenses
            .get(&ga_id)
            .cloned()
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| session.licenses.clone())
    };

    // v2 AccountService (0x22DC2464) methods use dedicated v2 response
    // shapes (verified in the 1.15.9.69722 client descriptors). Keyed on
    // the service hash: the v1 numbering is distinct and must not cross
    // arms. Unknown v2 methods get NoData.
    if service_hash == tavern_bgs::service_hash::ACCOUNT_SERVICE_V2 {
        return Ok(match method_id {
            method_id::account::GET_SIGNED_ACCOUNT_STATE_V2 => {
                // GetSignedAccountStateResponse { token = 1 } — left
                // unset. What the client does with a signed state is
                // unproven (REA/capture question, PLAN §A4); the old
                // battle_tag value asserted a meaning nothing supports.
                Some(tavern_bgs::GetSignedAccountStateResponse::default().encode_to_vec())
            }
            method_id::account::GET_AUTHORIZED_DATA_V2 => {
                // 1.60.1.70245+ only. Tavern has no authorized-data
                // source; an empty repeated field is a valid response.
                Some(tavern_bgs::GetAuthorizedDataResponse::default().encode_to_vec())
            }
            method_id::account::GET_ACCOUNT_INFO => {
                // GetAccountInfoResponseV2 { info = AccountInfoV2 },
                // populated
                // from the account row where the data exists. `country` is
                // the stored alpha-3 code; `legal_region` reuses the
                // account region (the row does not distinguish); there is
                // no source for default_currency, ratings_board_minimum_age,
                // or flags, so they stay unset.
                let mut info = tavern_bgs::AccountInfoV2 {
                    account_id: session._account_id,
                    home_region: None,
                    email: None,
                    full_name: None,
                    battle_tag: session.battle_tag.clone(),
                    phone_number: None,
                    country: None,
                    legal_region: None,
                    legal_locale: None,
                    default_currency: None,
                    preferred_region: None,
                    birthdate: None,
                    ratings_board_minimum_age: None,
                    flags: vec![],
                };
                if let Some(id) = session._account_id
                    && let Some(account) =
                        tavern_db::accounts::find_by_id(&state.db, id as i64).await?
                {
                    info.email = Some(account.email);
                    info.country = Some(account.country_code);
                    info.home_region = Some(account.region as u32);
                    info.preferred_region = Some(account.region as u32);
                    info.legal_region = Some(account.region as u32);
                    info.legal_locale = Some(account.locale);
                    info.birthdate = account.birth_date;
                    info.phone_number = account.mobile_number;
                    info.full_name = match (&account.first_name, &account.last_name) {
                        (Some(first), Some(last)) => Some(format!("{first} {last}")),
                        (Some(first), None) => Some(first.clone()),
                        _ => None,
                    };
                }
                let resp = tavern_bgs::GetAccountInfoResponseV2 { info: Some(info) };
                Some(resp.encode_to_vec())
            }
            method_id::account::GET_OPT_INS_V2 => {
                // No opt-in data in Tavern; valid empty response.
                Some(tavern_bgs::GetOptInsResponse::default().encode_to_vec())
            }
            method_id::account::GET_RESTRICTION_V2 => {
                // No account-level restrictions for a normal account.
                Some(tavern_bgs::GetRestrictionResponse::default().encode_to_vec())
            }
            method_id::account::GET_SECURITY_STATUS_V2 => {
                // Authenticator state lives on the account row but the
                // session does not carry it; guessing would assert what
                // is unproven — leave unset (REA question: does the
                // client act on SecurityStatus during logon?).
                Some(tavern_bgs::GetSecurityStatusResponse::default().encode_to_vec())
            }
            method_id::account::GET_CAIS_V2 => {
                // CAIS (under-age controls): not modeled in Tavern.
                // prost renders the acronym as `Cais`.
                Some(tavern_bgs::GetCaisResponse::default().encode_to_vec())
            }
            method_id::account::GET_PARENTAL_CONTROL_V2 => {
                // Parental controls: not modeled in Tavern.
                Some(tavern_bgs::GetParentalControlResponse::default().encode_to_vec())
            }
            method_id::account::GET_GAME_ACCOUNT_LINKS_V2 => {
                // The session's game accounts are the links.
                let resp = tavern_bgs::GetGameAccountLinksResponse {
                    links: Some(tavern_bgs::GameAccountLinks {
                        handles: session
                            .game_accounts
                            .iter()
                            .map(|g| tavern_bgs::GameAccountHandleV2 {
                                id: Some(u64::from(g.id)),
                                title_id: Some(g.program),
                                region: Some(g.region),
                            })
                            .collect(),
                    }),
                };
                Some(resp.encode_to_vec())
            }
            method_id::account::GET_GAME_ACCOUNT_INFO => {
                // GetGameAccountInfoRequest { game_account = 1 } — resolve
                // the requested v2 handle (varint id); fall back to the
                // first game account when the request carries none or it
                // does not resolve.
                let requested = body.and_then(|b| {
                    tavern_bgs::GetGameAccountInfoRequest::decode(b)
                        .ok()
                        .and_then(|r| r.game_account)
                });
                let ga_info = requested
                    .and_then(|h| h.id)
                    .and_then(|id| session.game_account_info.iter().find(|g| g.id == id as i64))
                    .or_else(|| session.game_account_info.first());
                let info = tavern_bgs::GameAccountInfo {
                    account_id: Some(ga_info.map(|g| g.id as u64).unwrap_or(first_ga.id as u64)),
                    name: Some(ga_info.map(|g| g.name.clone()).unwrap_or_default()),
                };
                let resp = tavern_bgs::GetGameAccountInfoResponse { info: Some(info) };
                Some(resp.encode_to_vec())
            }
            method_id::account::GET_GAME_ACCOUNT_RESTRICTION => {
                // GetGameAccountRestrictionResponse { restrictions = repeated Restriction }
                // No restrictions for a normal account.
                let resp = tavern_bgs::GetGameAccountRestrictionResponse {
                    restrictions: vec![],
                };
                Some(resp.encode_to_vec())
            }
            _ => None,
        });
    }

    // v1 AccountService methods (0x62DA0891).
    Ok(match method_id {
        method_id::account::RESOLVE_ACCOUNT => {
            // ResolveAccountResponse { AccountId id = 12 }
            let resp = ResolveAccountResponse {
                id: Some(tavern_bgs::AccountId { id: first_ga.id }),
            };
            Some(resp.encode_to_vec())
        }
        method_id::account::GET_ACCOUNT_STATE => {
            // GetAccountStateResponse { AccountState state = 1 } (1.13.2 v1).
            // The 1.13.2 login gate only checks the response STATUS; the
            // body supplies the game-account list for ProcessGameAccountNames.
            // We return all fields (field options in the request are not
            // filtered — the client sets presence bits from whatever arrives).
            let game_accounts = if session.game_accounts.is_empty() {
                vec![GameAccountHandle {
                    id: 20001,
                    program: 0x576f57,
                    region: 1,
                }]
            } else {
                session.game_accounts.clone()
            };

            // Per-game-account GameLevelInfo: each game account carries its
            // own licenses (migration 0022) or falls back to the account-
            // level grants.
            let game_level_info: Vec<GameLevelInfo> = session
                .game_account_info
                .iter()
                .map(|g| GameLevelInfo {
                    is_trial: None,
                    is_lifetime: None,
                    is_restricted: Some(g.is_suspended || g.is_banned),
                    is_beta: None,
                    name: Some(g.name.clone()),
                    program: Some(0x576f57),
                    licenses: licenses_for(g.id),
                    realm_permissions: None,
                })
                .collect();

            // Per-game-account GameStatus.
            let game_status: Vec<GameStatus> = session
                .game_account_info
                .iter()
                .map(|g| GameStatus {
                    is_suspended: Some(g.is_suspended),
                    is_banned: Some(g.is_banned),
                    suspension_expires: g.suspension_expires.map(|v| v as u64),
                    program: Some(0x576f57),
                    is_locked: None,
                    is_bam_unlockable: None,
                })
                .collect();

            // Group game account handles by region (GameAccountList).
            let mut game_account_lists: Vec<GameAccountList> = Vec::new();
            for ga in &game_accounts {
                if let Some(list) = game_account_lists
                    .iter_mut()
                    .find(|l| l.region == Some(ga.region))
                {
                    list.handle.push(*ga);
                } else {
                    game_account_lists.push(GameAccountList {
                        region: Some(ga.region),
                        handle: vec![*ga],
                    });
                }
            }

            let account_level = AccountLevelInfo {
                licenses: session.licenses.clone(),
                default_currency: None,
                country: None,
                preferred_region: None,
                full_name: None,
                battle_tag: session.battle_tag.clone(),
                muted: None,
                manual_review: None,
                account_paid_any: Some(!session.licenses.is_empty()),
                identity_check_status: None,
                email: None,
                headless_account: None,
                test_account: None,
                is_sms_protected: None,
                ratings_board_minimum_age: None,
                phone_number: None,
                birthdate: None,
                legal_country_feature_restrictions_applied: None,
                opt_ins: None,
                age_verification: None,
            };

            let state = AccountState {
                account_level_info: Some(account_level),
                privacy_info: None,
                parental_control_info: None,
                game_level_info,
                game_status,
                game_accounts: game_account_lists,
                security_status: None,
                government_curfew: None,
            };
            let resp = GetAccountStateResponse {
                state: Some(state),
                tags: None,
            };
            Some(resp.encode_to_vec())
        }
        method_id::account::GET_GAME_ACCOUNT_STATE => {
            // GetGameAccountStateResponse { GameAccountState state = 1 }
            // The 1.13.2 login gate reads the REQUESTED game account's state
            // (GetGameAccountStateRequest.game_account_id = 2) — licenses
            // (game_level_info.licenses incl. 0x2cde/0x2cdf), game time,
            // and game status. When the request carries no id (or it does
            // not resolve), fall back to the first account with active game
            // time, then the first account.
            let requested_id = body.and_then(|b| {
                tavern_bgs::GetGameAccountStateRequest::decode(b)
                    .ok()
                    .and_then(|r| r.game_account_id)
                    .map(|e| e.low as i64)
            });
            let gi = requested_id
                .and_then(|id| session.game_account_info.iter().find(|g| g.id == id))
                .or_else(|| {
                    let now_ms = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as i64;
                    session
                        .game_account_info
                        .iter()
                        .find(|g| g.game_time_expires.is_some_and(|exp| exp > now_ms))
                })
                .or_else(|| session.game_account_info.first());
            let state = GameAccountState {
                game_level_info: gi.map(|g| GameLevelInfo {
                    is_trial: None,
                    is_lifetime: None,
                    is_restricted: Some(g.is_suspended || g.is_banned),
                    is_beta: None,
                    name: Some(g.name.clone()),
                    program: Some(0x576f57),
                    licenses: licenses_for(g.id),
                    realm_permissions: None,
                }),
                game_time_info: Some(GameTimeInfo {
                    is_unlimited_play_time: None,
                    play_time_expires: gi.and_then(|g| g.game_time_expires).map(|v| v as u64),
                    is_subscription: Some(
                        gi.map(|g| g.game_time_expires.is_some()).unwrap_or(false),
                    ),
                    is_recurring_subscription: None,
                }),
                game_status: gi.map(|g| GameStatus {
                    is_suspended: Some(g.is_suspended),
                    is_banned: Some(g.is_banned),
                    suspension_expires: g.suspension_expires.map(|v| v as u64),
                    program: Some(0x576f57),
                    is_locked: None,
                    is_bam_unlockable: None,
                }),
                raf_info: None,
            };
            let resp = GetGameAccountStateResponse {
                state: Some(state),
                tags: None,
            };
            Some(resp.encode_to_vec())
        }
        method_id::account::GET_LICENSES => {
            // GetLicensesResponse { repeated AccountLicense licenses = 1 }
            let resp = GetLicensesResponse {
                licenses: session.licenses.clone(),
            };
            Some(resp.encode_to_vec())
        }
        method_id::account::GET_GAME_TIME_REMAINING_INFO => {
            // GetGameTimeRemainingInfoResponse { game_time_remaining_info = 1 }
            // wraps GameTimeRemainingInfo (1.13.2 and 1.14.4 descriptors
            // agree). The pre-C1 handler sent the inner scalars at the
            // top level — a shape no client descriptor defines.
            let minutes = session
                .game_account_info
                .first()
                .and_then(|g| g.game_time_expires)
                .map(|expires_ms| {
                    let now_ms = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as i64;
                    ((expires_ms - now_ms) / 60_000).max(0) as u64
                })
                .unwrap_or(0);
            let resp = GetGameTimeRemainingInfoResponse {
                game_time_remaining_info: Some(tavern_bgs::GameTimeRemainingInfo {
                    minutes_remaining: Some(minutes as u32),
                    parental_daily_minutes_remaining: None,
                    parental_weekly_minutes_remaining: None,
                    seconds_remaining_until_kick: None,
                }),
            };
            Some(resp.encode_to_vec())
        }
        method_id::account::GET_GAME_SESSION_INFO => {
            // GetGameSessionInfoResponse { session_info = 2 } — the
            // wrapper, not the bare GameSessionInfo the pre-C1 handler
            // sent. Tavern has no session-data source (start time,
            // benefactor, IGR), so the info is present but empty; the
            // fabricated session_count matched no descriptor.
            let resp = GetGameSessionInfoResponse {
                session_info: Some(GameSessionInfo::default()),
            };
            Some(resp.encode_to_vec())
        }
        method_id::account::IS_IGR_ADDRESS => {
            // IsIgrAddress (1.13.2-1.14.3) returns NoData per the
            // descriptor; Tavern has no IGR address model, so the
            // NoData frame is the whole answer.
            None
        }
        method_id::account::GET_CAIS_INFO => {
            // GetCAISInfoResponse { cais_info = 1 } — no CAIS model in
            // Tavern; valid empty response (cais_info unset). prost
            // renders the acronym as `Cais`.
            Some(tavern_bgs::GetCaisInfoResponse::default().encode_to_vec())
        }
        method_id::account::GET_AUTHORIZED_DATA => {
            // GetAuthorizedDataResponse { repeated data = 1 } — no
            // authorized-data source; valid empty.
            Some(tavern_bgs::GetAuthorizedDataResponse::default().encode_to_vec())
        }
        method_id::account::GET_SIGNED_ACCOUNT_STATE => {
            // GetSignedAccountStateResponse { token = 1 } — same REA
            // principle as the v2 method 1: left unset.
            Some(tavern_bgs::GetSignedAccountStateResponse::default().encode_to_vec())
        }
        method_id::account::GET_ACCOUNT_INFO_V1 => {
            // GetAccountInfoResponse { account_info = 1 } (1.14.4+).
            // Populate from the account row where the data exists;
            // fields with no Tavern source (default_currency, ratings
            // board age, parental/SMS/headless/employee/test flags,
            // privacy setting) stay unset.
            let requested = body.and_then(|b| {
                tavern_bgs::GetAccountInfoRequest::decode(b)
                    .ok()
                    .and_then(|r| r.account_id)
                    .map(|e| e.low as i64)
            });
            let account_id = requested.or(session._account_id.map(|a| a as i64));
            let mut info = tavern_bgs::AccountInfo::default();
            if let Some(id) = account_id
                && let Some(account) = tavern_db::accounts::find_by_id(&state.db, id).await?
            {
                info.battle_tag = Some(account.battletag);
                info.email = Some(account.email);
                info.phone_number = account.mobile_number;
                info.country = Some(account.country_code);
                info.preferred_region = Some(account.region as u32);
                info.birthdate = account.birth_date;
                info.is_email_verified = Some(account.email_verified);
                info.full_name = match (&account.first_name, &account.last_name) {
                    (Some(first), Some(last)) => Some(format!("{first} {last}")),
                    (Some(first), None) => Some(first.clone()),
                    _ => None,
                };
            }
            let resp = tavern_bgs::GetAccountInfoResponse {
                account_info: Some(info),
            };
            Some(resp.encode_to_vec())
        }
        method_id::account::GET_ACCOUNT_PLATFORM_RESTRICTIONS_V1 => {
            // GetAccountPlatformRestrictionsResponse { restriction_info
            // = 1 } (1.14.4+). Tavern models no squelch or legal-country
            // restrictions, so restriction_info stays unset — a valid
            // empty response. Whether the client treats unset as "none"
            // is a capture question (PLAN §C1).
            Some(tavern_bgs::GetAccountPlatformRestrictionsResponse::default().encode_to_vec())
        }
        // Subscribe(25) and Unsubscribe(26) stay NoData: Unsubscribe
        // returns NoData per the descriptor, and Subscribe's empty
        // SubscriptionUpdateResponse is wire-identical to NoData.
        method_id::account::SUBSCRIBE | method_id::account::UNSUBSCRIBE => None,
        _ => None,
    })
}
// --- Resources (v1) ---

/// Resources dispatch: GetTitleIcons (2, 1.14.4+) returns a valid empty
/// title-icon list — Tavern serves no title content and the realm list
/// does not reference title icons. Other methods keep the
/// not-implemented behavior (no response frame).
async fn handle_resources_service(
    session: &BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    match method_id {
        method_id::resources::GET_TITLE_ICONS => {
            let resp = tavern_bgs::GetTitleIconsResponse::default();
            let frame = serialize_frame(&resp_header, Some(&resp.encode_to_vec()))?;
            Ok(vec![frame])
        }
        method_id::resources::GET_CONTENT_HANDLE => {
            let req = if let Some(b) = body {
                ContentHandleRequest::decode(b)?
            } else {
                ContentHandleRequest::default()
            };
            info!(
                session_id = %session.id,
                program = req.program,
                stream = req.stream,
                version = ?req.version,
                "Resources GetContentHandle (no content handle source)"
            );
            // ContentHandle has required fields; send an empty handle.
            let resp = ContentHandle::default();
            let frame = serialize_frame(&resp_header, Some(&resp.encode_to_vec()))?;
            Ok(vec![frame])
        }
        _ => {
            info!(
                session_id = %session.id,
                method_id, "unknown Resources method"
            );
            Ok(Vec::new())
        }
    }
}

// --- SessionService (v2, desktop app) ---
//
// Shapes verified against the bna 2.50.6 session_service.proto,
// session_types.proto, and session_listener.proto. The WoW clients
// carry no session service; only the desktop app does. Restore-by-key
// is Tavern policy: the desktop RestoreSessionRequest carries no SSO
// id, so the key issued in OnSessionCreated is the restore credential.

/// Response header echoing the request, for SessionService replies.
fn session_resp_header(header: &Header, status: u32) -> Header {
    Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(status),
        ..Default::default()
    }
}

/// SessionId for the current session; `game_account` overrides the
/// handle when the request names one (CreateSession/RestoreSession).
fn build_session_id(session: &BgsSession, game_account: Option<GameAccountHandleV2>) -> SessionId {
    SessionId {
        account_id: session._account_id,
        game_account,
        instance_id: Some(session.id.clone()),
        region: Some(1),
    }
}

/// S→C frame on the SessionListener hash (0xBCA72135).
fn session_listener_frame(method: u32, body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::SESSION_LISTENER_V2),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

/// OnSessionCreated push body. `status` is left unset: its meaning is
/// unproven (no realized_enum annotation, no capture). The issued
/// session key is the restore credential the desktop app presents back
/// in RestoreSessionRequest; `expiration_s` has no in-memory source
/// (the DB row's 24h expiry is not loaded here) — capture question.
fn session_created_notification(
    session: &BgsSession,
    sid: &SessionId,
) -> SessionCreatedNotification {
    SessionCreatedNotification {
        status: None,
        session_key: session.session_key.map(|k| SessionKey {
            key: Some(k.to_vec()),
            expiration_s: None,
        }),
        session_id: Some(sid.clone()),
    }
}

async fn handle_session_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
    }

    match method_id {
        method_id::session::CREATE_SESSION => {
            handle_create_session(state, session, header, body).await
        }
        method_id::session::RESTORE_SESSION => {
            handle_restore_session(state, session, header, body).await
        }
        method_id::session::DESTROY_SESSION => {
            handle_destroy_session(state, session, header, body).await
        }
        method_id::session::GET_SIGNED_SESSION_STATE => {
            // signed_token left unset — same principle as the
            // account-side signed state (PLAN §B1): no proven
            // signed-token source, and nothing asserts a format the
            // client may validate.
            let resp = tavern_bgs::GetSignedSessionStateResponse::default();
            let frame =
                serialize_frame(&session_resp_header(header, 0), Some(&resp.encode_to_vec()))?;
            Ok(vec![frame])
        }
        method_id::session::GET_SESSION_STATE => {
            // SessionState: session_id from the session; billing and
            // constraint have no Tavern source and stay unset;
            // create_time_ms is not tracked in memory.
            let resp = tavern_bgs::GetSessionStateResponse {
                session: Some(tavern_bgs::SessionState {
                    session_id: Some(build_session_id(session, None)),
                    create_time_ms: None,
                    billing: None,
                    constraint: None,
                }),
            };
            let frame =
                serialize_frame(&session_resp_header(header, 0), Some(&resp.encode_to_vec()))?;
            Ok(vec![frame])
        }
        method_id::session::MARK_SESSION_ALIVE => {
            // MarkSessionAlive returns NoData (empty-body response
            // frame). Server-side expiry extension is not implemented;
            // whether the client relies on it is a capture question.
            let frame = serialize_frame(&session_resp_header(header, 0), None)?;
            Ok(vec![frame])
        }
        _ => {
            info!(session_id = %session.id, method_id, "unknown session method");
            Ok(Vec::new())
        }
    }
}

async fn handle_create_session(
    _state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    let req = if let Some(b) = body {
        CreateSessionRequest::decode(b)?
    } else {
        CreateSessionRequest::default()
    };

    let sid = build_session_id(session, req.game_account);

    // Timing variables are Tavern policy — the descriptor carries no
    // defaults and no capture proves Blizzard's values.
    let variables = SessionVariables {
        creation_timeout_s: Some(30),
        recommended_mark_alive_interval_s: Some(60),
        max_mark_alive_interval_s: Some(120),
    };

    let response = CreateSessionResponse {
        session_id: Some(sid.clone()),
        variables: Some(variables),
    };

    info!(session_id = %session.id, ?req.game_account, "CreateSession");

    let resp_frame = serialize_frame(
        &session_resp_header(header, 0),
        Some(&response.encode_to_vec()),
    )?;
    let created = session_listener_frame(
        method_id::session_listener::ON_SESSION_CREATED,
        &session_created_notification(session, &sid),
    )?;
    Ok(vec![resp_frame, created])
}

async fn handle_restore_session(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    // RestoreSessionRequest { identity = 1, session_key = 2, options = 3,
    // state_options = 4 }. The presented session key is the restore
    // credential (bna 2.50.6 has no SSO id field in this request).
    let req = if let Some(b) = body {
        RestoreSessionRequest::decode(b)?
    } else {
        RestoreSessionRequest::default()
    };
    let Some(key) = req.session_key.as_deref() else {
        warn!(session_id = %session.id, "RestoreSession without a session key");
        let frame = serialize_frame(&session_resp_header(header, 1), None)?;
        return Ok(vec![frame]);
    };

    // Validate the restore credential first. A queued restore pre-computes
    // its completion frames (which need the session row), and an invalid key
    // must never be enqueued.
    let Some(row) = tavern_db::bgs_sessions::find_valid_by_session_key(&state.db, key).await?
    else {
        warn!(
            session_id = %session.id,
            "RestoreSession: invalid or expired session key"
        );
        let frame = serialize_frame(&session_resp_header(header, 1), None)?;
        return Ok(vec![frame]);
    };

    session.authenticated = true;
    session._account_id = Some(row.account_id as u64);
    kick_existing_session(state, row.account_id as u64, &session.id);
    session.battle_tag = Some(row.battle_tag);
    session.build = row.build;
    session.platform = row.platform;
    session.locale = row.locale;
    // Restored sessions keep the BGS session key so the realm-join
    // handoff can still serve Param_BnetSessionKey.
    session.session_key = row.session_key.as_deref().and_then(|k| k.try_into().ok());

    let sid = build_session_id(session, req.identity.and_then(|i| i.game_account));
    let variables = SessionVariables {
        creation_timeout_s: Some(30),
        recommended_mark_alive_interval_s: Some(60),
        max_mark_alive_interval_s: Some(120),
    };
    let response = RestoreSessionResponse {
        session_id: Some(sid.clone()),
        variables: Some(variables),
    };
    let resp_frame = serialize_frame(
        &session_resp_header(header, 0),
        Some(&response.encode_to_vec()),
    )?;
    let created_frame = session_listener_frame(
        method_id::session_listener::ON_SESSION_CREATED,
        &session_created_notification(session, &sid),
    )?;

    // Capacity gate. A queued desktop restore is notified through
    // SessionListener.OnSessionQueueUpdated/End — REA: bna
    // `BattleNetSessions::RegisterServices` registers session-queue lambdas
    // on `0xBCA72135` methods 5/6 — not through the logon-queue listener.
    // The completion (RestoreSessionResponse + OnSessionCreated) is
    // pre-computed here and delivered on dequeue. No immediate RPC response
    // is sent: the deferred RestoreSessionResponse is the single response to
    // this request, so the client is never handed an empty one first.
    let active = state
        .active_logins
        .load(std::sync::atomic::Ordering::Acquire);
    if active >= state.max_logins {
        let push_tx = state
            .push_channels
            .get(&session.id)
            .map(|r| r.value().clone())
            .unwrap();
        let position = {
            let mut q = state.login_queue.lock().unwrap();
            q.push_back(QueueEntry {
                push_tx,
                session_id: session.id.clone(),
                dialect: session.dialect.unwrap_or(Dialect::V2Desktop),
                session_queue: true,
                completion_frames: vec![resp_frame, created_frame],
            });
            q.len()
        };
        if let Ok(frame) = session_queue_update_frame(position as u32) {
            let _ = state.push_channels.get(&session.id).map(|r| r.send(frame));
        }
        session.queued = true;
        info!(
            session_id = %session.id,
            account_id = row.account_id,
            position,
            "session restore queued"
        );
        return Ok(vec![]);
    }

    info!(
        session_id = %session.id,
        account_id = row.account_id,
        "session restored"
    );
    Ok(vec![resp_frame, created_frame])
}

async fn handle_destroy_session(
    _state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if let Some(b) = body {
        let _ = DestroySessionRequest::decode(b);
    }

    info!(session_id = %session.id, "DestroySession");

    // The descriptor returns bgs.protocol.NoData — an empty-body
    // response frame, not an empty frame list.
    let resp_frame = serialize_frame(&session_resp_header(header, 0), None)?;
    let destroyed = session_listener_frame(
        method_id::session_listener::ON_SESSION_DESTROYED,
        &SessionDestroyedNotification {
            // status/status_details: no proven values for a normal
            // destroy (the details enum starts at 1 = ACCOUNT_MUTED);
            // left unset.
            status: None,
            status_details: None,
            session_id: Some(build_session_id(session, None)),
        },
    )?;
    Ok(vec![resp_frame, destroyed])
}

fn main() -> anyhow::Result<()> {
    // The whole dependency tree pins rustls to the ring provider (see the
    // workspace Cargo.toml); install it before any TLS use.
    install_crypto_provider();
    let workers = std::env::var("TOKIO_WORKER_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
        });
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(workers)
        .enable_all()
        .build()?
        .block_on(async {
            tracing_subscriber::fmt()
                .with_env_filter(
                    tracing_subscriber::EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| "bgs_server=info".into()),
                )
                .init();

            let meter_provider = tavern_observability::init("bgs-server");
            let bind_addr: SocketAddr = std::env::var("BIND_ADDR")
                .unwrap_or_else(|_| "127.0.0.1:8119".to_string())
                .parse()
                .context("invalid BIND_ADDR")?;

            let database_url = std::env::var("DATABASE_URL").context("DATABASE_URL not set")?;
            let pool_cfg = tavern_db::PoolConfig::from_env();
            let db = tavern_db::connect_with(&database_url, &pool_cfg).await?;
            tavern_db::run_migrations(&db).await?;

            tavern_observability::register_pool_gauge(db.clone());
            let (health_router, health_state) =
                tavern_observability::health_router(Some(db.clone()));
            health_state.mark_started();

            let state = Arc::new(BgsState {
                active_logins: std::sync::atomic::AtomicU64::new(0),
                max_logins: std::env::var("MAX_BGS_LOGINS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(5000),
                login_queue: std::sync::Mutex::new(std::collections::VecDeque::new()),
                push_channels: dashmap::DashMap::new(),
                active_accounts: dashmap::DashMap::new(),
                presence_state: dashmap::DashMap::new(),
                presence_subscriptions: dashmap::DashMap::new(),
                friends: dashmap::DashMap::new(),
                friend_invitations: dashmap::DashMap::new(),
                friend_labels: dashmap::DashMap::new(),
                friends_subscriptions: dashmap::DashMap::new(),
                next_friend_invitation_id: std::sync::atomic::AtomicU64::new(1),
                next_friend_label_id: std::sync::atomic::AtomicU64::new(1),
                friends_v1: dashmap::DashMap::new(),
                friend_invitations_v1: dashmap::DashMap::new(),
                friends_v1_subscriptions: dashmap::DashMap::new(),
                next_friend_v1_invitation_id: std::sync::atomic::AtomicU64::new(1),
                whispers: dashmap::DashMap::new(),
                whisper_subscriptions: dashmap::DashMap::new(),
                next_whisper_id: std::sync::atomic::AtomicU64::new(1),
                whisper_view_markers: dashmap::DashMap::new(),
                blocked_players: dashmap::DashMap::new(),
                session_blocked_players: dashmap::DashMap::new(),
                block_list_subscriptions: dashmap::DashMap::new(),
                user_manager_blocked: dashmap::DashMap::new(),
                user_manager_session_blocked: dashmap::DashMap::new(),
                user_manager_recent: dashmap::DashMap::new(),
                user_manager_subscriptions: dashmap::DashMap::new(),
                presence_v1_fields: dashmap::DashMap::new(),
                presence_v1_subscriptions: dashmap::DashMap::new(),
                diag_vars: dashmap::DashMap::new(),
                recent_players: dashmap::DashMap::new(),
                recent_players_subscriptions: dashmap::DashMap::new(),
                channels: dashmap::DashMap::new(),
                channel_messages: dashmap::DashMap::new(),
                channel_subscriptions: dashmap::DashMap::new(),
                channel_membership_subscriptions: dashmap::DashMap::new(),
                channel_invitations: dashmap::DashMap::new(),
                next_channel_id: std::sync::atomic::AtomicU32::new(1),
                next_channel_invitation_id: std::sync::atomic::AtomicU64::new(1),
                clubs: dashmap::DashMap::new(),
                club_members: dashmap::DashMap::new(),
                club_invitations: dashmap::DashMap::new(),
                club_shared_settings: dashmap::DashMap::new(),
                club_mention_view: dashmap::DashMap::new(),
                club_stream_mentions: dashmap::DashMap::new(),
                club_membership_subscriptions: dashmap::DashMap::new(),

                club_details: dashmap::DashMap::new(),
                club_streams: dashmap::DashMap::new(),
                club_stream_messages: dashmap::DashMap::new(),
                club_member_roles: dashmap::DashMap::new(),
                club_member_states: dashmap::DashMap::new(),
                club_bans: dashmap::DashMap::new(),
                club_tickets: dashmap::DashMap::new(),
                club_suggestions: dashmap::DashMap::new(),
                club_settings: dashmap::DashMap::new(),
                club_subscriptions: dashmap::DashMap::new(),
                next_club_id: std::sync::atomic::AtomicU64::new(1),
                next_club_stream_id: std::sync::atomic::AtomicU64::new(1),
                next_club_message_id: std::sync::atomic::AtomicU64::new(1),
                next_club_invitation_id: std::sync::atomic::AtomicU64::new(1),
                next_club_suggestion_id: std::sync::atomic::AtomicU64::new(1),
                next_club_ticket_id: std::sync::atomic::AtomicU64::new(1),
                realm_ip: std::env::var("REALM_ADDRESS")
                    .unwrap_or_else(|_| "127.0.0.1".to_string()),
                realm_port: std::env::var("REALM_PORT")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(8085),
                web_login_base_url: std::env::var("WEB_LOGIN_BASE_URL")
                    .unwrap_or_else(|_| "http://127.0.0.1:8080".to_string()),
                db,
            });
            spawn_queue_ticker(state.clone());

            // BGS metrics.
            let q_state = state.clone();
            let bgs_meter = opentelemetry::global::meter("tavern");
            bgs_meter
                .u64_observable_gauge("tavern.bgs.login_queue.length")
                .with_unit("{client}")
                .with_description("Clients waiting in the login queue")
                .with_callback(move |obs| {
                    obs.observe(q_state.login_queue.lock().unwrap().len() as u64, &[]);
                })
                .build();
            AUTH_SUCCESS.get_or_init(|| {
                bgs_meter
                    .u64_counter("tavern.bgs.auth.success")
                    .with_unit("{login}")
                    .with_description("Successful BGS logins")
                    .build()
            });
            BUILD_COUNTER.get_or_init(|| {
                bgs_meter
                    .u64_counter("tavern.bgs.client.build")
                    .with_unit("{client}")
                    .with_description("Client connections by build and platform")
                    .build()
            });
            KICKED_COUNTER.get_or_init(|| {
                bgs_meter
                    .u64_counter("tavern.bgs.session.kicked")
                    .with_unit("{session}")
                    .with_description("Sessions kicked due to concurrent login")
                    .build()
            });
            AUTH_FAILURE.get_or_init(|| {
                bgs_meter
                    .u64_counter("tavern.bgs.auth.failure")
                    .with_unit("{login}")
                    .with_description("Failed BGS logins")
                    .build()
            });
            LICENSE_COUNTER.get_or_init(|| {
                bgs_meter
                    .u64_counter("tavern.bgs.license.count")
                    .with_unit("{license}")
                    .with_description("Licenses granted at login")
                    .build()
            });
            GAME_TIME_HISTOGRAM.get_or_init(|| {
                bgs_meter
                    .f64_histogram("tavern.bgs.game_time.remaining_minutes")
                    .with_unit("min")
                    .with_description("Remaining game time at login")
                    .build()
            });
            STATUS_COUNTER.get_or_init(|| {
                bgs_meter
                    .u64_counter("tavern.bgs.account.status")
                    .with_unit("{account}")
                    .with_description("Account status at login (ok, suspended, banned, expired)")
                    .build()
            });

            let app = Router::new()
                .route("/", get(ws_handler))
                .with_state(state.clone())
                .layer(axum::middleware::from_fn(
                    tavern_observability::metrics_middleware,
                ))
                .merge(health_router);

            info!(%bind_addr, "BGS WebSocket server starting");
            let listener = TcpListener::bind(bind_addr).await?;

            // Start raw TCP/TLS listener for WoW Classic 1.13.2 (port 1119).
            let tcp_bind_addr: SocketAddr = std::env::var("TCP_BIND_ADDR")
                .unwrap_or_else(|_| "127.0.0.1:1119".to_string())
                .parse()
                .context("invalid TCP_BIND_ADDR")?;
            let tcp_tls = match (
                std::env::var("BGS_TLS_CERT").ok(),
                std::env::var("BGS_TLS_KEY").ok(),
            ) {
                (Some(cert), Some(key)) => Some(load_tls_server_config(&cert, &key)?),
                _ => None,
            };
            let tcp_state = state.clone();
            tokio::spawn(async move {
                if let Err(e) = tcp_transport::start_tcp_listener(
                    &tcp_bind_addr.to_string(),
                    tcp_tls,
                    tcp_state,
                )
                .await
                {
                    tracing::error!("TCP transport error: {e}");
                }
            });

            axum::serve(listener, app)
                .with_graceful_shutdown(tavern_observability::shutdown_signal())
                .await?;

            broadcast_boom(&state);
            tavern_observability::shutdown(meter_provider);

            Ok(())
        })
}

// --- Presence (v2 game client + desktop) ---

/// Presence listener push frame (`0xF4729709`, S→C).
fn presence_listener_frame(method: u32, body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::PRESENCE_LISTENER_V2),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

fn presence_key_tuple(key: &PresenceFieldKey) -> (u32, u32, u32, u64) {
    (
        key.title_id.unwrap_or(0),
        key.group.unwrap_or(0),
        key.field.unwrap_or(0),
        key.unique_id.unwrap_or(0),
    )
}

/// A `QueryRequest.keys` entry filters on the fields it sets; unset
/// fields are wildcards.
fn presence_key_matches_filter(filter: &PresenceFieldKey, key: &PresenceFieldKey) -> bool {
    let ok32 = |want: Option<u32>, got: Option<u32>| match want {
        Some(w) => got.unwrap_or(0) == w,
        None => true,
    };
    ok32(filter.title_id, key.title_id)
        && ok32(filter.group, key.group)
        && ok32(filter.field, key.field)
        && match filter.unique_id {
            Some(w) => key.unique_id.unwrap_or(0) == w,
            None => true,
        }
}

fn now_micros() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros() as u64
}

fn presence_field_state(account_id: u64, fields: Vec<PresenceField>) -> PresenceFieldState {
    let oldest = fields.iter().filter_map(|f| f.updated_time_us).min();
    PresenceFieldState {
        account_id: Some(account_id),
        game_account: None,
        fields,
        oldest_time_us: oldest,
    }
}

/// Push `OnPresenceStateUpdated` (PresenceListener method 1) to every
/// session subscribed to `account_id`. The caller's own session gets the
/// frame in the returned list (works over TCP too); other sessions get it
/// through their push channel.
fn presence_notify_subscribers(
    state: &BgsState,
    caller_session_id: &str,
    account_id: u64,
    field_state: &PresenceFieldState,
) -> anyhow::Result<Vec<Bytes>> {
    let mut frames = Vec::new();
    for entry in state.active_accounts.iter() {
        let subscriber_account = *entry.key();
        let subscriber_session = entry.value();
        let subscribed = state
            .presence_subscriptions
            .get(subscriber_session.as_str())
            .is_some_and(|subs| subs.contains(&account_id));
        if !subscribed {
            continue;
        }
        let note = PresenceStateUpdatedNotification {
            subscriber_id: Some(subscriber_account),
            states: vec![field_state.clone()],
        };
        let frame = presence_listener_frame(
            method_id::presence_listener::ON_PRESENCE_STATE_UPDATED,
            &note,
        )?;
        if subscriber_session == caller_session_id {
            frames.push(frame);
        } else if let Some(tx) = state.push_channels.get(subscriber_session.as_str()) {
            let _ = tx.send(frame);
        }
    }
    Ok(frames)
}

/// PresenceService v2 dispatch (`0x138D200C`, G4-G6).
///
/// Field keys/values are stored and returned verbatim (`VariantV2`);
/// presence field semantics (group/field ids) are not interpreted here.
async fn handle_presence_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    match method_id {
        method_id::presence::UPDATE => {
            let req = if let Some(b) = body {
                UpdateRequest::decode(b)?
            } else {
                UpdateRequest::default()
            };
            let Some(account_id) = session._account_id else {
                warn!(session_id = %session.id, "Presence Update before authentication");
                return Ok(Vec::new());
            };
            let now = now_micros();
            let entry = state.presence_state.entry(account_id).or_default();
            for update in &req.updates {
                let Some(key) = update.key else { continue };
                let k = presence_key_tuple(&key);
                if update.delete.unwrap_or(false) {
                    entry.remove(&k);
                } else {
                    entry.insert(
                        k,
                        PresenceField {
                            key: Some(key),
                            value: update.value.clone(),
                            deleted: Some(false),
                            updated_time_us: Some(now),
                        },
                    );
                }
            }
            let mut fields: Vec<PresenceField> = entry.iter().map(|r| r.value().clone()).collect();
            fields.sort_by_key(|f| f.key.as_ref().map(presence_key_tuple));
            drop(entry);
            let field_state = presence_field_state(account_id, fields);
            let mut frames =
                presence_notify_subscribers(state, &session.id, account_id, &field_state)?;
            frames.insert(0, serialize_frame(&resp_header, None)?);
            Ok(frames)
        }
        method_id::presence::QUERY => {
            let req = if let Some(b) = body {
                QueryRequest::decode(b)?
            } else {
                QueryRequest::default()
            };
            let Some(account_id) = req.account_id else {
                let resp = QueryResponse::default();
                return Ok(vec![serialize_frame(
                    &resp_header,
                    Some(&resp.encode_to_vec()),
                )?]);
            };
            let mut fields: Vec<PresenceField> = state
                .presence_state
                .get(&account_id)
                .map(|m| m.iter().map(|r| r.value().clone()).collect())
                .unwrap_or_default();
            if !req.keys.is_empty() {
                fields.retain(|f| {
                    f.key
                        .as_ref()
                        .is_some_and(|k| req.keys.iter().any(|q| presence_key_matches_filter(q, k)))
                });
            }
            if let Some(since) = req.since_us {
                fields.retain(|f| f.updated_time_us.is_some_and(|t| t > since));
            }
            fields.sort_by_key(|f| f.key.as_ref().map(presence_key_tuple));
            let states = if fields.is_empty() {
                Vec::new()
            } else {
                vec![presence_field_state(account_id, fields)]
            };
            let resp = QueryResponse { states };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::presence::BATCH_SUBSCRIBE => {
            let req = if let Some(b) = body {
                BatchSubscribeRequest::decode(b)?
            } else {
                BatchSubscribeRequest::default()
            };
            {
                let mut entry = state
                    .presence_subscriptions
                    .entry(session.id.clone())
                    .or_default();
                for id in &req.account_ids {
                    if !entry.contains(id) {
                        entry.push(*id);
                    }
                }
            }
            // BatchSubscribe returns NoData. The initial presence state for
            // the requested accounts arrives through OnPresenceStateUpdated
            // (management presence-service-stubs.md: SendBatch -> handle
            // OnPresenceStateUpdated by storing state).
            let mut states = Vec::new();
            for id in &req.account_ids {
                let mut fields: Vec<PresenceField> = state
                    .presence_state
                    .get(id)
                    .map(|m| m.iter().map(|r| r.value().clone()).collect())
                    .unwrap_or_default();
                if fields.is_empty() {
                    continue;
                }
                fields.sort_by_key(|f| f.key.as_ref().map(presence_key_tuple));
                states.push(presence_field_state(*id, fields));
            }
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if !states.is_empty() {
                let note = PresenceStateUpdatedNotification {
                    subscriber_id: session._account_id,
                    states,
                };
                frames.push(presence_listener_frame(
                    method_id::presence_listener::ON_PRESENCE_STATE_UPDATED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::presence::BATCH_UNSUBSCRIBE => {
            let req = if let Some(b) = body {
                BatchUnsubscribeRequest::decode(b)?
            } else {
                BatchUnsubscribeRequest::default()
            };
            if let Some(mut entry) = state.presence_subscriptions.get_mut(&session.id) {
                entry.retain(|id| !req.account_ids.contains(id));
            }
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        _ => {
            info!(session_id = %session.id, method_id, "unknown presence method");
            Ok(Vec::new())
        }
    }
}

// --- Friends (v2 game client + desktop) ---

/// Friends listener push frame (`0xDBC01A89`, S→C).
fn friends_listener_frame(method: u32, body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::FRIENDS_LISTENER_V2),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

/// Deliver a FriendsListener notification to `target_account`'s active
/// session when it subscribed (Subscribe, method 1). The caller's own
/// session gets the frame in the returned list (works over TCP too);
/// other sessions get it through their push channel.
fn friends_notify(
    state: &BgsState,
    caller_session_id: &str,
    target_account: u64,
    method: u32,
    body: &impl prost::Message,
) -> anyhow::Result<Vec<Bytes>> {
    let mut frames = Vec::new();
    let Some(session_id) = state
        .active_accounts
        .get(&target_account)
        .map(|r| r.value().clone())
    else {
        return Ok(frames);
    };
    if !state
        .friends_subscriptions
        .contains_key(session_id.as_str())
    {
        return Ok(frames);
    }
    let frame = friends_listener_frame(method, body)?;
    if session_id == caller_session_id {
        frames.push(frame);
    } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
        let _ = tx.send(frame);
    }
    Ok(frames)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn sent_invitation_view(rec: &FriendInvitationRecord) -> SentInvitationV2 {
    SentInvitationV2 {
        id: Some(rec.id),
        target_name: rec.target_name.clone(),
        level: Some(rec.level),
        program: Some(rec.program),
        attributes: rec.attributes.clone(),
        creation_time_s: Some(rec.creation_time_s),
        note: rec.note.clone(),
        title_tag: rec.title_tag.clone(),
    }
}

fn received_invitation_view(rec: &FriendInvitationRecord) -> ReceivedInvitationV2 {
    ReceivedInvitationV2 {
        id: Some(rec.id),
        inviter: Some(UserDescriptionV2 {
            account_id: Some(rec.from),
            battle_tag: rec.inviter_battle_tag.clone(),
            full_name: rec.inviter_full_name.clone(),
        }),
        level: Some(rec.level),
        program: Some(rec.program),
        attributes: rec.attributes.clone(),
        creation_time_s: Some(rec.creation_time_s),
        expiration_time_s: None,
        ..Default::default()
    }
}

/// Resolve a SendInvitation target: account id first, then email on the
/// accounts table, then BattleTag (runtime query; no offline cache entry).
async fn resolve_friend_target(
    state: &BgsState,
    target: &SendInvitationTarget,
) -> anyhow::Result<Option<u64>> {
    use tavern_bgs::send_invitation_target::Type;
    match target.r#type.as_ref() {
        Some(Type::AccountId(id)) => Ok(Some(*id)),
        Some(Type::Email(email)) => Ok(tavern_db::accounts::find_by_email(&state.db, email)
            .await?
            .map(|a| a.id as u64)),
        Some(Type::BattleTag(battle_tag)) => {
            let id: Option<i64> =
                sqlx::query_scalar("SELECT id FROM accounts WHERE battletag = $1")
                    .bind(battle_tag)
                    .fetch_optional(&state.db)
                    .await?;
            Ok(id.map(|i| i as u64))
        }
        _ => Ok(None),
    }
}

// Friends v1 and v2 share one friendship graph: every accepted or directly
// created friendship is mirrored into both per-version views so a v1 and a
// v2 session for the same accounts see each other. Fields that exist in only
// one dialect (v1 role/privileges, v2 level/note/title/labels/battle tag)
// stay in that dialect's view; common creation time and attributes are
// converted where the two Variant layouts overlap.

fn variant_v1_to_v2(v: &Variant) -> VariantV2 {
    use variant_v2::Type;
    let r#type = if let Some(v) = v.bool_value {
        Some(Type::BoolValue(v))
    } else if let Some(v) = v.int_value {
        Some(Type::IntValue(v))
    } else if let Some(v) = v.float_value {
        Some(Type::FloatValue(v))
    } else if let Some(v) = v.string_value.clone() {
        Some(Type::StringValue(v))
    } else if let Some(v) = v.blob_value.clone() {
        Some(Type::BlobValue(v))
    } else {
        v.uint_value.map(Type::UintValue)
    };
    VariantV2 { r#type }
}

fn variant_v2_to_v1(v: &VariantV2) -> Variant {
    use variant_v2::Type;
    let mut out = Variant::default();
    match &v.r#type {
        Some(Type::BoolValue(v)) => out.bool_value = Some(*v),
        Some(Type::IntValue(v)) => out.int_value = Some(*v),
        Some(Type::FloatValue(v)) => out.float_value = Some(*v),
        Some(Type::StringValue(v)) => out.string_value = Some(v.clone()),
        Some(Type::BlobValue(v)) => out.blob_value = Some(v.clone()),
        Some(Type::UintValue(v)) => out.uint_value = Some(*v),
        None => {}
    }
    out
}

fn friend_attributes_v1_to_v2(attrs: &[Attribute]) -> Vec<AttributeV2> {
    attrs
        .iter()
        .map(|a| AttributeV2 {
            name: Some(a.name.clone()),
            value: Some(variant_v1_to_v2(&a.value)),
        })
        .collect()
}

fn friend_attributes_v2_to_v1(attrs: &[AttributeV2]) -> Vec<Attribute> {
    attrs
        .iter()
        .filter_map(|a| {
            a.name.as_ref().map(|name| Attribute {
                name: name.clone(),
                value: a.value.as_ref().map(variant_v2_to_v1).unwrap_or_default(),
            })
        })
        .collect()
}

fn friend_v1_to_v2(target: u64, f: &Friend) -> FriendV2 {
    FriendV2 {
        id: Some(target),
        level: None,
        battle_tag: None,
        full_name: None,
        attributes: friend_attributes_v1_to_v2(&f.attribute),
        creation_time_s: f.creation_time,
        note: None,
        title_tag: None,
        labels: Vec::new(),
    }
}

fn friend_v2_to_v1(target: u64, f: &FriendV2) -> Friend {
    Friend {
        account_id: account_entity_id(target),
        attribute: friend_attributes_v2_to_v1(&f.attributes),
        role: Vec::new(),
        privileges: None,
        creation_time: f.creation_time_s,
        ..Default::default()
    }
}

fn add_friend_v2(state: &BgsState, owner: u64, target: u64, friend: &FriendV2) {
    state
        .friends
        .entry(owner)
        .or_default()
        .insert(target, friend.clone());
    state
        .friends_v1
        .entry(owner)
        .or_default()
        .insert(target, friend_v2_to_v1(target, friend));
}

fn add_friend_v1(state: &BgsState, owner: u64, target: u64, friend: &Friend) {
    state
        .friends_v1
        .entry(owner)
        .or_default()
        .insert(target, friend.clone());
    state
        .friends
        .entry(owner)
        .or_default()
        .insert(target, friend_v1_to_v2(target, friend));
}

fn remove_friend_both(state: &BgsState, owner: u64, target: u64) {
    if let Some(m) = state.friends.get(&owner) {
        m.remove(&target);
    }
    if let Some(m) = state.friends_v1.get(&owner) {
        m.remove(&target);
    }
}

/// FriendsService v2 dispatch (`0x5869BE8C`, G4-G6).
///
/// In-memory friendship state: per-account friend views, invitations, and
/// labels; listener push notifications only for subscribed sessions.
async fn handle_friends_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "Friends request before authentication");
        return Ok(Vec::new());
    };
    match method_id {
        method_id::friends::SUBSCRIBE => {
            state.friends_subscriptions.insert(session.id.clone(), ());
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::friends::UNSUBSCRIBE => {
            state.friends_subscriptions.remove(&session.id);
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::friends::GET_SENT_INVITATIONS => {
            let mut invitations: Vec<SentInvitationV2> = state
                .friend_invitations
                .iter()
                .filter(|e| e.value().from == account_id)
                .map(|e| sent_invitation_view(e.value()))
                .collect();
            invitations.sort_by_key(|i| i.id);
            let resp = GetSentInvitationsResponse {
                invitations,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::friends::GET_RECEIVED_INVITATIONS => {
            let mut invitations: Vec<ReceivedInvitationV2> = state
                .friend_invitations
                .iter()
                .filter(|e| e.value().to == account_id)
                .map(|e| received_invitation_view(e.value()))
                .collect();
            invitations.sort_by_key(|i| i.id);
            let resp = GetReceivedInvitationsResponse {
                invitations,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::friends::GET_FRIENDS => {
            let mut friends: Vec<FriendV2> = state
                .friends
                .get(&account_id)
                .map(|m| m.iter().map(|r| r.value().clone()).collect())
                .unwrap_or_default();
            friends.sort_by_key(|f| f.id);
            let resp = GetFriendsResponse {
                friends,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::friends::IS_FRIEND => {
            let req = if let Some(b) = body {
                IsFriendRequest::decode(b)?
            } else {
                IsFriendRequest::default()
            };
            let result = req.target_account_id.unwrap_or(0);
            let is_friend = state
                .friends
                .get(&account_id)
                .is_some_and(|m| m.contains_key(&result));
            let resp = IsFriendResponse {
                result: Some(is_friend),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::friends::VIEW_FRIENDS => {
            let req = if let Some(b) = body {
                ViewFriendsRequestV2::decode(b)?
            } else {
                ViewFriendsRequestV2::default()
            };
            let target = req.target_account_id.unwrap_or(0);
            let mut friends: Vec<FriendOfFriendV2> = state
                .friends
                .get(&target)
                .map(|m| {
                    m.iter()
                        .map(|r| {
                            let f = r.value();
                            FriendOfFriendV2 {
                                id: f.id,
                                level: f.level,
                                full_name: f.full_name.clone(),
                                battle_tag: f.battle_tag.clone(),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            friends.sort_by_key(|f| f.id);
            let resp = ViewFriendsResponseV2 {
                friends,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::friends::SEND_INVITATION => {
            let req = if let Some(b) = body {
                SendInvitationRequestV2::decode(b)?
            } else {
                SendInvitationRequestV2::default()
            };
            let Some(target) = req.target.as_ref() else {
                warn!(session_id = %session.id, "SendInvitation without target");
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let Some(target_id) = resolve_friend_target(state, target).await? else {
                warn!(session_id = %session.id, "SendInvitation target not resolved");
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if target_id == account_id {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            let opts = req.options.clone().unwrap_or_default();
            let id = state
                .next_friend_invitation_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let rec = FriendInvitationRecord {
                id,
                from: account_id,
                to: target_id,
                level: opts.level.unwrap_or(1),
                program: 0x576f57, // "WoW" fixed32
                attributes: opts.attributes.clone(),
                creation_time_s: now_secs(),
                note: opts.note.clone(),
                title_tag: opts.title_tag.clone(),
                target_name: target.name.clone().or_else(|| {
                    use tavern_bgs::send_invitation_target::Type;
                    match target.r#type.as_ref() {
                        Some(Type::BattleTag(tag)) => Some(tag.clone()),
                        Some(Type::Email(email)) => Some(email.clone()),
                        _ => None,
                    }
                }),
                inviter_battle_tag: session.battle_tag.clone(),
                inviter_full_name: None,
            };
            state.friend_invitations.insert(id, rec.clone());
            let recv_note = ReceivedInvitationAddedNotificationV2 {
                agent_account_id: Some(target_id),
                invitations: vec![received_invitation_view(&rec)],
            };
            let sent_note = SentInvitationAddedNotificationV2 {
                agent_account_id: Some(account_id),
                invitations: vec![sent_invitation_view(&rec)],
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(friends_notify(
                state,
                &session.id,
                target_id,
                method_id::friends_listener::ON_RECEIVED_INVITATION_ADDED,
                &recv_note,
            )?);
            frames.extend(friends_notify(
                state,
                &session.id,
                account_id,
                method_id::friends_listener::ON_SENT_INVITATION_ADDED,
                &sent_note,
            )?);
            Ok(frames)
        }
        method_id::friends::ACCEPT_INVITATION => {
            let req = if let Some(b) = body {
                AcceptInvitationRequestV2::decode(b)?
            } else {
                AcceptInvitationRequestV2::default()
            };
            let inv_id = req.invitation_id.unwrap_or(0);
            let Some(rec) = state
                .friend_invitations
                .get(&inv_id)
                .map(|r| r.value().clone())
            else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if rec.to != account_id {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            state.friend_invitations.remove(&inv_id);
            let level = req
                .options
                .as_ref()
                .and_then(|o| o.level)
                .unwrap_or(rec.level);
            let now = now_secs();
            let other = FriendV2 {
                id: Some(rec.from),
                level: Some(level),
                battle_tag: rec.inviter_battle_tag.clone(),
                full_name: rec.inviter_full_name.clone(),
                attributes: rec.attributes.clone(),
                creation_time_s: Some(now),
                note: None,
                title_tag: None,
                labels: vec![],
            };
            let watcher = FriendV2 {
                id: Some(account_id),
                level: Some(rec.level),
                battle_tag: session.battle_tag.clone(),
                full_name: None,
                attributes: rec.attributes.clone(),
                creation_time_s: Some(now),
                note: rec.note.clone(),
                title_tag: rec.title_tag.clone(),
                labels: vec![],
            };
            add_friend_v2(state, account_id, rec.from, &other);
            add_friend_v2(state, rec.from, account_id, &watcher);
            let added_to_accepter = FriendAddedNotification {
                agent_account_id: Some(account_id),
                friends: vec![other],
            };
            let added_to_sender = FriendAddedNotification {
                agent_account_id: Some(rec.from),
                friends: vec![watcher],
            };
            let removed_for_accepter = ReceivedInvitationRemovedNotificationV2 {
                agent_account_id: Some(account_id),
                assignments: vec![RemovedInvitationAssignment {
                    invitation_id: Some(inv_id),
                    reason: Some(0), // INVITATION_REMOVED_REASON_ACCEPTED
                }],
            };
            let removed_for_sender = SentInvitationRemovedNotificationV2 {
                agent_account_id: Some(rec.from),
                assignments: vec![RemovedInvitationAssignment {
                    invitation_id: Some(inv_id),
                    reason: Some(0),
                }],
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(friends_notify(
                state,
                &session.id,
                account_id,
                method_id::friends_listener::ON_FRIEND_ADDED,
                &added_to_accepter,
            )?);
            frames.extend(friends_notify(
                state,
                &session.id,
                rec.from,
                method_id::friends_listener::ON_FRIEND_ADDED,
                &added_to_sender,
            )?);
            frames.extend(friends_notify(
                state,
                &session.id,
                account_id,
                method_id::friends_listener::ON_RECEIVED_INVITATION_REMOVED,
                &removed_for_accepter,
            )?);
            frames.extend(friends_notify(
                state,
                &session.id,
                rec.from,
                method_id::friends_listener::ON_SENT_INVITATION_REMOVED,
                &removed_for_sender,
            )?);
            Ok(frames)
        }
        method_id::friends::REVOKE_INVITATION => {
            let req = if let Some(b) = body {
                RevokeInvitationRequestV2::decode(b)?
            } else {
                RevokeInvitationRequestV2::default()
            };
            let inv_id = req.invitation_id.unwrap_or(0);
            let Some(rec) = state
                .friend_invitations
                .get(&inv_id)
                .map(|r| r.value().clone())
            else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if rec.from != account_id {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            state.friend_invitations.remove(&inv_id);
            let removed_for_sender = SentInvitationRemovedNotificationV2 {
                agent_account_id: Some(rec.from),
                assignments: vec![RemovedInvitationAssignment {
                    invitation_id: Some(inv_id),
                    reason: Some(2), // INVITATION_REMOVED_REASON_REVOKED
                }],
            };
            let removed_for_recipient = ReceivedInvitationRemovedNotificationV2 {
                agent_account_id: Some(rec.to),
                assignments: vec![RemovedInvitationAssignment {
                    invitation_id: Some(inv_id),
                    reason: Some(2),
                }],
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(friends_notify(
                state,
                &session.id,
                rec.from,
                method_id::friends_listener::ON_SENT_INVITATION_REMOVED,
                &removed_for_sender,
            )?);
            frames.extend(friends_notify(
                state,
                &session.id,
                rec.to,
                method_id::friends_listener::ON_RECEIVED_INVITATION_REMOVED,
                &removed_for_recipient,
            )?);
            Ok(frames)
        }
        method_id::friends::REVOKE_ALL_INVITATIONS => {
            let ids: Vec<u64> = state
                .friend_invitations
                .iter()
                .filter(|e| e.value().from == account_id)
                .map(|e| *e.key())
                .collect();
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            for inv_id in ids {
                let Some(rec) = state.friend_invitations.remove(&inv_id).map(|(_, v)| v) else {
                    continue;
                };
                let removed_for_sender = SentInvitationRemovedNotificationV2 {
                    agent_account_id: Some(rec.from),
                    assignments: vec![RemovedInvitationAssignment {
                        invitation_id: Some(inv_id),
                        reason: Some(2),
                    }],
                };
                let removed_for_recipient = ReceivedInvitationRemovedNotificationV2 {
                    agent_account_id: Some(rec.to),
                    assignments: vec![RemovedInvitationAssignment {
                        invitation_id: Some(inv_id),
                        reason: Some(2),
                    }],
                };
                frames.extend(friends_notify(
                    state,
                    &session.id,
                    rec.from,
                    method_id::friends_listener::ON_SENT_INVITATION_REMOVED,
                    &removed_for_sender,
                )?);
                frames.extend(friends_notify(
                    state,
                    &session.id,
                    rec.to,
                    method_id::friends_listener::ON_RECEIVED_INVITATION_REMOVED,
                    &removed_for_recipient,
                )?);
            }
            Ok(frames)
        }
        method_id::friends::IGNORE_INVITATION => {
            let req = if let Some(b) = body {
                IgnoreInvitationRequestV2::decode(b)?
            } else {
                IgnoreInvitationRequestV2::default()
            };
            let inv_id = req.invitation_id.unwrap_or(0);
            let Some(rec) = state
                .friend_invitations
                .get(&inv_id)
                .map(|r| r.value().clone())
            else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if rec.to != account_id {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            state.friend_invitations.remove(&inv_id);
            let removed_for_recipient = ReceivedInvitationRemovedNotificationV2 {
                agent_account_id: Some(rec.to),
                assignments: vec![RemovedInvitationAssignment {
                    invitation_id: Some(inv_id),
                    reason: Some(3), // INVITATION_REMOVED_REASON_IGNORED
                }],
            };
            let removed_for_sender = SentInvitationRemovedNotificationV2 {
                agent_account_id: Some(rec.from),
                assignments: vec![RemovedInvitationAssignment {
                    invitation_id: Some(inv_id),
                    reason: Some(3),
                }],
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(friends_notify(
                state,
                &session.id,
                account_id,
                method_id::friends_listener::ON_RECEIVED_INVITATION_REMOVED,
                &removed_for_recipient,
            )?);
            frames.extend(friends_notify(
                state,
                &session.id,
                rec.from,
                method_id::friends_listener::ON_SENT_INVITATION_REMOVED,
                &removed_for_sender,
            )?);
            Ok(frames)
        }
        method_id::friends::REMOVE_FRIEND => {
            let req = if let Some(b) = body {
                RemoveFriendRequestV2::decode(b)?
            } else {
                RemoveFriendRequestV2::default()
            };
            let target = req.target_account_id.unwrap_or(0);
            remove_friend_both(state, account_id, target);
            remove_friend_both(state, target, account_id);
            let removed_for_caller = FriendRemovedNotification {
                agent_account_id: Some(account_id),
                assignments: vec![RemovedFriendAssignment { id: Some(target) }],
            };
            let removed_for_target = FriendRemovedNotification {
                agent_account_id: Some(target),
                assignments: vec![RemovedFriendAssignment {
                    id: Some(account_id),
                }],
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(friends_notify(
                state,
                &session.id,
                account_id,
                method_id::friends_listener::ON_FRIEND_REMOVED,
                &removed_for_caller,
            )?);
            frames.extend(friends_notify(
                state,
                &session.id,
                target,
                method_id::friends_listener::ON_FRIEND_REMOVED,
                &removed_for_target,
            )?);
            Ok(frames)
        }
        method_id::friends::UPDATE_FRIEND_STATE => {
            let req = if let Some(b) = body {
                UpdateFriendStateRequestV2::decode(b)?
            } else {
                UpdateFriendStateRequestV2::default()
            };
            let target = req.target_account_id.unwrap_or(0);
            let opts = req.options.clone().unwrap_or_default();
            let mut updated = None;
            if let Some(m) = state.friends.get(&account_id)
                && let Some(mut entry) = m.get_mut(&target)
            {
                let f = entry.value_mut();
                if !opts.attributes.is_empty() {
                    f.attributes = opts.attributes.clone();
                }
                if opts.note.is_some() {
                    f.note = opts.note.clone();
                }
                if opts.title_tag.is_some() {
                    f.title_tag = opts.title_tag.clone();
                }
                if let Some(labels) = opts.labels.as_ref() {
                    f.labels = labels.label_ids.clone();
                }
                updated = Some(f.clone());
            }
            if let Some(friend) = updated.as_ref()
                && let Some(m) = state.friends_v1.get(&account_id)
                && let Some(mut entry) = m.get_mut(&target)
            {
                entry.value_mut().attribute = friend_attributes_v2_to_v1(&friend.attributes);
            }
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if let Some(friend) = updated {
                let note = UpdateFriendStateNotificationV2 {
                    agent_account_id: Some(account_id),
                    assignments: vec![FriendStateAssignment {
                        id: friend.id,
                        level: friend.level,
                        attributes: friend.attributes.clone(),
                        note: friend.note.clone(),
                        title_tag: friend.title_tag.clone(),
                        labels: Some(LabelAssignment {
                            label_ids: friend.labels.clone(),
                        }),
                    }],
                };
                frames.extend(friends_notify(
                    state,
                    &session.id,
                    account_id,
                    method_id::friends_listener::ON_UPDATE_FRIEND_STATE,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::friends::GET_LABELS => {
            let mut labels: Vec<Label> = state
                .friend_labels
                .get(&account_id)
                .map(|m| m.iter().map(|r| r.value().clone()).collect())
                .unwrap_or_default();
            labels.sort_by_key(|l| l.id);
            let resp = GetLabelsResponse { labels };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::friends::CREATE_LABEL => {
            let req = if let Some(b) = body {
                CreateLabelRequest::decode(b)?
            } else {
                CreateLabelRequest::default()
            };
            let id = state
                .next_friend_label_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed) as u32;
            let label = Label {
                id: Some(id),
                name: req.name.clone(),
            };
            state
                .friend_labels
                .entry(account_id)
                .or_default()
                .insert(id, label.clone());
            let note = LabelCreatedNotification {
                label: Some(label.clone()),
            };
            let resp = CreateLabelResponse { label: Some(label) };
            let mut frames = vec![serialize_frame(&resp_header, Some(&resp.encode_to_vec()))?];
            frames.extend(friends_notify(
                state,
                &session.id,
                account_id,
                method_id::friends_listener::ON_LABEL_CREATED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::friends::RENAME_LABEL => {
            let req = if let Some(b) = body {
                RenameLabelRequest::decode(b)?
            } else {
                RenameLabelRequest::default()
            };
            let id = req.label_id.unwrap_or(0);
            let mut note = None;
            if let Some(m) = state.friend_labels.get(&account_id)
                && let Some(mut entry) = m.get_mut(&id)
            {
                entry.value_mut().name = req.name.clone();
                note = Some(LabelUpdatedNotification {
                    label: Some(entry.value().clone()),
                });
            }
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if let Some(n) = note {
                frames.extend(friends_notify(
                    state,
                    &session.id,
                    account_id,
                    method_id::friends_listener::ON_LABEL_UPDATED,
                    &n,
                )?);
            }
            Ok(frames)
        }
        method_id::friends::REMOVE_LABEL => {
            let req = if let Some(b) = body {
                RemoveLabelRequest::decode(b)?
            } else {
                RemoveLabelRequest::default()
            };
            let id = req.label_id.unwrap_or(0);
            if let Some(m) = state.friend_labels.get(&account_id) {
                m.remove(&id);
            }
            let note = LabelRemovedNotification { label_id: Some(id) };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(friends_notify(
                state,
                &session.id,
                account_id,
                method_id::friends_listener::ON_LABEL_REMOVED,
                &note,
            )?);
            Ok(frames)
        }
        _ => {
            info!(session_id = %session.id, method_id, "unknown friends method");
            Ok(Vec::new())
        }
    }
}

// --- Friends v1 (v1 game client) ---

/// Account-level EntityId: high = 0, low = account id. Game accounts use
/// high = program id (`0x576f57` for WoW), low = game account id.
fn account_entity_id(account_id: u64) -> EntityId {
    EntityId {
        high: 0,
        low: account_id,
    }
}

/// FriendsNotify push frame (`0x6F259A13`, S→C).
fn friends_notify_v1_frame(method: u32, body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::FRIENDS_NOTIFY_V1),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

/// Deliver a FriendsNotify notification to `target_account`'s active
/// session when it subscribed (Subscribe, method 1). The caller's own
/// session gets the frame in the returned list (works over TCP too);
/// other sessions get it through their push channel.
fn friends_notify_v1(
    state: &BgsState,
    caller_session_id: &str,
    target_account: u64,
    method: u32,
    body: &impl prost::Message,
) -> anyhow::Result<Vec<Bytes>> {
    let mut frames = Vec::new();
    let Some(session_id) = state
        .active_accounts
        .get(&target_account)
        .map(|r| r.value().clone())
    else {
        return Ok(frames);
    };
    if !state
        .friends_v1_subscriptions
        .contains_key(session_id.as_str())
    {
        return Ok(frames);
    }
    let frame = friends_notify_v1_frame(method, body)?;
    if session_id == caller_session_id {
        frames.push(frame);
    } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
        let _ = tx.send(frame);
    }
    Ok(frames)
}

fn received_invitation_v1_view(rec: &FriendInvitationRecordV1) -> ReceivedInvitation {
    ReceivedInvitation {
        id: rec.id,
        inviter_identity: Identity {
            account_id: Some(account_entity_id(rec.from)),
            game_account_id: None,
        },
        invitee_identity: Identity {
            account_id: Some(account_entity_id(rec.to)),
            game_account_id: None,
        },
        inviter_name: rec.inviter_name.clone(),
        invitee_name: rec.invitee_name.clone(),
        invitation_message: rec.invitation_message.clone(),
        creation_time: Some(rec.creation_time),
        expiration_time: rec.expiration_time,
        program: Some(rec.program),
    }
}

fn sent_invitation_v1_view(rec: &FriendInvitationRecordV1) -> SentInvitation {
    SentInvitation {
        id: Some(rec.id),
        target_name: rec.invitee_name.clone(),
        role: None,
        attribute: Vec::new(),
        creation_time: Some(rec.creation_time),
        program: Some(rec.program),
    }
}

fn friend_v1_list(state: &BgsState, account_id: u64) -> Vec<Friend> {
    let mut friends: Vec<Friend> = state
        .friends_v1
        .get(&account_id)
        .map(|m| m.iter().map(|r| r.value().clone()).collect())
        .unwrap_or_default();
    friends.sort_by_key(|f| f.account_id.low);
    friends
}

/// Push the pair of invitation-removed notifications for `rec`.
fn notify_friends_v1_invitation_removed(
    state: &BgsState,
    caller_session_id: &str,
    rec: &FriendInvitationRecordV1,
    reason: u32,
) -> anyhow::Result<Vec<Bytes>> {
    let removed_for_sender = SentInvitationRemovedNotification {
        account_id: Some(account_entity_id(rec.from)),
        invitation_id: Some(rec.id),
        reason: Some(reason),
        ..Default::default()
    };
    let removed_for_recipient = InvitationNotification {
        invitation: received_invitation_v1_view(rec),
        reason: Some(reason),
        account_id: Some(account_entity_id(rec.to)),
        ..Default::default()
    };
    let mut frames = friends_notify_v1(
        state,
        caller_session_id,
        rec.from,
        method_id::friends_notify_v1::ON_SENT_INVITATION_REMOVED,
        &removed_for_sender,
    )?;
    frames.extend(friends_notify_v1(
        state,
        caller_session_id,
        rec.to,
        method_id::friends_notify_v1::ON_RECEIVED_INVITATION_REMOVED,
        &removed_for_recipient,
    )?);
    Ok(frames)
}

/// Push OnFriendAdded to one side of a new friendship.
fn notify_friends_v1_friend_added(
    state: &BgsState,
    caller_session_id: &str,
    target_account: u64,
    friend: Friend,
) -> anyhow::Result<Vec<Bytes>> {
    let note = FriendNotification {
        target: friend,
        account_id: Some(account_entity_id(target_account)),
        ..Default::default()
    };
    friends_notify_v1(
        state,
        caller_session_id,
        target_account,
        method_id::friends_notify_v1::ON_FRIEND_ADDED,
        &note,
    )
}

/// FriendsService v1 dispatch (`0xA3DDB1BD`, G0-G3).
///
/// In-memory friendship state keyed by account id, separate from the
/// Friends v2 maps (the v1 Friend/Identity shapes differ from v2). The
/// v1 `Role` list is empty and the max_* limits stay unset: no client
/// constant defines them.
async fn handle_friends_v1_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "Friends v1 request before authentication");
        return Ok(Vec::new());
    };
    match method_id {
        method_id::friends_v1::SUBSCRIBE => {
            state
                .friends_v1_subscriptions
                .insert(session.id.clone(), ());
            let mut received: Vec<ReceivedInvitation> = state
                .friend_invitations_v1
                .iter()
                .filter(|e| e.value().to == account_id)
                .map(|e| received_invitation_v1_view(e.value()))
                .collect();
            received.sort_by_key(|i| i.id);
            let mut sent: Vec<SentInvitation> = state
                .friend_invitations_v1
                .iter()
                .filter(|e| e.value().from == account_id)
                .map(|e| sent_invitation_v1_view(e.value()))
                .collect();
            sent.sort_by_key(|i| i.id);
            let resp = SubscribeResponse {
                max_friends: None,
                max_received_invitations: None,
                max_sent_invitations: None,
                role: Vec::new(),
                friends: friend_v1_list(state, account_id),
                received_invitations: received,
                sent_invitations: sent,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::friends_v1::UNSUBSCRIBE => {
            state.friends_v1_subscriptions.remove(&session.id);
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::friends_v1::SEND_INVITATION => {
            let req = if let Some(b) = body {
                SendInvitationRequest::decode(b)?
            } else {
                SendInvitationRequest::default()
            };
            let target = req.target_id.low;
            if target == 0 || target == account_id {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            let id = state
                .next_friend_v1_invitation_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let rec = FriendInvitationRecordV1 {
                id,
                from: account_id,
                to: target,
                inviter_name: session.battle_tag.clone(),
                invitee_name: None,
                #[allow(deprecated)]
                invitation_message: req.params.invitation_message.clone(),
                creation_time: now_secs(),
                expiration_time: req.params.expiration_time,
                program: 0x576f57, // "WoW" fixed32
            };
            state.friend_invitations_v1.insert(id, rec.clone());
            let recv_note = InvitationNotification {
                invitation: received_invitation_v1_view(&rec),
                reason: Some(0),
                account_id: Some(account_entity_id(target)),
                ..Default::default()
            };
            let sent_note = SentInvitationAddedNotification {
                account_id: Some(account_entity_id(account_id)),
                invitation: Some(sent_invitation_v1_view(&rec)),
                ..Default::default()
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(friends_notify_v1(
                state,
                &session.id,
                target,
                method_id::friends_notify_v1::ON_RECEIVED_INVITATION_ADDED,
                &recv_note,
            )?);
            frames.extend(friends_notify_v1(
                state,
                &session.id,
                account_id,
                method_id::friends_notify_v1::ON_SENT_INVITATION_ADDED,
                &sent_note,
            )?);
            Ok(frames)
        }
        method_id::friends_v1::ACCEPT_INVITATION => {
            let req = if let Some(b) = body {
                AcceptInvitationRequest::decode(b)?
            } else {
                AcceptInvitationRequest::default()
            };
            let inv_id = req.invitation_id;
            let Some(rec) = state
                .friend_invitations_v1
                .get(&inv_id)
                .map(|r| r.value().clone())
            else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if rec.to != account_id {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            state.friend_invitations_v1.remove(&inv_id);
            let now = now_secs();
            let other = Friend {
                account_id: account_entity_id(rec.from),
                attribute: Vec::new(),
                role: Vec::new(),
                privileges: None,
                creation_time: Some(now),
                ..Default::default()
            };
            let watcher = Friend {
                account_id: account_entity_id(account_id),
                attribute: Vec::new(),
                role: req
                    .options
                    .as_ref()
                    .and_then(|o| o.role)
                    .into_iter()
                    .collect(),
                privileges: None,
                creation_time: Some(now),
                ..Default::default()
            };
            add_friend_v1(state, account_id, rec.from, &other);
            add_friend_v1(state, rec.from, account_id, &watcher);
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(notify_friends_v1_friend_added(
                state,
                &session.id,
                account_id,
                other,
            )?);
            frames.extend(notify_friends_v1_friend_added(
                state,
                &session.id,
                rec.from,
                watcher,
            )?);
            frames.extend(notify_friends_v1_invitation_removed(
                state,
                &session.id,
                &rec,
                0, // INVITATION_REMOVED_REASON_ACCEPTED
            )?);
            Ok(frames)
        }
        method_id::friends_v1::REVOKE_INVITATION => {
            let req = if let Some(b) = body {
                RevokeInvitationRequest::decode(b)?
            } else {
                RevokeInvitationRequest::default()
            };
            let inv_id = req.invitation_id.unwrap_or(0);
            let Some(rec) = state
                .friend_invitations_v1
                .get(&inv_id)
                .map(|r| r.value().clone())
            else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if rec.from != account_id {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            state.friend_invitations_v1.remove(&inv_id);
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(notify_friends_v1_invitation_removed(
                state,
                &session.id,
                &rec,
                2, // INVITATION_REMOVED_REASON_REVOKED
            )?);
            Ok(frames)
        }
        method_id::friends_v1::DECLINE_INVITATION => {
            let req = if let Some(b) = body {
                DeclineInvitationRequest::decode(b)?
            } else {
                DeclineInvitationRequest::default()
            };
            let inv_id = req.invitation_id;
            let Some(rec) = state
                .friend_invitations_v1
                .get(&inv_id)
                .map(|r| r.value().clone())
            else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if rec.to != account_id {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            state.friend_invitations_v1.remove(&inv_id);
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(notify_friends_v1_invitation_removed(
                state,
                &session.id,
                &rec,
                1, // INVITATION_REMOVED_REASON_DECLINED
            )?);
            Ok(frames)
        }
        method_id::friends_v1::IGNORE_INVITATION => {
            let req = if let Some(b) = body {
                IgnoreInvitationRequest::decode(b)?
            } else {
                IgnoreInvitationRequest::default()
            };
            let inv_id = req.invitation_id;
            let Some(rec) = state
                .friend_invitations_v1
                .get(&inv_id)
                .map(|r| r.value().clone())
            else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if rec.to != account_id {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            state.friend_invitations_v1.remove(&inv_id);
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(notify_friends_v1_invitation_removed(
                state,
                &session.id,
                &rec,
                3, // INVITATION_REMOVED_REASON_IGNORED
            )?);
            Ok(frames)
        }
        method_id::friends_v1::REVOKE_ALL_INVITATIONS => {
            let ids: Vec<u64> = state
                .friend_invitations_v1
                .iter()
                .filter(|e| e.value().from == account_id)
                .map(|e| *e.key())
                .collect();
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            for inv_id in ids {
                let Some((_, rec)) = state.friend_invitations_v1.remove(&inv_id) else {
                    continue;
                };
                frames.extend(notify_friends_v1_invitation_removed(
                    state,
                    &session.id,
                    &rec,
                    2,
                )?);
            }
            Ok(frames)
        }
        method_id::friends_v1::REMOVE_FRIEND => {
            let req = if let Some(b) = body {
                RemoveFriendRequest::decode(b)?
            } else {
                RemoveFriendRequest::default()
            };
            let target = req.target_id.low;
            let friend_for_caller = state
                .friends_v1
                .get(&account_id)
                .and_then(|m| m.remove(&target))
                .map(|(_, f)| f)
                .unwrap_or_else(|| Friend {
                    account_id: account_entity_id(target),
                    ..Default::default()
                });
            let friend_for_target = state
                .friends_v1
                .get(&target)
                .and_then(|m| m.remove(&account_id))
                .map(|(_, f)| f)
                .unwrap_or_else(|| Friend {
                    account_id: account_entity_id(account_id),
                    ..Default::default()
                });
            remove_friend_both(state, account_id, target);
            remove_friend_both(state, target, account_id);
            let removed_for_caller = FriendNotification {
                target: friend_for_caller,
                account_id: Some(account_entity_id(account_id)),
                ..Default::default()
            };
            let removed_for_target = FriendNotification {
                target: friend_for_target,
                account_id: Some(account_entity_id(target)),
                ..Default::default()
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(friends_notify_v1(
                state,
                &session.id,
                account_id,
                method_id::friends_notify_v1::ON_FRIEND_REMOVED,
                &removed_for_caller,
            )?);
            frames.extend(friends_notify_v1(
                state,
                &session.id,
                target,
                method_id::friends_notify_v1::ON_FRIEND_REMOVED,
                &removed_for_target,
            )?);
            Ok(frames)
        }
        method_id::friends_v1::VIEW_FRIENDS => {
            let req = if let Some(b) = body {
                ViewFriendsRequest::decode(b)?
            } else {
                ViewFriendsRequest::default()
            };
            let target = req.target_id.low;
            let mut friends: Vec<FriendOfFriend> = state
                .friends_v1
                .get(&target)
                .map(|m| {
                    m.iter()
                        .map(|r| {
                            let f = r.value();
                            FriendOfFriend {
                                account_id: Some(f.account_id),
                                role: f.role.clone(),
                                privileges: f.privileges,
                                full_name: None,
                                battle_tag: None,
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            friends.sort_by_key(|f| f.account_id.as_ref().map(|e| e.low).unwrap_or(0));
            let resp = ViewFriendsResponse { friends };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::friends_v1::UPDATE_FRIEND_STATE => {
            let req = if let Some(b) = body {
                UpdateFriendStateRequest::decode(b)?
            } else {
                UpdateFriendStateRequest::default()
            };
            let target = req.target_id.low;
            let mut updated = None;
            if let Some(m) = state.friends_v1.get(&account_id)
                && let Some(mut entry) = m.get_mut(&target)
            {
                entry.value_mut().attribute = req.attribute.clone();
                updated = Some(entry.value().clone());
            }
            if let Some(friend) = updated.as_ref()
                && let Some(m) = state.friends.get(&account_id)
                && let Some(mut entry) = m.get_mut(&target)
            {
                entry.value_mut().attributes = friend_attributes_v1_to_v2(&friend.attribute);
            }
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if let Some(changed_friend) = updated {
                let note = UpdateFriendStateNotification {
                    changed_friend,
                    account_id: Some(account_entity_id(account_id)),
                    ..Default::default()
                };
                frames.extend(friends_notify_v1(
                    state,
                    &session.id,
                    account_id,
                    method_id::friends_notify_v1::ON_UPDATE_FRIEND_STATE,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::friends_v1::GET_FRIEND_LIST => {
            let _req = if let Some(b) = body {
                GetFriendListRequest::decode(b)?
            } else {
                GetFriendListRequest::default()
            };
            let resp = GetFriendListResponse {
                friends: friend_v1_list(state, account_id),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::friends_v1::CREATE_FRIENDSHIP => {
            let req = if let Some(b) = body {
                CreateFriendshipRequest::decode(b)?
            } else {
                CreateFriendshipRequest::default()
            };
            let target = req.target_id.as_ref().map(|e| e.low).unwrap_or(0);
            if target == 0 || target == account_id {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            let now = now_secs();
            let other = Friend {
                account_id: account_entity_id(target),
                attribute: Vec::new(),
                role: req.role.clone(),
                privileges: None,
                creation_time: Some(now),
                ..Default::default()
            };
            let watcher = Friend {
                account_id: account_entity_id(account_id),
                attribute: Vec::new(),
                role: Vec::new(),
                privileges: None,
                creation_time: Some(now),
                ..Default::default()
            };
            add_friend_v1(state, account_id, target, &other);
            add_friend_v1(state, target, account_id, &watcher);
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(notify_friends_v1_friend_added(
                state,
                &session.id,
                account_id,
                other,
            )?);
            frames.extend(notify_friends_v1_friend_added(
                state,
                &session.id,
                target,
                watcher,
            )?);
            Ok(frames)
        }
        _ => {
            info!(session_id = %session.id, method_id, "unknown friends v1 method");
            Ok(Vec::new())
        }
    }
}

// --- Channel v2 and ChannelMembership v2 (desktop app) ---

fn channel_id_key(id: &Option<ChannelId>) -> Option<u32> {
    id.as_ref().and_then(|c| c.id)
}

fn channel_description_from(channel: &Channel) -> ChannelDescription {
    ChannelDescription {
        id: channel.id,
        r#type: channel.r#type.clone(),
        name: channel.name.clone(),
        privacy_level: channel.privacy_level,
        attribute: channel.attribute.clone(),
        member_count: Some(channel.member.len() as u32),
        state_type: None,
    }
}

fn channel_view(state: &BgsState, key: u32, channel: &Channel) -> Channel {
    let mut view = channel.clone();
    view.invitation = state
        .channel_invitations
        .iter()
        .filter_map(|e| {
            let rec = e.value();
            let cid = rec
                .invitation
                .channel
                .as_ref()
                .and_then(|d| d.id.as_ref())
                .and_then(|i| i.id);
            (cid == Some(key)).then(|| rec.invitation.clone())
        })
        .collect();
    view
}

fn channel_membership_state(state: &BgsState, account_id: u64) -> ChannelMembershipState {
    let mut description: Vec<ChannelDescription> = state
        .channels
        .iter()
        .filter(|e| {
            e.value()
                .member
                .iter()
                .any(|m| m.account_id == Some(account_id))
        })
        .map(|e| channel_description_from(e.value()))
        .collect();
    description.sort_by_key(|d| d.id.as_ref().and_then(|i| i.id));
    let mut invitation: Vec<ChannelInvitation> = state
        .channel_invitations
        .iter()
        .filter(|e| e.value().to == account_id)
        .map(|e| e.value().invitation.clone())
        .collect();
    invitation.sort_by_key(|i| i.id);
    ChannelMembershipState {
        description,
        invitation,
    }
}

fn channel_member_description(account_id: u64, battle_tag: Option<&str>) -> MemberDescriptionV2 {
    MemberDescriptionV2 {
        battle_tag: battle_tag.map(str::to_string),
        account_id: Some(account_id),
        ..Default::default()
    }
}

fn channel_listener_frame(method: u32, body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::CHANNEL_LISTENER_V2),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

fn channel_membership_listener_frame(
    method: u32,
    body: &impl prost::Message,
) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::CHANNEL_MEMBERSHIP_LISTENER_V2),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

/// Deliver a ChannelListener notification to every subscribed session for
/// `channel_key`; the caller's own session gets the frame in the returned list.
fn channel_broadcast(
    state: &BgsState,
    caller_session_id: &str,
    channel_key: u32,
    method: u32,
    body: &impl prost::Message,
) -> anyhow::Result<Vec<Bytes>> {
    let frame = channel_listener_frame(method, body)?;
    let mut frames = Vec::new();
    for entry in state.channel_subscriptions.iter() {
        if !entry.value().contains(&channel_key) {
            continue;
        }
        let session_id = entry.key();
        if session_id == caller_session_id {
            frames.push(frame.clone());
        } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
            let _ = tx.send(frame.clone());
        }
    }
    Ok(frames)
}

/// Deliver a ChannelMembershipListener notification to `target_account`'s
/// active session when it subscribed.
fn channel_membership_notify(
    state: &BgsState,
    caller_session_id: &str,
    target_account: u64,
    method: u32,
    body: &impl prost::Message,
) -> anyhow::Result<Vec<Bytes>> {
    let mut frames = Vec::new();
    let Some(session_id) = state
        .active_accounts
        .get(&target_account)
        .map(|r| r.value().clone())
    else {
        return Ok(frames);
    };
    if !state
        .channel_membership_subscriptions
        .contains_key(session_id.as_str())
    {
        return Ok(frames);
    }
    let frame = channel_membership_listener_frame(method, body)?;
    if session_id == caller_session_id {
        frames.push(frame);
    } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
        let _ = tx.send(frame);
    }
    Ok(frames)
}

fn channel_member_by_account(channel: &Channel, account_id: u64) -> Option<usize> {
    channel
        .member
        .iter()
        .position(|m| m.account_id == Some(account_id))
}

fn channel_member_by_game_account(
    channel: &Channel,
    game_account_id: Option<u32>,
) -> Option<usize> {
    let id = game_account_id?;
    channel.member.iter().position(|m| {
        m.game_account
            .as_ref()
            .and_then(|g| g.id)
            .is_some_and(|mid| mid == id as u64)
    })
}

/// ChannelService v2 dispatch (`0x798D39D1`, G6).
///
/// In-memory channels, members, messages, invitations, roles, and
/// subscriptions. ChannelListener notifications are pushed to sessions
/// subscribed to the channel; membership notifications go to subscribed
/// sessions of the acting account (subscriptions cleared on disconnect).
async fn handle_channel_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "Channel request before authentication");
        return Ok(Vec::new());
    };
    match method_id {
        method_id::channel::CREATE_CHANNEL => {
            let req = if let Some(b) = body {
                CreateChannelRequest::decode(b)?
            } else {
                CreateChannelRequest::default()
            };
            let opts = req.options.unwrap_or_default();
            let key = state
                .next_channel_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let channel_id = ChannelId {
                host: Some(ProcessId {
                    label: 1,
                    epoch: now_secs() as u32,
                }),
                id: Some(key),
                region: Some(1),
            };
            let member_opts = opts.member.clone().unwrap_or_default();
            let member = Member {
                battle_tag: session.battle_tag.clone(),
                attribute: member_opts.attribute,
                account_id: Some(account_id),
                game_account: member_opts.member_game_account,
                ..Default::default()
            };
            let channel = Channel {
                id: Some(channel_id),
                r#type: opts.r#type,
                name: opts.name,
                privacy_level: opts.privacy_level,
                attribute: opts.attribute,
                member: vec![member],
                ..Default::default()
            };
            let desc = channel_description_from(&channel);
            state.channels.insert(key, channel);
            let note = ChannelAddedNotification {
                membership: Some(desc),
                ..Default::default()
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(channel_membership_notify(
                state,
                &session.id,
                account_id,
                method_id::channel_membership_listener::ON_CHANNEL_ADDED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::channel::DISSOLVE_CHANNEL => {
            let req = if let Some(b) = body {
                DissolveChannelRequest::decode(b)?
            } else {
                DissolveChannelRequest::default()
            };
            let Some(key) = channel_id_key(&req.channel_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let Some((_, channel)) = state.channels.remove(&key) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let note = ChannelRemovedNotification {
                channel_id: channel.id,
                reason: Some(2), // CHANNEL_REMOVED_REASON_DISSOLVED_BY_MEMBER
                ..Default::default()
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            for member in channel.member {
                if let Some(acct) = member.account_id {
                    frames.extend(channel_membership_notify(
                        state,
                        &session.id,
                        acct,
                        method_id::channel_membership_listener::ON_CHANNEL_REMOVED,
                        &note,
                    )?);
                }
            }
            Ok(frames)
        }
        method_id::channel::GET_CHANNEL => {
            let req = if let Some(b) = body {
                GetChannelRequest::decode(b)?
            } else {
                GetChannelRequest::default()
            };
            let resp = if let Some(key) = channel_id_key(&req.channel_id) {
                if let Some(ch) = state.channels.get(&key) {
                    GetChannelResponse {
                        channel: Some(channel_view(state, key, ch.value())),
                    }
                } else {
                    GetChannelResponse::default()
                }
            } else {
                GetChannelResponse::default()
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::channel::GET_PUBLIC_CHANNEL_TYPES => {
            let mut seen = std::collections::HashSet::new();
            let mut channel = Vec::new();
            for entry in state.channels.iter() {
                let ch = entry.value();
                let ktype = ch.r#type.clone();
                let key = (
                    ktype.as_ref().and_then(|t| t.program),
                    ktype.as_ref().and_then(|t| t.channel_type.clone()),
                );
                if seen.insert(key) {
                    channel.push(PublicChannelType {
                        r#type: ktype,
                        name: ch.name.clone(),
                        identity: None,
                    });
                }
            }
            let resp = GetPublicChannelTypesResponse {
                channel,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::channel::SUBSCRIBE => {
            let req = if let Some(b) = body {
                SubscribeRequestV6::decode(b)?
            } else {
                SubscribeRequestV6::default()
            };
            let mut response = SubscribeResponseV7::default();
            if let Some(key) = channel_id_key(&req.channel_id)
                && let Some(ch) = state.channels.get(&key)
            {
                let mut entry = state
                    .channel_subscriptions
                    .entry(session.id.clone())
                    .or_default();
                if !entry.contains(&key) {
                    entry.push(key);
                }
                response.channel = Some(channel_view(state, key, ch.value()));
            }
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&response.encode_to_vec()),
            )?])
        }
        method_id::channel::UNSUBSCRIBE => {
            let req = if let Some(b) = body {
                UnsubscribeRequestV6::decode(b)?
            } else {
                UnsubscribeRequestV6::default()
            };
            if let Some(key) = channel_id_key(&req.channel_id)
                && let Some(mut entry) = state.channel_subscriptions.get_mut(&session.id)
            {
                entry.retain(|k| *k != key);
            }
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::channel::SEND_MESSAGE => {
            let req = if let Some(b) = body {
                SendMessageRequest::decode(b)?
            } else {
                SendMessageRequest::default()
            };
            let Some(key) = channel_id_key(&req.channel_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if !state.channels.contains_key(&key) {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            let opts = req.options.unwrap_or_default();
            let message = ChannelMessage {
                content: opts.content,
                attribute: opts.attribute,
                creation_time: Some(now_secs()),
                ..Default::default()
            };
            state
                .channel_messages
                .entry(key)
                .or_default()
                .push(message.clone());
            let note = SendMessageNotification {
                channel_id: req.channel_id,
                message: Some(message),
                message_origin: Some(0),
                ..Default::default()
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(channel_broadcast(
                state,
                &session.id,
                key,
                method_id::channel_listener::ON_SEND_MESSAGE,
                &note,
            )?);
            Ok(frames)
        }
        method_id::channel::SET_TYPING_INDICATOR => {
            let req = if let Some(b) = body {
                SetTypingIndicatorRequestV2::decode(b)?
            } else {
                SetTypingIndicatorRequestV2::default()
            };
            let Some(key) = channel_id_key(&req.channel_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let note = TypingIndicatorNotificationV2 {
                channel_id: req.channel_id,
                epoch: Some(now_secs()),
                action: req.action,
                ..Default::default()
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(channel_broadcast(
                state,
                &session.id,
                key,
                method_id::channel_listener::ON_TYPING_INDICATOR,
                &note,
            )?);
            Ok(frames)
        }
        method_id::channel::JOIN => {
            let req = if let Some(b) = body {
                JoinRequest::decode(b)?
            } else {
                JoinRequest::default()
            };
            let Some(key) = channel_id_key(&req.channel_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let member_opts = req.member.clone().unwrap_or_default();
            let mut added = None;
            let mut desc = None;
            if let Some(mut ch) = state.channels.get_mut(&key)
                && channel_member_by_account(ch.value(), account_id).is_none()
            {
                let member = Member {
                    battle_tag: session.battle_tag.clone(),
                    attribute: member_opts.attribute,
                    account_id: Some(account_id),
                    game_account: member_opts.member_game_account,
                    ..Default::default()
                };
                ch.member.push(member.clone());
                added = Some(member);
                desc = Some(channel_description_from(ch.value()));
            }
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if let Some(member) = added {
                let note = MemberAddedNotification {
                    channel_id: req.channel_id,
                    member: Some(member),
                    ..Default::default()
                };
                frames.extend(channel_broadcast(
                    state,
                    &session.id,
                    key,
                    method_id::channel_listener::ON_MEMBER_ADDED,
                    &note,
                )?);
                if let Some(desc) = desc {
                    let added_note = ChannelAddedNotification {
                        membership: Some(desc),
                        ..Default::default()
                    };
                    frames.extend(channel_membership_notify(
                        state,
                        &session.id,
                        account_id,
                        method_id::channel_membership_listener::ON_CHANNEL_ADDED,
                        &added_note,
                    )?);
                }
            }
            Ok(frames)
        }
        method_id::channel::LEAVE => {
            let req = if let Some(b) = body {
                LeaveRequest::decode(b)?
            } else {
                LeaveRequest::default()
            };
            let Some(key) = channel_id_key(&req.channel_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let mut removed = false;
            if let Some(mut ch) = state.channels.get_mut(&key) {
                if let Some(idx) = channel_member_by_account(ch.value(), account_id) {
                    ch.member.remove(idx);
                    removed = true;
                }
                let note = ChannelRemovedNotification {
                    channel_id: ch.id,
                    reason: Some(0), // CHANNEL_REMOVED_REASON_MEMBER_LEFT
                    ..Default::default()
                };
                let mut frames = vec![serialize_frame(&resp_header, None)?];
                if removed {
                    let member_note = MemberRemovedNotification {
                        channel_id: req.channel_id,
                        reason: Some(0),
                        member_account_id: Some(account_id),
                        ..Default::default()
                    };
                    drop(ch);
                    frames.extend(channel_broadcast(
                        state,
                        &session.id,
                        key,
                        method_id::channel_listener::ON_MEMBER_REMOVED,
                        &member_note,
                    )?);
                } else {
                    drop(ch);
                }
                frames.extend(channel_membership_notify(
                    state,
                    &session.id,
                    account_id,
                    method_id::channel_membership_listener::ON_CHANNEL_REMOVED,
                    &note,
                )?);
                return Ok(frames);
            }
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::channel::KICK => {
            let req = if let Some(b) = body {
                KickRequest::decode(b)?
            } else {
                KickRequest::default()
            };
            let Some(key) = channel_id_key(&req.channel_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let target_ga = req
                .target_game_account
                .and_then(|g| g.id.map(|id| id as u32));
            let mut removed_account = None;
            if let Some(mut ch) = state.channels.get_mut(&key)
                && let Some(idx) = channel_member_by_game_account(ch.value(), target_ga)
            {
                let m = ch.member.remove(idx);
                removed_account = m.account_id;
            }
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if let Some(target) = removed_account {
                let note = MemberRemovedNotification {
                    channel_id: req.channel_id,
                    reason: Some(1), // CHANNEL_REMOVED_REASON_MEMBER_KICKED
                    member_account_id: Some(target),
                    ..Default::default()
                };
                frames.extend(channel_broadcast(
                    state,
                    &session.id,
                    key,
                    method_id::channel_listener::ON_MEMBER_REMOVED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::channel::SET_ATTRIBUTE => {
            let req = if let Some(b) = body {
                SetAttributeRequest::decode(b)?
            } else {
                SetAttributeRequest::default()
            };
            let Some(key) = channel_id_key(&req.channel_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if let Some(mut ch) = state.channels.get_mut(&key) {
                ch.attribute = req.attribute.clone();
            }
            let note = AttributeChangedNotification {
                channel_id: req.channel_id,
                attribute: req.attribute,
                ..Default::default()
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(channel_broadcast(
                state,
                &session.id,
                key,
                method_id::channel_listener::ON_ATTRIBUTE_CHANGED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::channel::SET_PRIVACY_LEVEL => {
            let req = if let Some(b) = body {
                SetPrivacyLevelRequest::decode(b)?
            } else {
                SetPrivacyLevelRequest::default()
            };
            let Some(key) = channel_id_key(&req.channel_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if let Some(mut ch) = state.channels.get_mut(&key) {
                ch.privacy_level = req.privacy_level;
            }
            let note = PrivacyLevelChangedNotification {
                channel_id: req.channel_id,
                privacy_level: req.privacy_level,
                ..Default::default()
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(channel_broadcast(
                state,
                &session.id,
                key,
                method_id::channel_listener::ON_PRIVACY_LEVEL_CHANGED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::channel::SET_MEMBER_ATTRIBUTE => {
            let req = if let Some(b) = body {
                SetMemberAttributeRequest::decode(b)?
            } else {
                SetMemberAttributeRequest::default()
            };
            let Some(key) = channel_id_key(&req.channel_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let assignment = req.assignment.unwrap_or_default();
            let target_ga = assignment
                .member_game_account
                .as_ref()
                .and_then(|g| g.id.map(|id| id as u32));
            if let Some(mut ch) = state.channels.get_mut(&key) {
                let idx = channel_member_by_game_account(ch.value(), target_ga)
                    .or_else(|| channel_member_by_account(ch.value(), account_id));
                if let Some(idx) = idx {
                    ch.member[idx].attribute = assignment.attribute.clone();
                }
            }
            let note = MemberAttributeChangedNotification {
                channel_id: req.channel_id,
                assignment: Some(assignment),
                ..Default::default()
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(channel_broadcast(
                state,
                &session.id,
                key,
                method_id::channel_listener::ON_MEMBER_ATTRIBUTE_CHANGED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::channel::ASSIGN_ROLE | method_id::channel::UNASSIGN_ROLE => {
            let (channel_id, assignment) = if method_id == method_id::channel::ASSIGN_ROLE {
                let req = if let Some(b) = body {
                    AssignRoleRequest::decode(b)?
                } else {
                    AssignRoleRequest::default()
                };
                (req.channel_id, req.assignment)
            } else {
                let req = if let Some(b) = body {
                    UnassignRoleRequest::decode(b)?
                } else {
                    UnassignRoleRequest::default()
                };
                (req.channel_id, req.assignment)
            };
            let Some(key) = channel_id_key(&channel_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let assignment = assignment.unwrap_or_default();
            let target_ga = assignment
                .member_game_account
                .as_ref()
                .and_then(|g| g.id.map(|id| id as u32));
            if let Some(mut ch) = state.channels.get_mut(&key) {
                let idx = channel_member_by_game_account(ch.value(), target_ga)
                    .or_else(|| channel_member_by_account(ch.value(), account_id));
                if let Some(idx) = idx {
                    if method_id == method_id::channel::ASSIGN_ROLE {
                        for r in &assignment.role {
                            if !ch.member[idx].role.contains(r) {
                                ch.member[idx].role.push(*r);
                            }
                        }
                    } else {
                        ch.member[idx].role.retain(|r| !assignment.role.contains(r));
                    }
                }
            }
            let note = MemberRoleChangedNotification {
                channel_id,
                assignment: vec![assignment],
                ..Default::default()
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(channel_broadcast(
                state,
                &session.id,
                key,
                method_id::channel_listener::ON_MEMBER_ROLE_CHANGED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::channel::SEND_INVITATION => {
            let req = if let Some(b) = body {
                SendInvitationRequestV3::decode(b)?
            } else {
                SendInvitationRequestV3::default()
            };
            let opts = req.options.unwrap_or_default();
            let Some(key) = channel_id_key(&opts.channel_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let Some(game_account_id) = opts.target_game_account.as_ref().and_then(|g| g.id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let target_account: Option<i64> =
                sqlx::query_scalar("SELECT account_id FROM game_accounts WHERE id = $1")
                    .bind(game_account_id as i64)
                    .fetch_optional(&state.db)
                    .await?;
            let Some(target_account) = target_account.map(|id| id as u64) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let Some(ch) = state.channels.get(&key) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let channel_desc = channel_description_from(ch.value());
            drop(ch);
            let id = state
                .next_channel_invitation_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let invitation = ChannelInvitation {
                id: Some(id),
                inviter: Some(channel_member_description(
                    account_id,
                    session.battle_tag.as_deref(),
                )),
                invitee: Some(channel_member_description(target_account, None)),
                channel: Some(channel_desc),
                slot: opts.slot,
                creation_time: Some(now_secs()),
                expiration_time: None,
            };
            state.channel_invitations.insert(
                id,
                ChannelInvitationRecord {
                    from: account_id,
                    to: target_account,
                    invitation: invitation.clone(),
                },
            );
            let channel_note = InvitationAddedNotification {
                channel_id: opts.channel_id,
                invitation: Some(invitation.clone()),
                ..Default::default()
            };
            let target_note = ReceivedInvitationAddedNotificationV3 {
                invitation: Some(invitation),
                ..Default::default()
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(channel_broadcast(
                state,
                &session.id,
                key,
                method_id::channel_listener::ON_INVITATION_ADDED,
                &channel_note,
            )?);
            frames.extend(channel_membership_notify(
                state,
                &session.id,
                target_account,
                method_id::channel_membership_listener::ON_RECEIVED_INVITATION_ADDED,
                &target_note,
            )?);
            Ok(frames)
        }
        method_id::channel::ACCEPT_INVITATION
        | method_id::channel::DECLINE_INVITATION
        | method_id::channel::REVOKE_INVITATION => {
            let (channel_id, inv_id) = match method_id {
                method_id::channel::ACCEPT_INVITATION => {
                    let req = if let Some(b) = body {
                        AcceptInvitationRequestV3::decode(b)?
                    } else {
                        AcceptInvitationRequestV3::default()
                    };
                    (req.channel_id, req.invitation_id.unwrap_or(0))
                }
                method_id::channel::DECLINE_INVITATION => {
                    let req = if let Some(b) = body {
                        DeclineInvitationRequestV2::decode(b)?
                    } else {
                        DeclineInvitationRequestV2::default()
                    };
                    (req.channel_id, req.invitation_id.unwrap_or(0))
                }
                _ => {
                    let req = if let Some(b) = body {
                        RevokeInvitationRequestV3::decode(b)?
                    } else {
                        RevokeInvitationRequestV3::default()
                    };
                    (req.channel_id, req.invitation_id.unwrap_or(0))
                }
            };
            let Some(rec) = state
                .channel_invitations
                .get(&inv_id)
                .map(|r| r.value().clone())
            else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let authorized = match method_id {
                method_id::channel::ACCEPT_INVITATION | method_id::channel::DECLINE_INVITATION => {
                    rec.to == account_id
                }
                _ => rec.from == account_id,
            };
            if !authorized {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            state.channel_invitations.remove(&inv_id);
            let key = rec
                .invitation
                .channel
                .as_ref()
                .and_then(|d| d.id.as_ref())
                .and_then(|i| i.id);
            let reason = match method_id {
                method_id::channel::ACCEPT_INVITATION => 0,
                method_id::channel::DECLINE_INVITATION => 1,
                _ => 2,
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if method_id == method_id::channel::ACCEPT_INVITATION
                && let Some(key) = key
            {
                let mut added = None;
                if let Some(mut ch) = state.channels.get_mut(&key)
                    && channel_member_by_account(ch.value(), rec.to).is_none()
                {
                    let member = Member {
                        battle_tag: rec
                            .invitation
                            .invitee
                            .as_ref()
                            .and_then(|i| i.battle_tag.clone()),
                        account_id: Some(rec.to),
                        ..Default::default()
                    };
                    ch.member.push(member.clone());
                    added = Some(member);
                }
                if let Some(member) = added {
                    let note = MemberAddedNotification {
                        channel_id,
                        member: Some(member),
                        ..Default::default()
                    };
                    frames.extend(channel_broadcast(
                        state,
                        &session.id,
                        key,
                        method_id::channel_listener::ON_MEMBER_ADDED,
                        &note,
                    )?);
                }
            }
            if let Some(key) = key {
                let note = InvitationRemovedNotification {
                    channel_id,
                    invitation_id: Some(inv_id),
                    reason: Some(reason),
                    ..Default::default()
                };
                frames.extend(channel_broadcast(
                    state,
                    &session.id,
                    key,
                    method_id::channel_listener::ON_INVITATION_REMOVED,
                    &note,
                )?);
            }
            let target_note = ReceivedInvitationRemovedNotificationV3 {
                invitation_id: Some(inv_id),
                reason: Some(reason),
                ..Default::default()
            };
            frames.extend(channel_membership_notify(
                state,
                &session.id,
                rec.to,
                method_id::channel_membership_listener::ON_RECEIVED_INVITATION_REMOVED,
                &target_note,
            )?);
            Ok(frames)
        }
        method_id::channel::SEND_SUGGESTION => {
            let req = if let Some(b) = body {
                SendSuggestionRequest::decode(b)?
            } else {
                SendSuggestionRequest::default()
            };
            let opts = req.options.unwrap_or_default();
            let Some(key) = channel_id_key(&opts.channel_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let target_account = if let Some(ga_id) =
                opts.target_game_account.as_ref().and_then(|g| g.id)
            {
                sqlx::query_scalar::<_, i64>("SELECT account_id FROM game_accounts WHERE id = $1")
                    .bind(ga_id as i64)
                    .fetch_optional(&state.db)
                    .await?
                    .map(|id| id as u64)
            } else {
                None
            };
            let suggestion = Suggestion {
                channel_id: opts.channel_id,
                suggester: Some(channel_member_description(
                    account_id,
                    session.battle_tag.as_deref(),
                )),
                suggestee: target_account.map(|a| channel_member_description(a, None)),
                creation_time: Some(now_secs()),
            };
            let note = SuggestionAddedNotification {
                suggestion: Some(suggestion),
                ..Default::default()
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(channel_broadcast(
                state,
                &session.id,
                key,
                method_id::channel_listener::ON_SUGGESTION_ADDED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::channel::FIND_CHANNEL => Ok(vec![serialize_frame(&resp_header, None)?]),
        method_id::channel::GET_JOIN_VOICE_TOKEN => {
            let resp = GetJoinVoiceTokenResponse::default();
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        _ => {
            info!(
                session_id = %session.id,
                method_id, "unknown channel method"
            );
            Ok(Vec::new())
        }
    }
}

/// ChannelMembershipService v2 dispatch (`0x7E525E99`, G6).
async fn handle_channel_membership_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "ChannelMembership request before authentication");
        return Ok(Vec::new());
    };
    let _ = body;
    match method_id {
        method_id::channel_membership::SUBSCRIBE => {
            state
                .channel_membership_subscriptions
                .insert(session.id.clone(), ());
            let resp = SubscribeResponseV8 {
                state: Some(channel_membership_state(state, account_id)),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::channel_membership::GET_STATE => {
            let _req = if let Some(b) = body {
                GetStateRequestV4::decode(b)?
            } else {
                GetStateRequestV4::default()
            };
            let resp = GetStateResponseV4 {
                state: Some(channel_membership_state(state, account_id)),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::channel_membership::UNSUBSCRIBE => {
            state.channel_membership_subscriptions.remove(&session.id);
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        _ => {
            info!(
                session_id = %session.id,
                method_id, "unknown channel_membership method"
            );
            Ok(Vec::new())
        }
    }
}

// --- ClubMembership v1 (all client generations) ---

fn club_membership_listener_frame(
    method: u32,
    body: &impl prost::Message,
) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::CLUB_MEMBERSHIP_LISTENER_V1),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

fn club_membership_notify(
    state: &BgsState,
    caller_session_id: &str,
    target_account: u64,
    method: u32,
    body: &impl prost::Message,
) -> anyhow::Result<Vec<Bytes>> {
    let mut frames = Vec::new();
    let Some(session_id) = state
        .active_accounts
        .get(&target_account)
        .map(|r| r.value().clone())
    else {
        return Ok(frames);
    };
    if !state
        .club_membership_subscriptions
        .contains_key(session_id.as_str())
    {
        return Ok(frames);
    }
    let frame = club_membership_listener_frame(method, body)?;
    if session_id == caller_session_id {
        frames.push(frame);
    } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
        let _ = tx.send(frame);
    }
    Ok(frames)
}

fn club_membership_state(
    state: &BgsState,
    account_id: u64,
    options: Option<&ClubMembershipGetStateOptions>,
) -> ClubMembershipState {
    let filters = options.map(|o| o.filter.as_slice()).unwrap_or(&[]);
    let type_matches = |club_type: Option<&tavern_bgs::UniqueClubType>| -> bool {
        filters.is_empty()
            || filters.iter().any(|f| match f.r#type.as_ref() {
                Some(want) => club_type == Some(want),
                None => true,
            })
    };
    let mut description: Vec<ClubMembershipDescription> = state
        .clubs
        .iter()
        .filter(|e| {
            state
                .club_members
                .get(e.key())
                .is_some_and(|m| m.value().contains(&account_id))
                && type_matches(e.value().r#type.as_ref())
        })
        .map(|e| ClubMembershipDescription {
            member_id: Some(MemberId {
                account_id: Some(account_id),
                ..Default::default()
            }),
            club: Some(e.value().clone()),
        })
        .collect();
    description.sort_by_key(|d| d.club.as_ref().and_then(|c| c.id));
    let mut invitation: Vec<ClubInvitation> = state
        .club_invitations
        .iter()
        .filter(|e| e.value().0 == account_id)
        .filter(|e| type_matches(e.value().1.club.as_ref().and_then(|c| c.r#type.as_ref())))
        .map(|e| e.value().1.clone())
        .collect();
    invitation.sort_by_key(|i| i.id);
    ClubMembershipState {
        description,
        invitation,
        setting: state
            .club_shared_settings
            .get(&account_id)
            .map(|p| ClubSharedSettings {
                club_position: Some(p.value().clone()),
            }),
        mention_view: state
            .club_mention_view
            .get(&account_id)
            .map(|t| ViewMarker {
                last_read_time: Some(*t.value()),
                last_message_time: None,
            }),
    }
}

/// ClubMembershipService dispatch (`0x94B94786`, G0-G6).
///
/// In-memory club membership state: clubs/members/invitations seeded in
/// state, per-account shared settings and mention view markers, and
/// per-account stream mentions. ClubMembershipListener notifications are
/// delivered to subscribed sessions of the acting account.
async fn handle_club_membership_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "ClubMembership request before authentication");
        return Ok(Vec::new());
    };
    match method_id {
        method_id::club_membership::SUBSCRIBE => {
            state
                .club_membership_subscriptions
                .insert(session.id.clone(), ());
            let resp = SubscribeResponseV6 {
                state: Some(club_membership_state(state, account_id, None)),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club_membership::UNSUBSCRIBE => {
            state.club_membership_subscriptions.remove(&session.id);
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::club_membership::GET_STATE => {
            let req = if let Some(b) = body {
                GetStateRequestV3::decode(b)?
            } else {
                GetStateRequestV3::default()
            };
            let resp = GetStateResponseV3 {
                state: Some(club_membership_state(
                    state,
                    account_id,
                    req.options.as_ref(),
                )),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club_membership::UPDATE_CLUB_SHARED_SETTINGS => {
            let req = if let Some(b) = body {
                UpdateClubSharedSettingsRequest::decode(b)?
            } else {
                UpdateClubSharedSettingsRequest::default()
            };
            let opts = req.options.unwrap_or_default();
            let position = opts.club_position.clone().unwrap_or_default();
            state
                .club_shared_settings
                .insert(account_id, position.clone());
            let note = SharedSettingsChangedNotification {
                agent_id: Some(account_id),
                assignment: Some(ClubSharedSettingsAssignment {
                    club_position: Some(position),
                }),
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(club_membership_notify(
                state,
                &session.id,
                account_id,
                method_id::club_membership_listener::ON_SHARED_SETTINGS_CHANGED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club_membership::GET_STREAM_MENTIONS => {
            let req = if let Some(b) = body {
                GetStreamMentionsRequest::decode(b)?
            } else {
                GetStreamMentionsRequest::default()
            };
            let options = req.options.unwrap_or_default();
            let mut mentions: Vec<StreamMention> = state
                .club_stream_mentions
                .get(&account_id)
                .map(|m| m.value().clone())
                .unwrap_or_default();
            if let Some(from) = options.fetch_from {
                mentions
                    .retain(|m| m.mention_id.as_ref().and_then(|id| id.epoch).unwrap_or(0) >= from);
            }
            if let Some(until) = options.fetch_until {
                mentions.retain(|m| {
                    m.mention_id.as_ref().and_then(|id| id.epoch).unwrap_or(0) <= until
                });
            }
            mentions.sort_by_key(|m| {
                let id = m.mention_id.as_ref();
                (
                    id.and_then(|i| i.epoch).unwrap_or(0),
                    id.and_then(|i| i.position).unwrap_or(0),
                )
            });
            if options.order.unwrap_or(0) != EventOrder::EventAscending as i32 {
                mentions.reverse();
            }
            if let Some(max) = options.max_events {
                mentions.truncate(max as usize);
            }
            let resp = GetStreamMentionsResponse {
                mention: mentions,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club_membership::REMOVE_STREAM_MENTIONS => {
            let req = if let Some(b) = body {
                RemoveStreamMentionsRequest::decode(b)?
            } else {
                RemoveStreamMentionsRequest::default()
            };
            let mut removed = Vec::new();
            if let Some(mut entry) = state.club_stream_mentions.get_mut(&account_id) {
                entry.retain(|mention| {
                    let matches = req
                        .mention_id
                        .iter()
                        .any(|id| mention.mention_id.as_ref() == Some(id));
                    if matches {
                        removed.push(mention.mention_id);
                    }
                    !matches
                });
            }
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            for mention_id in removed {
                let note = StreamMentionRemovedNotification {
                    mention_id,
                    agent_id: Some(account_id),
                };
                frames.extend(club_membership_notify(
                    state,
                    &session.id,
                    account_id,
                    method_id::club_membership_listener::ON_STREAM_MENTION_REMOVED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::club_membership::ADVANCE_STREAM_MENTION_VIEW_TIME => {
            let _req = if let Some(b) = body {
                AdvanceStreamMentionViewTimeRequest::decode(b)?
            } else {
                AdvanceStreamMentionViewTimeRequest::default()
            };
            let view_time = now_micros();
            state.club_mention_view.insert(account_id, view_time);
            let note = StreamMentionAdvanceViewTimeNotification {
                view_time: Some(view_time),
                agent_id: Some(account_id),
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(club_membership_notify(
                state,
                &session.id,
                account_id,
                method_id::club_membership_listener::ON_STREAM_MENTION_ADVANCE_VIEW_TIME,
                &note,
            )?);
            Ok(frames)
        }
        _ => {
            info!(
                session_id = %session.id,
                method_id, "unknown club_membership method"
            );
            Ok(Vec::new())
        }
    }
}

// --- ClubService v1 / ClubListener v1 (binary-only, PLAN §E7) ---

/// ClubListener v1 push frame (`0x80909D73`, S→C).
fn club_listener_frame(method: u32, body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::CLUB_LISTENER_V1),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

/// Deliver a ClubListener notification to every session subscribed to
/// the club (ClubService Subscribe). The acting session receives frames
/// in the returned vector so TCP transports work too.
fn club_notify(
    state: &BgsState,
    caller_session_id: &str,
    club_id: u64,
    method: u32,
    body: &impl prost::Message,
) -> anyhow::Result<Vec<Bytes>> {
    let mut frames = Vec::new();
    let frame = club_listener_frame(method, body)?;
    for entry in state.club_subscriptions.iter() {
        if !entry.value().contains(&club_id) {
            continue;
        }
        let session_id = entry.key().clone();
        if session_id == caller_session_id {
            frames.push(frame.clone());
        } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
            let _ = tx.send(frame.clone());
        }
    }
    Ok(frames)
}

fn club_member_id(account_id: u64) -> MemberId {
    MemberId {
        account_id_deprecated: None,
        unique_id: Some(account_id),
        account_id: Some(account_id),
    }
}

fn club_member_description(account_id: u64) -> MemberDescription {
    MemberDescription {
        id: Some(club_member_id(account_id)),
        battle_tag: None,
    }
}

fn club_member_view(state: &BgsState, club_id: u64, account_id: u64) -> MemberV2 {
    let role = state
        .club_member_roles
        .get(&(club_id, account_id))
        .map(|r| r.value().clone())
        .unwrap_or_default();
    let st = state
        .club_member_states
        .get(&(club_id, account_id))
        .map(|r| r.value().clone())
        .unwrap_or_default();
    MemberV2 {
        id: Some(club_member_id(account_id)),
        battle_tag: None,
        role,
        attribute: st.attribute,
        join_time: None,
        presence_level: st.presence_level,
        moderator_mute: st.moderator_mute,
        whisper_level: st.whisper_level,
        note: st.note,
        active: Some(true),
        voice: None,
    }
}

fn club_full_view(state: &BgsState, club_id: u64) -> Option<Club> {
    let desc = state.clubs.get(&club_id)?;
    let d = desc.value();
    Some(Club {
        id: d.id,
        r#type: d.r#type.clone(),
        attribute: Vec::new(),
        name: d.name.clone(),
        description: d.description.clone(),
        broadcast: None,
        avatar: d.avatar,
        privacy_level: d.privacy_level,
        visibility_level: d.visibility_level,
        member_count: d.member_count,
        creation_time: d.creation_time,
        stream_position: None,
        role_set: None,
        leader: d.leader.clone(),
        short_name: None,
        search_attribute: Vec::new(),
        tag: d.tag.clone(),
        locale: d.locale.clone(),
        timezone: d.timezone.clone(),
    })
}

fn refresh_club_member_count(state: &BgsState, club_id: u64) {
    let count = state
        .club_members
        .get(&club_id)
        .map(|m| m.value().len() as u32)
        .unwrap_or(0);
    if let Some(mut desc) = state.clubs.get_mut(&club_id) {
        desc.member_count = Some(count);
    }
}

fn club_add_member(state: &BgsState, club_id: u64, account_id: u64) -> bool {
    let mut entry = state.club_members.entry(club_id).or_default();
    if entry.contains(&account_id) {
        return false;
    }
    entry.push(account_id);
    drop(entry);
    refresh_club_member_count(state, club_id);
    true
}

fn club_remove_member(state: &BgsState, club_id: u64, account_id: u64) -> bool {
    let mut removed = false;
    if let Some(mut members) = state.club_members.get_mut(&club_id) {
        let before = members.len();
        members.retain(|id| *id != account_id);
        removed = members.len() != before;
    }
    if removed {
        refresh_club_member_count(state, club_id);
    }
    removed
}

fn account_from_member_id(id: &Option<MemberId>) -> u64 {
    let Some(id) = id else { return 0 };
    id.account_id
        .filter(|v| *v != 0)
        .or(id.unique_id)
        .unwrap_or(0)
}

/// ClubService v1 dispatch (`0xE273DE0E`, binary-only; PLAN §E7).
///
/// Implements the 53 REA-proven method bindings (50 from bna 2.50.6
/// Windows plus GetMember/GetSuggestion/GetStream from the macOS 2.50.6
/// `battle.net-core` RTTI). Three unproven bindings (AddMember,
/// GetInvitation, SetMessagePinned) are intentionally left unimplemented.
async fn handle_club_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "ClubService request before authentication");
        return Ok(Vec::new());
    };
    let agent = Some(club_member_id(account_id));
    match method_id {
        method_id::club::CREATE => {
            let req = if let Some(b) = body {
                CreateRequest::decode(b)?
            } else {
                CreateRequest::default()
            };
            let opts = req.options.unwrap_or_default();
            let id = state
                .next_club_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let now = now_secs();
            let desc = ClubDescription {
                id: Some(id),
                r#type: opts.r#type,
                name: opts.name,
                description: opts.description,
                avatar: opts.avatar,
                privacy_level: opts.privacy_level,
                visibility_level: opts.visibility_level,
                member_count: Some(1),
                leader: vec![club_member_description(account_id)],
                creation_time: Some(now),
                timezone: opts.timezone,
                locale: opts.locale,
                tag: Vec::new(),
                modified_time_us: None,
            };
            state.clubs.insert(id, desc.clone());
            club_add_member(state, id, account_id);
            state
                .club_invitations
                .retain(|_, (_, inv)| inv.club.as_ref().and_then(|c| c.id) != Some(id));
            let details = Club {
                id: Some(id),
                r#type: desc.r#type.clone(),
                attribute: opts.attribute,
                name: desc.name.clone(),
                description: desc.description.clone(),
                broadcast: None,
                avatar: desc.avatar,
                privacy_level: desc.privacy_level,
                visibility_level: desc.visibility_level,
                member_count: Some(1),
                creation_time: Some(now),
                stream_position: None,
                role_set: None,
                leader: desc.leader.clone(),
                short_name: opts.short_name,
                search_attribute: opts.search_attribute,
                tag: desc.tag.clone(),
                locale: desc.locale.clone(),
                timezone: desc.timezone.clone(),
            };
            state.club_details.insert(id, details);
            if let Some(stream_opts) = opts.stream {
                let sid = state
                    .next_club_stream_id
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let stream = Stream {
                    club_id: Some(id),
                    id: Some(sid),
                    attribute: stream_opts.attribute,
                    name: stream_opts.name,
                    subject: stream_opts.subject,
                    access: stream_opts.access,
                    voice_level: stream_opts.voice_level,
                    creation_time: Some(now),
                };
                state
                    .club_streams
                    .entry(id)
                    .or_default()
                    .insert(sid, stream);
            }
            let resp = CreateResponse { club_id: Some(id) };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::DESTROY => {
            let req = if let Some(b) = body {
                DestroyRequest::decode(b)?
            } else {
                DestroyRequest::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            state.clubs.remove(&club_id);
            state.club_details.remove(&club_id);
            state.club_members.remove(&club_id);
            state.club_streams.remove(&club_id);
            state.club_stream_messages.retain(|(c, _), _| *c != club_id);
            state.club_bans.remove(&club_id);
            state.club_tickets.remove(&club_id);
            state.club_suggestions.remove(&club_id);
            state.club_settings.remove(&club_id);
            state
                .club_invitations
                .retain(|_, (_, inv)| inv.club.as_ref().and_then(|c| c.id) != Some(club_id));
            state.club_member_roles.retain(|(c, _), _| *c != club_id);
            state.club_member_states.retain(|(c, _), _| *c != club_id);
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::club::GET_DESCRIPTION => {
            let req = if let Some(b) = body {
                GetDescriptionRequest::decode(b)?
            } else {
                GetDescriptionRequest::default()
            };
            let club = req
                .club_id
                .and_then(|id| state.clubs.get(&id).map(|e| e.value().clone()));
            let resp = GetDescriptionResponse { club };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::GET_CLUB_TYPE => {
            let req = if let Some(b) = body {
                GetClubTypeRequest::decode(b)?
            } else {
                GetClubTypeRequest::default()
            };
            let resp = GetClubTypeResponse {
                r#type: req.r#type,
                ..Default::default()
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::UPDATE_CLUB_STATE => {
            let req = if let Some(b) = body {
                UpdateClubStateRequest::decode(b)?
            } else {
                UpdateClubStateRequest::default()
            };
            let opts = req.options.unwrap_or_default();
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let mut assignment = ClubStateAssignment {
                club_id: Some(club_id),
                attribute: opts.attribute.clone(),
                name: opts.name.clone(),
                description: opts.description.clone(),
                broadcast: opts.broadcast.as_ref().map(|b| Broadcast {
                    content: b.content.clone(),
                    creator: Some(club_member_description(account_id)),
                    creation_time: Some(now_secs()),
                }),
                avatar: opts.avatar,
                privacy_level: opts.privacy_level,
                stream_position: opts.stream_position.clone(),
                short_name: opts.short_name.clone(),
                visibility_level: opts.visibility_level,
                locale: opts.locale.clone(),
                timezone: opts.timezone.clone(),
                tag: Vec::new(),
                search_attribute: opts.search_attribute.clone(),
                tag_cleared: None,
            };
            if let Some(mut desc) = state.clubs.get_mut(&club_id) {
                if let Some(v) = opts.name {
                    desc.name = Some(v);
                }
                if let Some(v) = opts.description {
                    desc.description = Some(v);
                }
                if let Some(v) = opts.avatar {
                    desc.avatar = Some(v);
                }
                if let Some(v) = opts.privacy_level {
                    desc.privacy_level = Some(v);
                }
                if let Some(v) = opts.visibility_level {
                    desc.visibility_level = Some(v);
                }
                if let Some(v) = opts.locale {
                    desc.locale = Some(v);
                }
                if let Some(v) = opts.timezone {
                    desc.timezone = Some(v);
                }
                assignment.tag = desc.tag.clone();
            }
            let note = StateChangedNotificationV2 {
                agent_id: agent,
                club_id: Some(club_id),
                assignment: Some(assignment),
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_STATE_CHANGED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club::UPDATE_CLUB_SETTINGS => {
            let req = if let Some(b) = body {
                UpdateClubSettingsRequest::decode(b)?
            } else {
                UpdateClubSettingsRequest::default()
            };
            let opts = req.options.unwrap_or_default();
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if let Some(settings) = opts.settings.clone() {
                state.club_settings.insert(club_id, settings);
            }
            let note = SettingsChangedNotificationV2 {
                agent_id: agent,
                club_id: Some(club_id),
                assignment: Some(ClubSettingsAssignment {
                    stream: opts.stream,
                    settings: opts.settings,
                }),
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_SETTINGS_CHANGED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club::SUBSCRIBE => {
            let req = if let Some(b) = body {
                SubscribeRequestV8::decode(b)?
            } else {
                SubscribeRequestV8::default()
            };
            let club_id = req.club_id.unwrap_or(0);
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if club_id != 0 && state.clubs.contains_key(&club_id) {
                let mut sub = state
                    .club_subscriptions
                    .entry(session.id.clone())
                    .or_default();
                if !sub.contains(&club_id) {
                    sub.push(club_id);
                }
                drop(sub);
                let note = SubscribeNotificationV2 {
                    agent_id: agent,
                    club_id: Some(club_id),
                    club: club_full_view(state, club_id),
                    view: Some(ClubView {
                        club_id: Some(club_id),
                        marker: None,
                    }),
                    settings: state.club_settings.get(&club_id).map(|e| e.value().clone()),
                    member: state
                        .club_members
                        .get(&club_id)
                        .filter(|m| m.value().contains(&account_id))
                        .map(|_| club_member_view(state, club_id, account_id)),
                };
                frames.extend(club_notify(
                    state,
                    &session.id,
                    club_id,
                    method_id::club_listener::ON_SUBSCRIBE,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::club::UNSUBSCRIBE => {
            let req = if let Some(b) = body {
                UnsubscribeRequestV8::decode(b)?
            } else {
                UnsubscribeRequestV8::default()
            };
            if let Some(club_id) = req.club_id
                && let Some(mut subs) = state.club_subscriptions.get_mut(&session.id)
            {
                subs.retain(|id| *id != club_id);
            }
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::club::JOIN => {
            let req = if let Some(b) = body {
                JoinRequestV2::decode(b)?
            } else {
                JoinRequestV2::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if state.clubs.contains_key(&club_id) && club_add_member(state, club_id, account_id) {
                let note = MemberAddedNotificationV2 {
                    agent_id: agent,
                    club_id: Some(club_id),
                    member: vec![club_member_view(state, club_id, account_id)],
                };
                frames.extend(club_notify(
                    state,
                    &session.id,
                    club_id,
                    method_id::club_listener::ON_MEMBER_ADDED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::club::LEAVE => {
            let req = if let Some(b) = body {
                LeaveRequestV2::decode(b)?
            } else {
                LeaveRequestV2::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if club_remove_member(state, club_id, account_id) {
                let note = MemberRemovedNotificationV2 {
                    agent_id: agent,
                    club_id: Some(club_id),
                    member: vec![MemberRemovedAssignment {
                        id: Some(club_member_id(account_id)),
                        reason: Some(ClubRemovedReason::MemberLeft as i32),
                    }],
                };
                frames.extend(club_notify(
                    state,
                    &session.id,
                    club_id,
                    method_id::club_listener::ON_MEMBER_REMOVED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::club::KICK => {
            let req = if let Some(b) = body {
                KickRequestV2::decode(b)?
            } else {
                KickRequestV2::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let target = account_from_member_id(&req.target_id);
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if target != 0 && club_remove_member(state, club_id, target) {
                let note = MemberRemovedNotificationV2 {
                    agent_id: agent,
                    club_id: Some(club_id),
                    member: vec![MemberRemovedAssignment {
                        id: Some(club_member_id(target)),
                        reason: Some(ClubRemovedReason::MemberKicked as i32),
                    }],
                };
                frames.extend(club_notify(
                    state,
                    &session.id,
                    club_id,
                    method_id::club_listener::ON_MEMBER_REMOVED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::club::GET_MEMBERS => {
            let req = if let Some(b) = body {
                GetMembersRequest::decode(b)?
            } else {
                GetMembersRequest::default()
            };
            let mut member = Vec::new();
            if let Some(club_id) = req.club_id {
                if let Some(ids) = state.club_members.get(&club_id) {
                    for id in ids.value() {
                        member.push(club_member_view(state, club_id, *id));
                    }
                }
                member.sort_by_key(|m| {
                    m.id.as_ref()
                        .and_then(|id| id.account_id.or(id.unique_id))
                        .unwrap_or(0)
                });
            }
            let resp = GetMembersResponse {
                member,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::UPDATE_MEMBER_STATE => {
            let req = if let Some(b) = body {
                UpdateMemberStateRequest::decode(b)?
            } else {
                UpdateMemberStateRequest::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let target = account_from_member_id(&req.member_id).max(account_id);
            let opts = req.options.unwrap_or_default();
            let state_assignment = MemberStateAssignment {
                member_id: Some(club_member_id(target)),
                attribute: opts.attribute,
                presence_level: opts.presence_level,
                moderator_mute: opts.moderator_mute,
                whisper_level: opts.whisper_level,
                note: opts.note,
            };
            state
                .club_member_states
                .insert((club_id, target), state_assignment.clone());
            let note = MemberStateChangedNotificationV2 {
                agent_id: agent,
                club_id: Some(club_id),
                assignment: vec![state_assignment],
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_MEMBER_STATE_CHANGED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club::UPDATE_SUBSCRIBER_STATE => {
            let req = if let Some(b) = body {
                UpdateSubscriberStateRequest::decode(b)?
            } else {
                UpdateSubscriberStateRequest::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let opts = req.options.unwrap_or_default();
            let voice = opts.voice.map(|v| MemberVoiceState {
                id: Some(session.id.clone()),
                stream_id: v.stream_id,
                joined: v.joined,
                microphone: v.microphone,
                active: v.active,
            });
            let note = SubscriberStateChangedNotificationV2 {
                agent_id: agent,
                club_id: Some(club_id),
                assignment: vec![SubscriberStateAssignment {
                    member_id: Some(club_member_id(account_id)),
                    active: Some(true),
                    voice,
                }],
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_SUBSCRIBER_STATE_CHANGED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club::ASSIGN_ROLE | method_id::club::UNASSIGN_ROLE => {
            let assign = method_id == method_id::club::ASSIGN_ROLE;
            let (club_id, options) = if assign {
                let req = if let Some(b) = body {
                    AssignRoleRequestV2::decode(b)?
                } else {
                    AssignRoleRequestV2::default()
                };
                (req.club_id, req.options.unwrap_or_default())
            } else {
                let req = if let Some(b) = body {
                    UnassignRoleRequestV2::decode(b)?
                } else {
                    UnassignRoleRequestV2::default()
                };
                (req.club_id, req.options.unwrap_or_default())
            };
            let Some(club_id) = club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let target = account_from_member_id(&options.member_id);
            if target != 0 {
                let mut entry = state
                    .club_member_roles
                    .entry((club_id, target))
                    .or_default();
                if assign {
                    for r in &options.role {
                        if !entry.contains(r) {
                            entry.push(*r);
                        }
                    }
                } else {
                    entry.retain(|r| !options.role.contains(r));
                }
                drop(entry);
            }
            let note = MemberRoleChangedNotificationV2 {
                agent_id: agent,
                club_id: Some(club_id),
                assignment: vec![RoleAssignmentV2 {
                    member_id: Some(club_member_id(target)),
                    role: options.role,
                }],
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_MEMBER_ROLE_CHANGED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club::SEND_INVITATION => {
            let req = if let Some(b) = body {
                SendInvitationRequestV4::decode(b)?
            } else {
                SendInvitationRequestV4::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let opts = req.options.unwrap_or_default();
            let target = account_from_member_id(&opts.target_id);
            let Some(desc) = state.clubs.get(&club_id).map(|e| e.value().clone()) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if target == 0 {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            let id = state
                .next_club_invitation_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let invitation = ClubInvitation {
                id: Some(id),
                inviter: Some(club_member_description(account_id)),
                invitee: Some(club_member_description(target)),
                club: Some(desc),
                slot: opts.slot,
                attribute: opts.attribute,
                creation_time: Some(now_secs()),
                expiration_time: None,
                suggester: None,
            };
            state
                .club_invitations
                .insert(id, (target, invitation.clone()));
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            let note = InvitationAddedNotificationV2 {
                agent_id: agent,
                club_id: Some(club_id),
                invitation: Some(invitation.clone()),
            };
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_INVITATION_ADDED,
                &note,
            )?);
            let membership_note = ReceivedInvitationAddedNotification {
                agent_id: Some(club_member_id(target)),
                invitation: Some(invitation),
            };
            frames.extend(club_membership_notify(
                state,
                &session.id,
                target,
                method_id::club_membership_listener::ON_RECEIVED_INVITATION_ADDED,
                &membership_note,
            )?);
            Ok(frames)
        }
        method_id::club::ACCEPT_INVITATION
        | method_id::club::DECLINE_INVITATION
        | method_id::club::REVOKE_INVITATION => {
            let (club_id, inv_id) = match method_id {
                method_id::club::ACCEPT_INVITATION => {
                    let req = if let Some(b) = body {
                        AcceptInvitationRequestV4::decode(b)?
                    } else {
                        AcceptInvitationRequestV4::default()
                    };
                    (req.club_id, req.invitation_id.unwrap_or(0))
                }
                method_id::club::DECLINE_INVITATION => {
                    let req = if let Some(b) = body {
                        DeclineInvitationRequestV3::decode(b)?
                    } else {
                        DeclineInvitationRequestV3::default()
                    };
                    (req.club_id, req.invitation_id.unwrap_or(0))
                }
                _ => {
                    let req = if let Some(b) = body {
                        RevokeInvitationRequestV4::decode(b)?
                    } else {
                        RevokeInvitationRequestV4::default()
                    };
                    (req.club_id, req.invitation_id.unwrap_or(0))
                }
            };
            let Some((target, invitation)) = state
                .club_invitations
                .get(&inv_id)
                .map(|e| e.value().clone())
            else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let invitation_club = invitation
                .club
                .as_ref()
                .and_then(|c| c.id)
                .or(club_id)
                .unwrap_or(0);
            let invitee_ok =
                method_id == method_id::club::REVOKE_INVITATION || target == account_id;
            if method_id == method_id::club::REVOKE_INVITATION
                && club_id.is_some_and(|cid| cid != 0 && cid != invitation_club)
            {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            if !invitee_ok {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            state.club_invitations.remove(&inv_id);
            let reason = match method_id {
                method_id::club::ACCEPT_INVITATION => InvitationRemovedReason::Accepted as i32,
                method_id::club::DECLINE_INVITATION => InvitationRemovedReason::Declined as i32,
                _ => InvitationRemovedReason::Revoked as i32,
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if method_id == method_id::club::ACCEPT_INVITATION {
                club_add_member(state, invitation_club, target);
                let note = MemberAddedNotificationV2 {
                    agent_id: agent,
                    club_id: Some(invitation_club),
                    member: vec![club_member_view(state, invitation_club, target)],
                };
                frames.extend(club_notify(
                    state,
                    &session.id,
                    invitation_club,
                    method_id::club_listener::ON_MEMBER_ADDED,
                    &note,
                )?);
            }
            let note = InvitationRemovedNotificationV2 {
                agent_id: agent,
                club_id: Some(invitation_club),
                invitation_id: Some(inv_id),
                reason: Some(reason),
            };
            frames.extend(club_notify(
                state,
                &session.id,
                invitation_club,
                method_id::club_listener::ON_INVITATION_REMOVED,
                &note,
            )?);
            let membership_note = ReceivedInvitationRemovedNotification {
                agent_id: Some(club_member_id(target)),
                invitation_id: Some(inv_id),
                reason: Some(reason),
            };
            frames.extend(club_membership_notify(
                state,
                &session.id,
                target,
                method_id::club_membership_listener::ON_RECEIVED_INVITATION_REMOVED,
                &membership_note,
            )?);
            Ok(frames)
        }
        method_id::club::GET_INVITATIONS => {
            let req = if let Some(b) = body {
                GetInvitationsRequest::decode(b)?
            } else {
                GetInvitationsRequest::default()
            };
            let mut invitation: Vec<ClubInvitation> = state
                .club_invitations
                .iter()
                .filter(|e| {
                    req.club_id.is_none_or(|cid| {
                        e.value().1.club.as_ref().and_then(|c| c.id).or(Some(cid)) == Some(cid)
                    })
                })
                .map(|e| e.value().1.clone())
                .collect();
            invitation.sort_by_key(|i| i.id);
            let resp = GetInvitationsResponse {
                invitation,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::SEND_SUGGESTION => {
            let req = if let Some(b) = body {
                SendSuggestionRequestV2::decode(b)?
            } else {
                SendSuggestionRequestV2::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let opts = req.options.unwrap_or_default();
            let target = account_from_member_id(&opts.target_id);
            let id = state
                .next_club_suggestion_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let suggestion = ClubSuggestion {
                id: Some(id),
                club_id: Some(club_id),
                suggester: Some(club_member_description(account_id)),
                suggestee: (target != 0).then(|| club_member_description(target)),
                slot: opts.slot,
                attribute: opts.attribute,
                creation_time: Some(now_secs()),
                expiration_time: None,
            };
            state
                .club_suggestions
                .entry(club_id)
                .or_default()
                .insert(id, suggestion.clone());
            let note = SuggestionAddedNotificationV2 {
                agent_id: agent,
                club_id: Some(club_id),
                suggestion: Some(suggestion),
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_SUGGESTION_ADDED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club::ACCEPT_SUGGESTION | method_id::club::DECLINE_SUGGESTION => {
            let accept = method_id == method_id::club::ACCEPT_SUGGESTION;
            let (club_id, suggestion_id) = if accept {
                let req = if let Some(b) = body {
                    AcceptSuggestionRequest::decode(b)?
                } else {
                    AcceptSuggestionRequest::default()
                };
                (req.club_id, req.suggestion_id.unwrap_or(0))
            } else {
                let req = if let Some(b) = body {
                    DeclineSuggestionRequest::decode(b)?
                } else {
                    DeclineSuggestionRequest::default()
                };
                (req.club_id, req.suggestion_id.unwrap_or(0))
            };
            let Some(club_id) = club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let removed = state
                .club_suggestions
                .get(&club_id)
                .and_then(|m| m.remove(&suggestion_id).map(|(_, s)| s));
            if accept && let Some(suggestion) = removed.as_ref() {
                let suggestee =
                    account_from_member_id(&suggestion.suggestee.as_ref().and_then(|s| s.id));
                if suggestee != 0 {
                    club_add_member(state, club_id, suggestee);
                }
            }
            let reason = if accept {
                SuggestionRemovedReason::Approved as i32
            } else {
                SuggestionRemovedReason::Declined as i32
            };
            let note = SuggestionRemovedNotificationV2 {
                agent_id: agent,
                club_id: Some(club_id),
                suggestion_id: Some(suggestion_id),
                reason: Some(reason),
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_SUGGESTION_REMOVED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club::GET_SUGGESTIONS => {
            let req = if let Some(b) = body {
                GetSuggestionsRequest::decode(b)?
            } else {
                GetSuggestionsRequest::default()
            };
            let mut suggestion: Vec<ClubSuggestion> = req
                .club_id
                .and_then(|cid| {
                    state
                        .club_suggestions
                        .get(&cid)
                        .map(|m| m.iter().map(|e| e.value().clone()).collect::<Vec<_>>())
                })
                .unwrap_or_default();
            suggestion.sort_by_key(|s| s.id);
            let resp = GetSuggestionsResponse {
                suggestion,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::CREATE_TICKET => {
            let req = if let Some(b) = body {
                CreateTicketRequest::decode(b)?
            } else {
                CreateTicketRequest::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let opts = req.options.unwrap_or_default();
            let num = state
                .next_club_ticket_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let ticket_id = format!("{num}");
            let ticket = ClubTicket {
                id: Some(ticket_id.clone()),
                creator: Some(club_member_description(account_id)),
                club: state.clubs.get(&club_id).map(|e| e.value().clone()),
                slot: opts.slot,
                attribute: opts.attribute,
                current_redeem_count: Some(0),
                allowed_redeem_count: opts.allowed_redeem_count,
                creation_time: Some(now_secs()),
                expiration_time: opts.expiration_time,
            };
            state
                .club_tickets
                .entry(club_id)
                .or_default()
                .insert(ticket_id, ticket.clone());
            let resp = CreateTicketResponse {
                ticket: Some(ticket),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::DESTROY_TICKET => {
            let req = if let Some(b) = body {
                DestroyTicketRequest::decode(b)?
            } else {
                DestroyTicketRequest::default()
            };
            if let (Some(club_id), Some(ticket_id)) = (req.club_id, req.ticket_id)
                && let Some(tickets) = state.club_tickets.get(&club_id)
            {
                tickets.remove(&ticket_id);
            }
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::club::REDEEM_TICKET => {
            let req = if let Some(b) = body {
                RedeemTicketRequest::decode(b)?
            } else {
                RedeemTicketRequest::default()
            };
            if let Some(ticket_id) = req.ticket_id {
                let mut found = None;
                for club in state.club_tickets.iter() {
                    if club.value().contains_key(&ticket_id) {
                        found = Some(*club.key());
                        break;
                    }
                }
                if let Some(club_id) = found
                    && let Some(tickets) = state.club_tickets.get(&club_id)
                    && let Some(mut ticket) = tickets.get_mut(&ticket_id)
                {
                    let current = ticket.current_redeem_count.unwrap_or(0);
                    let allowed = ticket.allowed_redeem_count.unwrap_or(u32::MAX);
                    if current < allowed {
                        ticket.current_redeem_count = Some(current + 1);
                    }
                    drop(ticket);
                    club_add_member(state, club_id, account_id);
                }
            }
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::club::GET_TICKET => {
            let req = if let Some(b) = body {
                GetTicketRequest::decode(b)?
            } else {
                GetTicketRequest::default()
            };
            let ticket = req.ticket_id.and_then(|id| {
                state
                    .club_tickets
                    .iter()
                    .find_map(|club| club.value().get(&id).map(|t| t.value().clone()))
            });
            let resp = GetTicketResponse { ticket };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::GET_TICKETS => {
            let req = if let Some(b) = body {
                GetTicketsRequest::decode(b)?
            } else {
                GetTicketsRequest::default()
            };
            let mut ticket: Vec<ClubTicket> = req
                .club_id
                .and_then(|cid| {
                    state
                        .club_tickets
                        .get(&cid)
                        .map(|m| m.iter().map(|e| e.value().clone()).collect::<Vec<_>>())
                })
                .unwrap_or_default();
            ticket.sort_by(|a, b| a.id.cmp(&b.id));
            let resp = GetTicketsResponse {
                ticket,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::ADD_BAN => {
            let req = if let Some(b) = body {
                AddBanRequest::decode(b)?
            } else {
                AddBanRequest::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let opts = req.options.unwrap_or_default();
            let target = account_from_member_id(&opts.target_id);
            if target != 0 {
                let ban = ClubBan {
                    id: Some(club_member_id(target)),
                    battle_tag: None,
                    creator: Some(club_member_description(account_id)),
                    attribute: opts.attribute,
                    reason: opts.reason,
                    creation_time: Some(now_secs()),
                };
                state
                    .club_bans
                    .entry(club_id)
                    .or_default()
                    .insert(target, ban);
            }
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::club::REMOVE_BAN => {
            let req = if let Some(b) = body {
                RemoveBanRequest::decode(b)?
            } else {
                RemoveBanRequest::default()
            };
            let target = account_from_member_id(&req.target_id);
            if let Some(club_id) = req.club_id
                && let Some(bans) = state.club_bans.get(&club_id)
            {
                bans.remove(&target);
            }
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::club::GET_BAN => {
            let req = if let Some(b) = body {
                GetBanRequest::decode(b)?
            } else {
                GetBanRequest::default()
            };
            let target = account_from_member_id(&req.target_id);
            let ban = req.club_id.and_then(|cid| {
                state
                    .club_bans
                    .get(&cid)
                    .and_then(|m| m.get(&target).map(|e| e.value().clone()))
            });
            let resp = GetBanResponse { ban };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::GET_BANS => {
            let req = if let Some(b) = body {
                GetBansRequest::decode(b)?
            } else {
                GetBansRequest::default()
            };
            let mut ban: Vec<ClubBan> = req
                .club_id
                .and_then(|cid| {
                    state
                        .club_bans
                        .get(&cid)
                        .map(|m| m.iter().map(|e| e.value().clone()).collect::<Vec<_>>())
                })
                .unwrap_or_default();
            ban.sort_by_key(|b| {
                b.id.as_ref()
                    .and_then(|id| id.account_id.or(id.unique_id))
                    .unwrap_or(0)
            });
            let resp = GetBansResponse {
                ban,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::SUBSCRIBE_STREAM => {
            let req = if let Some(b) = body {
                SubscribeStreamRequest::decode(b)?
            } else {
                SubscribeStreamRequest::default()
            };
            if let Some(club_id) = req.club_id {
                for stream_id in req.stream_id {
                    if let Some(stream) = state
                        .club_streams
                        .get(&club_id)
                        .and_then(|m| m.get(&stream_id).map(|e| e.value().clone()))
                    {
                        let _ = stream;
                    }
                }
            }
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::club::UNSUBSCRIBE_STREAM => {
            let _req = if let Some(b) = body {
                UnsubscribeStreamRequest::decode(b)?
            } else {
                UnsubscribeStreamRequest::default()
            };
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::club::CREATE_STREAM => {
            let req = if let Some(b) = body {
                CreateStreamRequest::decode(b)?
            } else {
                CreateStreamRequest::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let opts = req.options.unwrap_or_default();
            let sid = state
                .next_club_stream_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let stream = Stream {
                club_id: Some(club_id),
                id: Some(sid),
                attribute: opts.attribute,
                name: opts.name,
                subject: opts.subject,
                access: opts.access,
                voice_level: opts.voice_level,
                creation_time: Some(now_secs()),
            };
            state
                .club_streams
                .entry(club_id)
                .or_default()
                .insert(sid, stream.clone());
            let note = StreamAddedNotificationV2 {
                agent_id: agent,
                club_id: Some(club_id),
                stream: Some(stream),
            };
            let mut frames = vec![serialize_frame(
                &resp_header,
                Some(
                    &CreateStreamResponse {
                        club_id: Some(club_id),
                        stream_id: Some(sid),
                    }
                    .encode_to_vec(),
                ),
            )?];
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_STREAM_ADDED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club::DESTROY_STREAM => {
            let req = if let Some(b) = body {
                DestroyStreamRequest::decode(b)?
            } else {
                DestroyStreamRequest::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            if let Some(sid) = req.stream_id {
                if let Some(streams) = state.club_streams.get(&club_id) {
                    streams.remove(&sid);
                }
                state.club_stream_messages.remove(&(club_id, sid));
                let note = StreamRemovedNotificationV2 {
                    agent_id: agent,
                    club_id: Some(club_id),
                    stream_id: Some(sid),
                };
                let mut frames = vec![serialize_frame(&resp_header, None)?];
                frames.extend(club_notify(
                    state,
                    &session.id,
                    club_id,
                    method_id::club_listener::ON_STREAM_REMOVED,
                    &note,
                )?);
                return Ok(frames);
            }
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::club::GET_STREAMS => {
            let req = if let Some(b) = body {
                GetStreamsRequest::decode(b)?
            } else {
                GetStreamsRequest::default()
            };
            let mut stream: Vec<Stream> = req
                .club_id
                .and_then(|cid| {
                    state
                        .club_streams
                        .get(&cid)
                        .map(|m| m.iter().map(|e| e.value().clone()).collect::<Vec<_>>())
                })
                .unwrap_or_default();
            stream.sort_by_key(|s| s.id);
            let resp = GetStreamsResponse {
                stream,
                view: Vec::new(),
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::UPDATE_STREAM_STATE => {
            let req = if let Some(b) = body {
                UpdateStreamStateRequest::decode(b)?
            } else {
                UpdateStreamStateRequest::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let Some(stream_id) = req.stream_id else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let opts = req.options.unwrap_or_default();
            let mut assignment = StreamStateAssignment {
                stream_id: Some(stream_id),
                attribute: opts.attribute,
                name: opts.name,
                subject: opts.subject,
                access: opts.access,
                stream_subscription_removed: None,
                voice_level: opts.voice_level,
            };
            if let Some(streams) = state.club_streams.get_mut(&club_id)
                && let Some(mut stream) = streams.get_mut(&stream_id)
            {
                stream.attribute = assignment.attribute.clone();
                if let Some(v) = assignment.name.clone() {
                    stream.name = Some(v);
                }
                if let Some(v) = assignment.subject.clone() {
                    stream.subject = Some(v);
                }
                if let Some(v) = assignment.access.clone() {
                    stream.access = Some(v);
                }
                if let Some(v) = assignment.voice_level {
                    stream.voice_level = Some(v);
                }
                assignment.stream_subscription_removed = Some(false);
            }
            let note = StreamStateChangedNotificationV2 {
                agent_id: agent,
                club_id: Some(club_id),
                stream_id: Some(stream_id),
                assignment: Some(assignment),
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_STREAM_STATE_CHANGED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club::SET_STREAM_FOCUS => {
            let _req = if let Some(b) = body {
                SetStreamFocusRequest::decode(b)?
            } else {
                SetStreamFocusRequest::default()
            };
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::club::GET_STREAM_VOICE_TOKEN => {
            let _req = if let Some(b) = body {
                GetStreamVoiceTokenRequest::decode(b)?
            } else {
                GetStreamVoiceTokenRequest::default()
            };
            let resp = GetStreamVoiceTokenResponse::default();
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::KICK_FROM_STREAM_VOICE => {
            let _req = if let Some(b) = body {
                KickFromStreamVoiceRequest::decode(b)?
            } else {
                KickFromStreamVoiceRequest::default()
            };
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::club::CREATE_MESSAGE => {
            let req = if let Some(b) = body {
                CreateMessageRequest::decode(b)?
            } else {
                CreateMessageRequest::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let Some(stream_id) = req.stream_id else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let opts = req.options.unwrap_or_default();
            let pos = state
                .next_club_message_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let message = StreamMessage {
                id: Some(MessageId {
                    epoch: Some(now_secs()),
                    position: Some(pos),
                    origin: Some(MessageOrigin::Player as u32),
                    external_message_id: None,
                }),
                author: Some(club_member_description(account_id)),
                content_chain: vec![ContentChain {
                    content: opts.content,
                    embed: Vec::new(),
                    mention: opts.mention,
                    edit_time: None,
                }],
                destroyer: None,
                destroyed: Some(false),
                destroy_time: None,
                author_external_network: None,
            };
            state
                .club_stream_messages
                .entry((club_id, stream_id))
                .or_default()
                .push(message.clone());
            let note = StreamMessageAddedNotification {
                agent_id: agent,
                club_id: Some(club_id),
                stream_id: Some(stream_id),
                message: Some(message.clone()),
                message_origin: Some(0),
            };
            let mut frames = vec![serialize_frame(
                &resp_header,
                Some(
                    &CreateMessageResponse {
                        message: Some(message),
                    }
                    .encode_to_vec(),
                ),
            )?];
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_STREAM_MESSAGE_ADDED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club::DESTROY_MESSAGE => {
            let req = if let Some(b) = body {
                DestroyMessageRequest::decode(b)?
            } else {
                DestroyMessageRequest::default()
            };
            let Some((club_id, stream_id)) = club_id_stream(&req.club_id, &req.stream_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let mut updated = None;
            if let Some(mut entry) = state.club_stream_messages.get_mut(&(club_id, stream_id)) {
                for message in entry.iter_mut() {
                    if message.id == req.message_id {
                        message.destroyer = Some(club_member_description(account_id));
                        message.destroyed = Some(true);
                        message.destroy_time = Some(now_secs());
                        updated = Some(message.clone());
                        break;
                    }
                }
            }
            let mut frames = vec![serialize_frame(
                &resp_header,
                Some(
                    &DestroyMessageResponse {
                        message: updated.clone(),
                    }
                    .encode_to_vec(),
                ),
            )?];
            if let Some(message) = updated {
                let note = StreamMessageUpdatedNotificationV2 {
                    agent_id: agent,
                    club_id: Some(club_id),
                    stream_id: Some(stream_id),
                    message: Some(message),
                };
                frames.extend(club_notify(
                    state,
                    &session.id,
                    club_id,
                    method_id::club_listener::ON_STREAM_MESSAGE_UPDATED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::club::EDIT_MESSAGE => {
            let req = if let Some(b) = body {
                EditMessageRequest::decode(b)?
            } else {
                EditMessageRequest::default()
            };
            let Some((club_id, stream_id)) = club_id_stream(&req.club_id, &req.stream_id) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let opts = req.options.unwrap_or_default();
            let mut updated = None;
            if let Some(mut entry) = state.club_stream_messages.get_mut(&(club_id, stream_id)) {
                for message in entry.iter_mut() {
                    if message.id == req.message_id {
                        if let Some(chain) = message.content_chain.first_mut() {
                            chain.content = opts.content.clone();
                            chain.mention = opts.mention.clone();
                            chain.edit_time = Some(now_secs());
                        }
                        updated = Some(message.clone());
                        break;
                    }
                }
            }
            let mut frames = vec![serialize_frame(
                &resp_header,
                Some(
                    &EditMessageResponse {
                        message: updated.clone(),
                    }
                    .encode_to_vec(),
                ),
            )?];
            if let Some(message) = updated {
                let note = StreamMessageUpdatedNotificationV2 {
                    agent_id: agent,
                    club_id: Some(club_id),
                    stream_id: Some(stream_id),
                    message: Some(message),
                };
                frames.extend(club_notify(
                    state,
                    &session.id,
                    club_id,
                    method_id::club_listener::ON_STREAM_MESSAGE_UPDATED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::club::SET_TYPING_INDICATOR => {
            let req = if let Some(b) = body {
                SetTypingIndicatorRequestV3::decode(b)?
            } else {
                SetTypingIndicatorRequestV3::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let Some(stream_id) = req.stream_id else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let note = StreamTypingIndicatorNotificationV2 {
                agent_id: agent,
                club_id: Some(club_id),
                stream_id: Some(stream_id),
                indicator: vec![StreamTypingIndicator {
                    author_id: Some(club_member_id(account_id)),
                    indicator: req.indicator,
                    epoch: Some(now_secs()),
                }],
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_STREAM_TYPING_INDICATOR,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club::ADVANCE_STREAM_VIEW_TIME => {
            let req = if let Some(b) = body {
                AdvanceStreamViewTimeRequest::decode(b)?
            } else {
                AdvanceStreamViewTimeRequest::default()
            };
            let Some(club_id) = req.club_id.filter(|id| *id != 0) else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let mut view: Vec<StreamAdvanceViewTime> = req
                .stream_id
                .iter()
                .map(|sid| StreamAdvanceViewTime {
                    stream_id: Some(*sid),
                    view_time: Some(now_secs()),
                })
                .collect();
            if let Some(sid) = req.stream_id_deprecated {
                view.push(StreamAdvanceViewTime {
                    stream_id: Some(sid),
                    view_time: Some(now_secs()),
                });
            }
            let note = StreamAdvanceViewTimeNotificationV2 {
                agent_id: agent,
                club_id: Some(club_id),
                view,
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(club_notify(
                state,
                &session.id,
                club_id,
                method_id::club_listener::ON_STREAM_ADVANCE_VIEW_TIME,
                &note,
            )?);
            Ok(frames)
        }
        method_id::club::GET_STREAM_HISTORY => {
            let req = if let Some(b) = body {
                GetStreamHistoryRequest::decode(b)?
            } else {
                GetStreamHistoryRequest::default()
            };
            let message = club_id_stream(&req.club_id, &req.stream_id)
                .and_then(|key| {
                    state
                        .club_stream_messages
                        .get(&key)
                        .map(|e| e.value().clone())
                })
                .unwrap_or_default();
            let resp = GetStreamHistoryResponse {
                message,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::GET_STREAM_MESSAGE => {
            let req = if let Some(b) = body {
                GetStreamMessageRequest::decode(b)?
            } else {
                GetStreamMessageRequest::default()
            };
            let message = club_id_stream(&req.club_id, &req.stream_id).and_then(|key| {
                state
                    .club_stream_messages
                    .get(&key)
                    .and_then(|e| e.value().iter().find(|m| m.id == req.message_id).cloned())
            });
            let resp = GetStreamMessageResponse { message };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::GET_MEMBER => {
            let req = if let Some(b) = body {
                GetMemberRequest::decode(b)?
            } else {
                GetMemberRequest::default()
            };
            let target = account_from_member_id(&req.member_id);
            let member = req.club_id.and_then(|club_id| {
                state
                    .club_members
                    .get(&club_id)
                    .filter(|m| m.value().contains(&target))
                    .map(|_| club_member_view(state, club_id, target))
            });
            let resp = GetMemberResponse { member };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::GET_SUGGESTION => {
            let req = if let Some(b) = body {
                GetSuggestionRequest::decode(b)?
            } else {
                GetSuggestionRequest::default()
            };
            let suggestion = req.club_id.and_then(|club_id| {
                state.club_suggestions.get(&club_id).and_then(|m| {
                    req.suggestion_id
                        .and_then(|id| m.get(&id).map(|e| e.value().clone()))
                })
            });
            let resp = GetSuggestionResponse { suggestion };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::club::GET_STREAM => {
            let req = if let Some(b) = body {
                GetStreamRequest::decode(b)?
            } else {
                GetStreamRequest::default()
            };
            let stream = req.club_id.and_then(|club_id| {
                state.club_streams.get(&club_id).and_then(|m| {
                    req.stream_id
                        .and_then(|id| m.get(&id).map(|e| e.value().clone()))
                })
            });
            let resp = GetStreamResponse { stream };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        // Unproven bindings from the PLAN §E7 audit: leave unimplemented.
        method_id::club::ADD_MEMBER
        | method_id::club::GET_INVITATION
        | method_id::club::SET_MESSAGE_PINNED => {
            warn!(
                session_id = %session.id,
                method_id,
                "unproven ClubService method binding (PLAN §E7); ignoring"
            );
            Ok(Vec::new())
        }
        _ => {
            warn!(session_id = %session.id, method_id, "unknown club method");
            Ok(Vec::new())
        }
    }
}

fn club_id_stream(club: &Option<u64>, stream: &Option<u64>) -> Option<(u64, u64)> {
    Some(((*club).filter(|v| *v != 0)?, (*stream)?))
}

// --- SocialNetwork v2 (desktop app) ---

/// SocialNetworkService v2 dispatch (`0x4D9BC79B`, G6).
///
/// No Facebook integration is configured: GetFacebookAuthCode and
/// GetFacebookSettings return empty responses, GetFacebookBnetFriends
/// returns NoData, and GetFacebookAccountLinkStatus reports unlinked.
async fn handle_social_network_service(
    _state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    match method_id {
        method_id::social_network::GET_FACEBOOK_AUTH_CODE => {
            let _req = if let Some(b) = body {
                GetFacebookAuthCodeRequest::decode(b)?
            } else {
                GetFacebookAuthCodeRequest::default()
            };
            let resp = GetFacebookAuthCodeResponse::default();
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::social_network::GET_FACEBOOK_BNET_FRIENDS => {
            let _req = if let Some(b) = body {
                GetFacebookBnetFriendsRequest::decode(b)?
            } else {
                GetFacebookBnetFriendsRequest::default()
            };
            info!(
                session_id = %session.id,
                "SocialNetwork GetFacebookBnetFriends (no Facebook integration)"
            );
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::social_network::GET_FACEBOOK_SETTINGS => {
            let _req = if let Some(b) = body {
                GetFacebookSettingsRequest::decode(b)?
            } else {
                GetFacebookSettingsRequest::default()
            };
            let resp = GetFacebookSettingsResponse::default();
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::social_network::GET_FACEBOOK_ACCOUNT_LINK_STATUS => {
            let _req = if let Some(b) = body {
                GetFacebookAccountLinkStatusRequest::decode(b)?
            } else {
                GetFacebookAccountLinkStatusRequest::default()
            };
            let resp = GetFacebookAccountLinkStatusResponse {
                account_linked: Some(false),
                ..Default::default()
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        _ => {
            info!(
                session_id = %session.id,
                method_id, "unknown social_network method"
            );
            Ok(Vec::new())
        }
    }
}

// --- RecentPlayers v1 (desktop app) ---

/// RecentPlayersListener push frame (`0xC20832AF`, S→C).
fn recent_players_listener_frame(method: u32, body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::RECENT_PLAYERS_LISTENER_V2),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

/// Deliver a RecentPlayersListener notification to `target_account`'s
/// active session when it subscribed (Subscribe, method 1).
fn recent_players_notify(
    state: &BgsState,
    caller_session_id: &str,
    target_account: u64,
    method: u32,
    body: &impl prost::Message,
) -> anyhow::Result<Vec<Bytes>> {
    let mut frames = Vec::new();
    let Some(session_id) = state
        .active_accounts
        .get(&target_account)
        .map(|r| r.value().clone())
    else {
        return Ok(frames);
    };
    if !state
        .recent_players_subscriptions
        .contains_key(session_id.as_str())
    {
        return Ok(frames);
    }
    let frame = recent_players_listener_frame(method, body)?;
    if session_id == caller_session_id {
        frames.push(frame);
    } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
        let _ = tx.send(frame);
    }
    Ok(frames)
}

fn recent_players_list(state: &BgsState, account_id: u64) -> Vec<RecentPlayerV2> {
    let mut players: Vec<RecentPlayerV2> = state
        .recent_players
        .get(&account_id)
        .map(|m| m.iter().map(|r| r.value().clone()).collect())
        .unwrap_or_default();
    players.sort_by_key(|p| p.id);
    players
}

/// RecentPlayersService v1 dispatch (`0xDD1CE7C2`, G6).
///
/// In-memory per-account recent player lists keyed by account id; listener
/// pushes go to subscribed sessions of the acting account.
async fn handle_recent_players_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "RecentPlayers request before authentication");
        return Ok(Vec::new());
    };
    match method_id {
        method_id::recent_players::SUBSCRIBE => {
            state
                .recent_players_subscriptions
                .insert(session.id.clone(), ());
            let resp = SubscribeResponseV5 {
                state: Some(RecentPlayersState {
                    player: recent_players_list(state, account_id),
                }),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::recent_players::UNSUBSCRIBE => {
            state.recent_players_subscriptions.remove(&session.id);
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::recent_players::GET_STATE => {
            let _req = if let Some(b) = body {
                GetStateRequestV2::decode(b)?
            } else {
                GetStateRequestV2::default()
            };
            let resp = GetStateResponseV2 {
                state: Some(RecentPlayersState {
                    player: recent_players_list(state, account_id),
                }),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::recent_players::ADD_RECENT_PLAYERS => {
            let req = if let Some(b) = body {
                AddRecentPlayersRequestV2::decode(b)?
            } else {
                AddRecentPlayersRequestV2::default()
            };
            let opts = req.options.unwrap_or_default();
            let program = opts.program;
            let mut added = Vec::new();
            let map = state.recent_players.entry(account_id).or_default();
            for opt in opts.recent_player {
                let Some(player_id) = opt.account_id else {
                    continue;
                };
                if player_id == 0 {
                    continue;
                }
                let now = now_micros();
                let player = RecentPlayerV2 {
                    id: Some(player_id),
                    program,
                    attribute: opt.attribute,
                    creation_time_us: Some(now),
                    modified_time_us: Some(now),
                    counter: Some(0),
                };
                map.insert(player_id, player.clone());
                added.push(player);
            }
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if !added.is_empty() {
                let note = RecentPlayersAddedNotificationV2 {
                    agent_account_id: Some(account_id),
                    player: added,
                };
                frames.extend(recent_players_notify(
                    state,
                    &session.id,
                    account_id,
                    method_id::recent_players_listener::ON_RECENT_PLAYERS_ADDED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::recent_players::CLEAR_RECENT_PLAYERS => {
            let req = if let Some(b) = body {
                ClearRecentPlayersRequestV2::decode(b)?
            } else {
                ClearRecentPlayersRequestV2::default()
            };
            let program = req.options.and_then(|o| o.program);
            let mut removed = Vec::new();
            if let Some(m) = state.recent_players.get(&account_id) {
                let keys: Vec<u64> = m
                    .iter()
                    .filter(|e| program.is_none() || e.value().program == program)
                    .map(|e| *e.key())
                    .collect();
                for key in keys {
                    if let Some((_, player)) = m.remove(&key) {
                        removed.push(RecentPlayerRemovedAssignment { id: player.id });
                    }
                }
            }
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if !removed.is_empty() {
                let note = RecentPlayersRemovedNotificationV2 {
                    agent_account_id: Some(account_id),
                    player: removed,
                };
                frames.extend(recent_players_notify(
                    state,
                    &session.id,
                    account_id,
                    method_id::recent_players_listener::ON_RECENT_PLAYERS_REMOVED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        _ => {
            info!(
                session_id = %session.id,
                method_id, "unknown recent_players method"
            );
            Ok(Vec::new())
        }
    }
}

// --- Diag v1 (desktop app) ---

/// DiagService dispatch (`0xB96F5297`, G6).
///
/// In-memory string variables; Query returns an empty result set (no
/// diagnostic providers configured).
async fn handle_diag_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    match method_id {
        method_id::diag::GET_VAR => {
            let req = if let Some(b) = body {
                GetVarRequest::decode(b)?
            } else {
                GetVarRequest::default()
            };
            let value = state
                .diag_vars
                .get(&req.name)
                .map(|v| v.value().clone())
                .unwrap_or_default();
            let resp = GetVarResponse { value };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::diag::SET_VAR => {
            let req = if let Some(b) = body {
                SetVarRequest::decode(b)?
            } else {
                SetVarRequest::default()
            };
            state.diag_vars.insert(req.name, req.value);
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::diag::QUERY => {
            let req = if let Some(b) = body {
                QueryRequestV3::decode(b)?
            } else {
                QueryRequestV3::default()
            };
            let resp = QueryResponseV3 {
                name: req.name,
                columns: Vec::new(),
                rows: Vec::new(),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        _ => {
            info!(session_id = %session.id, method_id, "unknown diag method");
            Ok(Vec::new())
        }
    }
}

// --- Voice v3 (desktop app) ---

/// VoiceService dispatch (`0x4FBC6B97`, G6).
///
/// No voice provider (Vivox) is configured: both methods return empty
/// response messages (no credentials / no STT token).
async fn handle_voice_service(
    _state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    match method_id {
        method_id::voice::CREATE_LOGIN_CREDENTIALS => {
            let _req = if let Some(b) = body {
                CreateLoginCredentialsRequest::decode(b)?
            } else {
                CreateLoginCredentialsRequest::default()
            };
            info!(
                session_id = %session.id,
                "Voice CreateLoginCredentials (no voice provider configured)"
            );
            let resp = CreateLoginCredentialsResponse::default();
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::voice::CREATE_CHANNEL_STT_TOKEN => {
            let req = if let Some(b) = body {
                CreateChannelSttTokenRequest::decode(b)?
            } else {
                CreateChannelSttTokenRequest::default()
            };
            info!(
                session_id = %session.id,
                channel_uri = ?req.channel_uri,
                "Voice CreateChannelSttToken (no STT provider configured)"
            );
            let resp = CreateChannelSttTokenResponse::default();
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        _ => {
            info!(session_id = %session.id, method_id, "unknown voice method");
            Ok(Vec::new())
        }
    }
}

// --- Presence v1 (v1 game client) ---

/// PresenceListener v1 push frame (`0x890AB85F`, S→C).
fn presence_v1_listener_frame(method: u32, body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::PRESENCE_LISTENER_V1),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

fn presence_v1_key_tuple(key: &FieldKey) -> PresenceV1FieldKey {
    (
        key.program,
        key.group,
        key.field,
        key.unique_id.unwrap_or(0),
    )
}

/// Snapshot of an entity's stored fields as a PresenceState (all SETs).
fn presence_v1_snapshot(state: &BgsState, entity_id: &EntityId) -> PresenceState {
    let mut entries: Vec<(PresenceV1FieldKey, Field)> = state
        .presence_v1_fields
        .get(&entity_id.low)
        .map(|m| m.iter().map(|e| (*e.key(), e.value().clone())).collect())
        .unwrap_or_default();
    entries.sort_by_key(|(k, _)| *k);
    let field_operation = entries
        .into_iter()
        .map(|(_, field)| FieldOperation {
            field,
            operation: Some(OperationType::Set as i32),
        })
        .collect();
    PresenceState {
        entity_id: Some(*entity_id),
        field_operation,
    }
}

fn presence_v1_add_subscription(
    state: &BgsState,
    session_id: &str,
    account_id: u64,
    entity_low: u64,
) {
    let mut entry = state
        .presence_v1_subscriptions
        .entry(session_id.to_string())
        .or_insert_with(|| (account_id, Vec::new()));
    entry.0 = account_id;
    if !entry.1.contains(&entity_low) {
        entry.1.push(entity_low);
    }
}

/// Push OnStateChanged to every session subscribed to `entity`.
fn presence_v1_notify_state_changed(
    state: &BgsState,
    caller_session_id: &str,
    entity_low: u64,
    changes: &PresenceState,
) -> anyhow::Result<Vec<Bytes>> {
    let subs: Vec<(String, u64)> = state
        .presence_v1_subscriptions
        .iter()
        .filter(|e| e.value().1.contains(&entity_low))
        .map(|e| (e.key().clone(), e.value().0))
        .collect();
    let mut frames = Vec::new();
    for (session_id, account_id) in subs {
        let note = StateChangedNotification {
            subscriber_id: Some(AccountId {
                id: account_id as u32,
            }),
            state: vec![changes.clone()],
            subscriber_program: None,
        };
        let frame =
            presence_v1_listener_frame(method_id::presence_listener_v1::ON_STATE_CHANGED, &note)?;
        if session_id == caller_session_id {
            frames.push(frame);
        } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
            let _ = tx.send(frame);
        }
    }
    Ok(frames)
}

/// PresenceService v1 dispatch (`0xFA0796FF`, G0-G3).
///
/// In-memory per-entity field store using the v1 Variant wire shape;
/// per-session entity subscriptions drive PresenceListener pushes
/// (OnSubscribe on subscribe, OnStateChanged on Update). Ownership
/// (5) acknowledges with NoData (no ownership arbitration).
async fn handle_presence_v1_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "Presence v1 request before authentication");
        return Ok(Vec::new());
    };
    match method_id {
        method_id::presence_v1::SUBSCRIBE => {
            let req = if let Some(b) = body {
                SubscribeRequestV4::decode(b)?
            } else {
                SubscribeRequestV4::default()
            };
            presence_v1_add_subscription(state, &session.id, account_id, req.entity_id.low);
            let note = SubscribeNotification {
                subscriber_id: Some(AccountId {
                    id: account_id as u32,
                }),
                state: vec![presence_v1_snapshot(state, &req.entity_id)],
                subscriber_program: None,
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.push(presence_v1_listener_frame(
                method_id::presence_listener_v1::ON_SUBSCRIBE,
                &note,
            )?);
            Ok(frames)
        }
        method_id::presence_v1::UNSUBSCRIBE => {
            let req = if let Some(b) = body {
                UnsubscribeRequestV4::decode(b)?
            } else {
                UnsubscribeRequestV4::default()
            };
            if let Some(mut entry) = state.presence_v1_subscriptions.get_mut(&session.id) {
                entry.1.retain(|e| *e != req.entity_id.low);
            }
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::presence_v1::UPDATE => {
            let req = if let Some(b) = body {
                UpdateRequestV2::decode(b)?
            } else {
                UpdateRequestV2::default()
            };
            let entity = req.entity_id.low;
            let no_create = req.no_create.unwrap_or(false);
            if !(no_create && !state.presence_v1_fields.contains_key(&entity)) {
                let map = state.presence_v1_fields.entry(entity).or_default();
                for op in &req.field_operation {
                    let key = presence_v1_key_tuple(&op.field.key);
                    let is_clear = op.operation.unwrap_or(OperationType::Set as i32)
                        == OperationType::Clear as i32;
                    if is_clear {
                        map.remove(&key);
                    } else {
                        map.insert(key, op.field.clone());
                    }
                }
            }
            let changes = PresenceState {
                entity_id: Some(req.entity_id),
                field_operation: req.field_operation,
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(presence_v1_notify_state_changed(
                state,
                &session.id,
                entity,
                &changes,
            )?);
            Ok(frames)
        }
        method_id::presence_v1::QUERY => {
            let req = if let Some(b) = body {
                QueryRequestV2::decode(b)?
            } else {
                QueryRequestV2::default()
            };
            let wanted: Vec<(u32, u32, u32, u64)> =
                req.key.iter().map(presence_v1_key_tuple).collect();
            let mut entries: Vec<((u32, u32, u32, u64), Field)> = state
                .presence_v1_fields
                .get(&req.entity_id.low)
                .map(|m| {
                    m.iter()
                        .filter(|e| wanted.is_empty() || wanted.contains(e.key()))
                        .map(|e| (*e.key(), e.value().clone()))
                        .collect()
                })
                .unwrap_or_default();
            entries.sort_by_key(|(k, _)| *k);
            let resp = QueryResponseV2 {
                field: entries.into_iter().map(|(_, f)| f).collect(),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::presence_v1::OWNERSHIP => {
            let req = if let Some(b) = body {
                OwnershipRequest::decode(b)?
            } else {
                OwnershipRequest::default()
            };
            info!(
                session_id = %session.id,
                entity = req.entity_id.low,
                release = ?req.release_ownership,
                "Presence v1 Ownership (no arbitration)"
            );
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::presence_v1::SUBSCRIBE_NOTIFICATION => {
            let req = if let Some(b) = body {
                SubscribeNotificationRequest::decode(b)?
            } else {
                SubscribeNotificationRequest::default()
            };
            presence_v1_add_subscription(state, &session.id, account_id, req.entity_id.low);
            let note = SubscribeNotification {
                subscriber_id: Some(AccountId {
                    id: account_id as u32,
                }),
                state: vec![presence_v1_snapshot(state, &req.entity_id)],
                subscriber_program: None,
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.push(presence_v1_listener_frame(
                method_id::presence_listener_v1::ON_SUBSCRIBE,
                &note,
            )?);
            Ok(frames)
        }
        method_id::presence_v1::BATCH_SUBSCRIBE => {
            let req = if let Some(b) = body {
                BatchSubscribeRequestV2::decode(b)?
            } else {
                BatchSubscribeRequestV2::default()
            };
            let mut seen = Vec::new();
            let mut states = Vec::new();
            for entity in &req.entity_id {
                presence_v1_add_subscription(state, &session.id, account_id, entity.low);
                if !seen.contains(&entity.low) {
                    seen.push(entity.low);
                    states.push(presence_v1_snapshot(state, entity));
                }
            }
            let resp = BatchSubscribeResponse {
                subscribe_failed: Vec::new(),
            };
            // The batch response carries only failures. Initial state for
            // each batch-subscribed entity comes through OnSubscribe, same
            // as SubscribeNotification (7).
            let mut frames = vec![serialize_frame(&resp_header, Some(&resp.encode_to_vec()))?];
            if !states.is_empty() {
                let note = SubscribeNotification {
                    subscriber_id: Some(AccountId {
                        id: account_id as u32,
                    }),
                    state: states,
                    subscriber_program: None,
                };
                frames.push(presence_v1_listener_frame(
                    method_id::presence_listener_v1::ON_SUBSCRIBE,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::presence_v1::BATCH_UNSUBSCRIBE => {
            let req = if let Some(b) = body {
                BatchUnsubscribeRequestV2::decode(b)?
            } else {
                BatchUnsubscribeRequestV2::default()
            };
            if let Some(mut entry) = state.presence_v1_subscriptions.get_mut(&session.id) {
                entry
                    .1
                    .retain(|e| !req.entity_id.iter().any(|x| x.low == *e));
            }
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        _ => {
            info!(session_id = %session.id, method_id, "unknown presence v1 method");
            Ok(Vec::new())
        }
    }
}

// --- UserManager v1 (v1 game client) ---

/// UserManagerNotify push frame (`0xBC872C22`, S→C).
fn user_manager_notify_frame(method: u32, body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::USER_MANAGER_NOTIFY_V1),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

/// Deliver a UserManagerNotify notification to `target_account`'s active
/// session when it subscribed (Subscribe, method 1).
fn user_manager_notify(
    state: &BgsState,
    caller_session_id: &str,
    target_account: u64,
    method: u32,
    body: &impl prost::Message,
) -> anyhow::Result<Vec<Bytes>> {
    let mut frames = Vec::new();
    let Some(session_id) = state
        .active_accounts
        .get(&target_account)
        .map(|r| r.value().clone())
    else {
        return Ok(frames);
    };
    if !state
        .user_manager_subscriptions
        .contains_key(session_id.as_str())
    {
        return Ok(frames);
    }
    let frame = user_manager_notify_frame(method, body)?;
    if session_id == caller_session_id {
        frames.push(frame);
    } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
        let _ = tx.send(frame);
    }
    Ok(frames)
}

fn user_manager_blocked_list(
    state: &BgsState,
    session_id: &str,
    account_id: u64,
) -> Vec<BlockedPlayerV2> {
    let mut players = std::collections::BTreeMap::new();
    if let Some(m) = state.user_manager_blocked.get(&account_id) {
        for entry in m.iter() {
            players.insert(*entry.key(), entry.value().clone());
        }
    }
    if let Some(m) = state.user_manager_session_blocked.get(session_id) {
        for entry in m.iter() {
            players.insert(*entry.key(), entry.value().clone());
        }
    }
    players.into_values().collect()
}

fn user_manager_recent_list(state: &BgsState, account_id: u64) -> Vec<RecentPlayer> {
    let mut players: Vec<RecentPlayer> = state
        .user_manager_recent
        .get(&account_id)
        .map(|m| m.iter().map(|r| r.value().clone()).collect())
        .unwrap_or_default();
    players.sort_by_key(|p| p.entity_id.low);
    players
}

/// UserManagerService dispatch (`0x3E19268A`, G0-G2).
///
/// In-memory per-account blocked and recent player lists plus
/// session-scoped blocks (`BlockPlayerForSession`). UserManagerNotify
/// pushes go to subscribed sessions of the acting account.
async fn handle_user_manager_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "UserManager request before authentication");
        return Ok(Vec::new());
    };
    match method_id {
        method_id::user_manager::SUBSCRIBE => {
            state
                .user_manager_subscriptions
                .insert(session.id.clone(), ());
            let resp = SubscribeResponseV4 {
                blocked_players: user_manager_blocked_list(state, &session.id, account_id),
                recent_players: user_manager_recent_list(state, account_id),
                role: Vec::new(),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::user_manager::UNSUBSCRIBE => {
            state.user_manager_subscriptions.remove(&session.id);
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::user_manager::ADD_RECENT_PLAYERS => {
            let req = if let Some(b) = body {
                AddRecentPlayersRequest::decode(b)?
            } else {
                AddRecentPlayersRequest::default()
            };
            let map = state.user_manager_recent.entry(account_id).or_default();
            for player in &req.players {
                map.insert(player.entity_id.low, player.clone());
            }
            let note = RecentPlayersAddedNotification {
                player: req.players.clone(),
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(user_manager_notify(
                state,
                &session.id,
                account_id,
                method_id::user_manager_notify::ON_RECENT_PLAYERS_ADDED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::user_manager::CLEAR_RECENT_PLAYERS => {
            let _req = if let Some(b) = body {
                ClearRecentPlayersRequest::decode(b)?
            } else {
                ClearRecentPlayersRequest::default()
            };
            // The program filter on the request has no descriptor-documented
            // mapping to RecentPlayer.program; clear the whole list.
            let mut removed = Vec::new();
            if let Some(m) = state.user_manager_recent.get(&account_id) {
                let keys: Vec<u64> = m.iter().map(|e| *e.key()).collect();
                for key in keys {
                    if let Some((_, player)) = m.remove(&key) {
                        removed.push(player);
                    }
                }
            }
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if !removed.is_empty() {
                let note = RecentPlayersRemovedNotification { player: removed };
                frames.extend(user_manager_notify(
                    state,
                    &session.id,
                    account_id,
                    method_id::user_manager_notify::ON_RECENT_PLAYERS_REMOVED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::user_manager::BLOCK_PLAYER => {
            let req = if let Some(b) = body {
                BlockPlayerRequestV2::decode(b)?
            } else {
                BlockPlayerRequestV2::default()
            };
            let target = req.target_id.low;
            let player = BlockedPlayerV2 {
                account_id: req.target_id,
                battle_tag: None,
                role: req.role.into_iter().collect(),
                privileges: None,
            };
            state
                .user_manager_blocked
                .entry(account_id)
                .or_default()
                .insert(target, player.clone());
            let note = BlockedPlayerAddedNotificationV2 {
                player,
                game_account_id: None,
                account_id: None,
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(user_manager_notify(
                state,
                &session.id,
                account_id,
                method_id::user_manager_notify::ON_BLOCKED_PLAYER_ADDED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::user_manager::BLOCK_PLAYER_FOR_SESSION => {
            let req = if let Some(b) = body {
                BlockPlayerRequestV2::decode(b)?
            } else {
                BlockPlayerRequestV2::default()
            };
            let target = req.target_id.low;
            let player = BlockedPlayerV2 {
                account_id: req.target_id,
                battle_tag: None,
                role: req.role.into_iter().collect(),
                privileges: None,
            };
            state
                .user_manager_session_blocked
                .entry(session.id.clone())
                .or_default()
                .insert(target, player.clone());
            let note = BlockedPlayerAddedNotificationV2 {
                player,
                game_account_id: None,
                account_id: None,
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(user_manager_notify(
                state,
                &session.id,
                account_id,
                method_id::user_manager_notify::ON_BLOCKED_PLAYER_ADDED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::user_manager::UNBLOCK_PLAYER => {
            let req = if let Some(b) = body {
                UnblockPlayerRequestV2::decode(b)?
            } else {
                UnblockPlayerRequestV2::default()
            };
            let target = req.target_id.low;
            let mut removed = None;
            if let Some(m) = state.user_manager_blocked.get(&account_id) {
                removed = m.remove(&target).map(|(_, p)| p);
            }
            if let Some(m) = state.user_manager_session_blocked.get(&session.id)
                && let Some((_, p)) = m.remove(&target)
            {
                removed.get_or_insert(p);
            }
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if let Some(player) = removed {
                let note = BlockedPlayerRemovedNotificationV2 {
                    player,
                    game_account_id: None,
                    account_id: None,
                };
                frames.extend(user_manager_notify(
                    state,
                    &session.id,
                    account_id,
                    method_id::user_manager_notify::ON_BLOCKED_PLAYER_REMOVED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        _ => {
            info!(
                session_id = %session.id,
                method_id, "unknown user_manager method"
            );
            Ok(Vec::new())
        }
    }
}

// --- Report services (v1, v2 legacy, v3) ---

/// ReportService v1 dispatch (`0x7CAF61C9`, G0-G2): SendReport (1) and
/// SubmitReport (2). Reports are acknowledged with NoData; payloads are
/// logged only.
async fn handle_report_v1_service(
    _state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    match method_id {
        method_id::report_v1::SEND_REPORT => {
            let req = if let Some(b) = body {
                SendReportRequest::decode(b)?
            } else {
                SendReportRequest::default()
            };
            info!(
                session_id = %session.id,
                account_id = ?session._account_id,
                report_type = %req.report.report_type,
                attributes = req.report.attribute.len(),
                program = ?req.program,
                "Report v1 SendReport"
            );
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::report_v1::SUBMIT_REPORT => {
            let req = if let Some(b) = body {
                SubmitReportRequest::decode(b)?
            } else {
                SubmitReportRequest::default()
            };
            info!(
                session_id = %session.id,
                account_id = ?session._account_id,
                has_report_type = req.report_type.is_some(),
                program = ?req.program,
                "Report v1 SubmitReport"
            );
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        _ => {
            info!(session_id = %session.id, method_id, "unknown report v1 method");
            Ok(Vec::new())
        }
    }
}

/// ReportService v2 legacy dispatch (`0x3A4218FB`, G0-G3): SubmitReport
/// (1). Acknowledged with NoData; payload logged only.
async fn handle_report_v2_legacy_service(
    _state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    match method_id {
        method_id::report_v2_legacy::SUBMIT_REPORT => {
            let req = if let Some(b) = body {
                SubmitReportRequestV2::decode(b)?
            } else {
                SubmitReportRequestV2::default()
            };
            info!(
                session_id = %session.id,
                account_id = ?session._account_id,
                description = ?req.user_description,
                has_options = req.r#type.is_some(),
                "Report v2 SubmitReport"
            );
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        _ => {
            info!(
                session_id = %session.id,
                method_id, "unknown report v2 legacy method"
            );
            Ok(Vec::new())
        }
    }
}

/// ReportService v3 dispatch (`0xC341E463`, G4-G6): SubmitReport (1).
/// Acknowledged with NoData; payload logged only.
async fn handle_report_v3_service(
    _state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    match method_id {
        method_id::report_v3::SUBMIT_REPORT => {
            let req = if let Some(b) = body {
                SubmitReportRequestV3::decode(b)?
            } else {
                SubmitReportRequestV3::default()
            };
            info!(
                session_id = %session.id,
                account_id = ?session._account_id,
                description = ?req.user_description,
                has_options = req.r#type.is_some(),
                "Report v3 SubmitReport"
            );
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        _ => {
            info!(session_id = %session.id, method_id, "unknown report v3 method");
            Ok(Vec::new())
        }
    }
}

// --- BlockList v1 (v2 game client + desktop) ---

/// BlockListListener push frame (`0xB5DD8A75`, S→C).
fn block_list_listener_frame(method: u32, body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::BLOCK_LIST_LISTENER_V2),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

/// Deliver a BlockListListener notification to `target_account`'s active
/// session when it subscribed (Subscribe, method 1).
fn block_list_notify(
    state: &BgsState,
    caller_session_id: &str,
    target_account: u64,
    method: u32,
    body: &impl prost::Message,
) -> anyhow::Result<Vec<Bytes>> {
    let mut frames = Vec::new();
    let Some(session_id) = state
        .active_accounts
        .get(&target_account)
        .map(|r| r.value().clone())
    else {
        return Ok(frames);
    };
    if !state
        .block_list_subscriptions
        .contains_key(session_id.as_str())
    {
        return Ok(frames);
    }
    let frame = block_list_listener_frame(method, body)?;
    if session_id == caller_session_id {
        frames.push(frame);
    } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
        let _ = tx.send(frame);
    }
    Ok(frames)
}

/// Merge persistent and session-scoped blocks for `session_id`, sorted by
/// blocked account id.
fn block_list_players(state: &BgsState, session_id: &str, account_id: u64) -> Vec<BlockedPlayer> {
    let mut players = std::collections::BTreeMap::new();
    if let Some(m) = state.blocked_players.get(&account_id) {
        for entry in m.iter() {
            players.insert(*entry.key(), entry.value().clone());
        }
    }
    if let Some(m) = state.session_blocked_players.get(session_id) {
        for entry in m.iter() {
            players.insert(*entry.key(), entry.value().clone());
        }
    }
    players.into_values().collect()
}

/// BlockListService dispatch (`0x8E8F5FB0`, G3-G6).
///
/// In-memory per-account persistent block list plus per-session temporary
/// blocks (`BlockPlayerForSession`, cleared on disconnect). Listener
/// pushes go to subscribed sessions of the acting account.
async fn handle_block_list_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "BlockList request before authentication");
        return Ok(Vec::new());
    };
    match method_id {
        method_id::block_list::SUBSCRIBE => {
            state
                .block_list_subscriptions
                .insert(session.id.clone(), ());
            let resp = SubscribeResponseV3 {
                state: Some(BlockListState {
                    player: block_list_players(state, &session.id, account_id),
                }),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::block_list::UNSUBSCRIBE => {
            state.block_list_subscriptions.remove(&session.id);
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::block_list::GET_STATE => {
            let _req = if let Some(b) = body {
                GetStateRequest::decode(b)?
            } else {
                GetStateRequest::default()
            };
            let resp = GetStateResponse {
                state: Some(BlockListState {
                    player: block_list_players(state, &session.id, account_id),
                }),
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::block_list::BLOCK_PLAYER => {
            let req = if let Some(b) = body {
                BlockPlayerRequest::decode(b)?
            } else {
                BlockPlayerRequest::default()
            };
            let target = req.options.as_ref().and_then(|o| o.account_id).unwrap_or(0);
            if target == 0 {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            let now = now_micros();
            let player = BlockedPlayer {
                id: Some(target),
                battle_tag: None,
                creation_time_us: Some(now),
                modified_time_us: Some(now),
            };
            state
                .blocked_players
                .entry(account_id)
                .or_default()
                .insert(target, player.clone());
            let note = BlockedPlayerAddedNotification {
                agent_account_id: Some(account_id),
                player: vec![player],
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(block_list_notify(
                state,
                &session.id,
                account_id,
                method_id::block_list_listener::ON_BLOCKED_PLAYER_ADDED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::block_list::BLOCK_PLAYER_FOR_SESSION => {
            let req = if let Some(b) = body {
                BlockPlayerRequest::decode(b)?
            } else {
                BlockPlayerRequest::default()
            };
            let target = req.options.as_ref().and_then(|o| o.account_id).unwrap_or(0);
            if target == 0 {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            let now = now_micros();
            let player = BlockedPlayer {
                id: Some(target),
                battle_tag: None,
                creation_time_us: Some(now),
                modified_time_us: Some(now),
            };
            state
                .session_blocked_players
                .entry(session.id.clone())
                .or_default()
                .insert(target, player.clone());
            let note = BlockedPlayerAddedNotification {
                agent_account_id: Some(account_id),
                player: vec![player],
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(block_list_notify(
                state,
                &session.id,
                account_id,
                method_id::block_list_listener::ON_BLOCKED_PLAYER_ADDED,
                &note,
            )?);
            Ok(frames)
        }
        method_id::block_list::UNBLOCK_PLAYER => {
            let req = if let Some(b) = body {
                UnblockPlayerRequest::decode(b)?
            } else {
                UnblockPlayerRequest::default()
            };
            let target = req.options.as_ref().and_then(|o| o.account_id).unwrap_or(0);
            if target == 0 {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            }
            let mut removed = false;
            if let Some(m) = state.blocked_players.get(&account_id) {
                removed |= m.remove(&target).is_some();
            }
            if let Some(m) = state.session_blocked_players.get(&session.id) {
                removed |= m.remove(&target).is_some();
            }
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if removed {
                let note = BlockedPlayerRemovedNotification {
                    agent_account_id: Some(account_id),
                    player: vec![UnblockPlayerAssignment { id: Some(target) }],
                };
                frames.extend(block_list_notify(
                    state,
                    &session.id,
                    account_id,
                    method_id::block_list_listener::ON_BLOCKED_PLAYER_REMOVED,
                    &note,
                )?);
            }
            Ok(frames)
        }
        method_id::block_list::PASS_EXTERNAL_BLOCK_LIST => {
            let req = if let Some(b) = body {
                PassExternalBlockListRequest::decode(b)?
            } else {
                PassExternalBlockListRequest::default()
            };
            info!(
                session_id = %session.id,
                count = req.blocked_external_ids.len(),
                "PassExternalBlockList (no external provider configured)"
            );
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        _ => {
            info!(session_id = %session.id, method_id, "unknown block_list method");
            Ok(Vec::new())
        }
    }
}

// --- Notification v2 (v2 game client + desktop) ---

/// NotificationListener push frame (`0x2362BECD`, S→C).
fn notification_listener_frame(method: u32, body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::NOTIFICATION_LISTENER_V2),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

// --- Legacy Notification v1 (G1-G3 + desktop) ---

/// Legacy NotificationListener v1 push frame (`0xE1CB2EA8`, S→C).
/// OnNotificationReceived uses routing key 0x80000001, not the direct
/// listener 0xC0000000 prefix. Body is the v1 `Notification` message.
fn notification_listener_v1_frame(body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method_id::notification_listener_v1::ON_NOTIFICATION_RECEIVED),
        token: 0,
        service_hash: Some(service_hash::NOTIFICATION_LISTENER_V1_LEGACY),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

/// Legacy NotificationService v1 dispatch (`0x0CBE3C43`).
///
/// `SendNotification` (1) is the only method proven by REA (bna
/// `SendNotificationV1` sends a v1 `Notification` and expects an RPC
/// status reply). Subscribe (6)/Unsubscribe (7)/Publish (8) bindings are
/// unproven and intentionally left unimplemented (PLAN §E7).
async fn handle_notification_v1_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(_account_id) = session._account_id else {
        warn!(
            session_id = %session.id,
            "legacy NotificationService request before authentication"
        );
        return Ok(Vec::new());
    };
    match method_id {
        method_id::notification_v1::SEND_NOTIFICATION => {
            let note = if let Some(b) = body {
                NotificationV1::decode(b)?
            } else {
                warn!(
                    session_id = %session.id,
                    "legacy Notification SendNotification with empty body"
                );
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let target = note
                .target_account_id
                .map(|id| id.low)
                .filter(|id| *id != 0);
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if let Some(target) = target
                && let Some(session_id) = state
                    .active_accounts
                    .get(&target)
                    .map(|r| r.value().clone())
            {
                let frame = notification_listener_v1_frame(&note)?;
                if session_id == session.id {
                    frames.push(frame);
                } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
                    let _ = tx.send(frame);
                }
            }
            Ok(frames)
        }
        _ => {
            warn!(
                session_id = %session.id,
                method_id,
                "legacy NotificationService v1 method binding unverified (PLAN §E7); ignoring"
            );
            Ok(Vec::new())
        }
    }
}

/// NotificationService v2 dispatch (`0xF8E1EB98`, G4-G6).
///
/// SendNotification builds the Notification from the authenticated
/// session identity and delivers it to the target account's active
/// session on NotificationListener (`0x2362BECD`). There is no
/// subscribe method on NotificationListener, so delivery does not gate on
/// a subscription.
async fn handle_notification_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "Notification request before authentication");
        return Ok(Vec::new());
    };
    match method_id {
        method_id::notification::SEND_NOTIFICATION => {
            let req = if let Some(b) = body {
                SendNotificationRequest::decode(b)?
            } else {
                SendNotificationRequest::default()
            };
            let Some(opts) = req.options else {
                return Ok(vec![serialize_frame(&resp_header, None)?]);
            };
            let target = opts.target_account_id.unwrap_or(0);
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;
            let notification = Notification {
                r#type: opts.r#type.clone(),
                sender: Some(UserDescriptionV2 {
                    account_id: Some(account_id),
                    battle_tag: session.battle_tag.clone(),
                    full_name: None,
                }),
                target: Some(UserDescriptionV2 {
                    account_id: Some(target),
                    battle_tag: None,
                    full_name: None,
                }),
                attribute: opts.attribute.clone(),
                creation_time_ms: Some(now_ms),
            };
            let note = NotificationReceivedNotification {
                notifications: vec![notification],
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            if target != 0
                && let Some(session_id) = state
                    .active_accounts
                    .get(&target)
                    .map(|r| r.value().clone())
            {
                let frame = notification_listener_frame(
                    method_id::notification_listener::ON_NOTIFICATION_RECEIVED,
                    &note,
                )?;
                if session_id == session.id {
                    frames.push(frame);
                } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
                    let _ = tx.send(frame);
                }
            }
            Ok(frames)
        }
        _ => {
            info!(
                session_id = %session.id,
                method_id, "unknown notification method"
            );
            Ok(Vec::new())
        }
    }
}

// --- Whisper v2 (v2 game client + desktop) ---

/// WhisperListener push frame (`0x62615E21`, S→C).
fn whisper_listener_frame(method: u32, body: &impl prost::Message) -> anyhow::Result<Bytes> {
    let hdr = Header {
        service_id: 1,
        method_id: Some(method),
        token: 0,
        service_hash: Some(service_hash::WHISPER_LISTENER_V2),
        is_response: Some(false),
        ..Default::default()
    };
    serialize_frame(&hdr, Some(&body.encode_to_vec())).map_err(Into::into)
}

/// Deliver a WhisperListener notification to `target_account`'s active
/// session when it subscribed (Subscribe, method 1).
fn whisper_notify(
    state: &BgsState,
    caller_session_id: &str,
    target_account: u64,
    method: u32,
    body: &impl prost::Message,
) -> anyhow::Result<Vec<Bytes>> {
    let mut frames = Vec::new();
    let Some(session_id) = state
        .active_accounts
        .get(&target_account)
        .map(|r| r.value().clone())
    else {
        return Ok(frames);
    };
    if !state
        .whisper_subscriptions
        .contains_key(session_id.as_str())
    {
        return Ok(frames);
    }
    let frame = whisper_listener_frame(method, body)?;
    if session_id == caller_session_id {
        frames.push(frame);
    } else if let Some(tx) = state.push_channels.get(session_id.as_str()) {
        let _ = tx.send(frame);
    }
    Ok(frames)
}

/// Conversation peers for `account_id`, sorted (from stored whispers).
fn whisper_peers(state: &BgsState, account_id: u64) -> Vec<u64> {
    let mut peers = std::collections::BTreeSet::new();
    for entry in state.whispers.iter() {
        let w = entry.value();
        let sender = w.sender_account_id.unwrap_or(0);
        let receiver = w.receiver_account_id.unwrap_or(0);
        if sender == account_id && receiver != 0 && receiver != account_id {
            peers.insert(receiver);
        }
        if receiver == account_id && sender != 0 && sender != account_id {
            peers.insert(sender);
        }
    }
    peers.into_iter().collect()
}

/// WhisperService v2 dispatch (`0xFEE1AA14`, G4-G6).
///
/// In-memory whisper history keyed by generated MessageId.position and
/// per-account view markers. Listener pushes notify subscribed sessions;
/// AdvanceViewTime/AdvanceClearTime/SetTypingIndicator go to the peer's
/// session as receipt / typing indicator.
async fn handle_whisper_service(
    state: &Arc<BgsState>,
    session: &mut BgsSession,
    header: &Header,
    method_id: u32,
    body: Option<&[u8]>,
) -> anyhow::Result<Vec<Bytes>> {
    if header.is_response.unwrap_or(false) {
        return Ok(Vec::new());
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
    let Some(account_id) = session._account_id else {
        warn!(session_id = %session.id, "Whisper request before authentication");
        return Ok(Vec::new());
    };
    match method_id {
        method_id::whisper::SUBSCRIBE => {
            state.whisper_subscriptions.insert(session.id.clone(), ());
            let view = whisper_peers(state, account_id)
                .into_iter()
                .map(|peer| WhisperView {
                    target_account_id: Some(peer),
                    view_marker: state
                        .whisper_view_markers
                        .get(&(account_id, peer))
                        .map(|r| ViewMarker {
                            last_read_time: Some(*r.value()),
                            last_message_time: None,
                        }),
                    target_battle_tag: None,
                })
                .collect();
            let resp = SubscribeResponseV2 { view };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::whisper::UNSUBSCRIBE => {
            state.whisper_subscriptions.remove(&session.id);
            Ok(vec![serialize_frame(&resp_header, None)?])
        }
        method_id::whisper::SEND_WHISPER => {
            let req = if let Some(b) = body {
                SendWhisperRequest::decode(b)?
            } else {
                SendWhisperRequest::default()
            };
            let target = req.target_account_id.unwrap_or(0);
            let opts = req.options.clone().unwrap_or_default();
            let id = state
                .next_whisper_id
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let whisper = Whisper {
                whisper_id: Some(MessageId {
                    epoch: Some(now_secs()),
                    position: Some(id),
                    origin: Some(MessageOrigin::Player as u32),
                    external_message_id: None,
                }),
                sender_account_id: Some(account_id),
                receiver_account_id: Some(target),
                title_id: None,
                content: opts.content.clone(),
                embeds: Vec::new(),
                whisper_type: opts.whisper_type,
            };
            state.whispers.insert(id, whisper.clone());
            let note = WhisperNotification {
                subscriber_account_id: Some(target),
                whisper: Some(whisper.clone()),
                target_battle_tag: session.battle_tag.clone(),
                target_game_account: None,
            };
            let resp = SendWhisperResponse {
                whisper: Some(whisper),
            };
            let mut frames = vec![serialize_frame(&resp_header, Some(&resp.encode_to_vec()))?];
            frames.extend(whisper_notify(
                state,
                &session.id,
                target,
                method_id::whisper_listener::ON_WHISPER,
                &note,
            )?);
            Ok(frames)
        }
        method_id::whisper::GET_WHISPER_HISTORY => {
            let req = if let Some(b) = body {
                GetWhisperHistoryRequest::decode(b)?
            } else {
                GetWhisperHistoryRequest::default()
            };
            let target = req.target_account_id.unwrap_or(0);
            let opts = req.options.unwrap_or_default();
            let mut whispers: Vec<Whisper> = state
                .whispers
                .iter()
                .filter_map(|e| {
                    let w = e.value();
                    let sender = w.sender_account_id.unwrap_or(0);
                    let receiver = w.receiver_account_id.unwrap_or(0);
                    let pair = (sender == account_id && receiver == target)
                        || (sender == target && receiver == account_id);
                    pair.then(|| w.clone())
                })
                .collect();
            if let Some(from) = opts.fetch_from {
                whispers
                    .retain(|w| w.whisper_id.as_ref().and_then(|id| id.epoch).unwrap_or(0) >= from);
            }
            if let Some(until) = opts.fetch_until {
                whispers.retain(|w| {
                    w.whisper_id.as_ref().and_then(|id| id.epoch).unwrap_or(0) <= until
                });
            }
            whispers.sort_by_key(|w| {
                w.whisper_id
                    .as_ref()
                    .and_then(|id| id.position)
                    .unwrap_or(0)
            });
            if opts.order.unwrap_or(0) != EventOrder::EventAscending as i32 {
                whispers.reverse();
            }
            if let Some(max) = opts.max_events {
                whispers.truncate(max as usize);
            }
            let resp = GetWhisperHistoryResponse {
                whispers,
                continuation: None,
            };
            Ok(vec![serialize_frame(
                &resp_header,
                Some(&resp.encode_to_vec()),
            )?])
        }
        method_id::whisper::ADVANCE_VIEW_TIME => {
            let req = if let Some(b) = body {
                AdvanceViewTimeRequest::decode(b)?
            } else {
                AdvanceViewTimeRequest::default()
            };
            let target = req.target_account_id.unwrap_or(0);
            let view_time_us = now_micros();
            state
                .whisper_view_markers
                .insert((account_id, target), view_time_us);
            let note = AdvanceViewTimeNotification {
                subscriber_account_id: Some(target),
                target_account_id: Some(account_id),
                view_time_us: Some(view_time_us),
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(whisper_notify(
                state,
                &session.id,
                target,
                method_id::whisper_listener::ON_ADVANCE_VIEW_TIME,
                &note,
            )?);
            Ok(frames)
        }
        method_id::whisper::ADVANCE_CLEAR_TIME => {
            let req = if let Some(b) = body {
                AdvanceClearTimeRequest::decode(b)?
            } else {
                AdvanceClearTimeRequest::default()
            };
            let target = req.target_account_id.unwrap_or(0);
            let clear_time_us = now_micros();
            let note = AdvanceClearTimeNotification {
                subscriber_account_id: Some(target),
                target_account_id: Some(account_id),
                clear_time_us: Some(clear_time_us),
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(whisper_notify(
                state,
                &session.id,
                target,
                method_id::whisper_listener::ON_ADVANCE_CLEAR_TIME,
                &note,
            )?);
            Ok(frames)
        }
        method_id::whisper::SET_TYPING_INDICATOR => {
            let req = if let Some(b) = body {
                SetTypingIndicatorRequest::decode(b)?
            } else {
                SetTypingIndicatorRequest::default()
            };
            let target = req.target_account_id.unwrap_or(0);
            let note = TypingIndicatorNotification {
                subscriber_account_id: Some(target),
                target_account_id: Some(account_id),
                indicator: req.indicator,
                whisper_type: req.whisper_type,
            };
            let mut frames = vec![serialize_frame(&resp_header, None)?];
            frames.extend(whisper_notify(
                state,
                &session.id,
                target,
                method_id::whisper_listener::ON_TYPING_INDICATOR,
                &note,
            )?);
            Ok(frames)
        }
        _ => {
            info!(session_id = %session.id, method_id, "unknown whisper method");
            Ok(Vec::new())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prost::bytes::BytesMut;
    use tavern_bgs::{
        AcceptInvitationOptions, AcceptInvitationOptionsV2, AddRecentPlayersOptions, Attribute,
        AttributeAssignment, BlockPlayerOptions, ClearRecentPlayersOptions, CreateChannelOptions,
        CreateMemberOptions, InvitationParams, PresenceFieldUpdate, RecentPlayerOptions, Report,
        RoleAssignment, SendInvitationOptionsV2, SendMessageOptions, SendNotificationOptions,
        SendSuggestionOptions, SendWhisperOptions, SubscribeRequest, TimeSeriesId,
        UnblockPlayerOptions, UniqueChannelType, UniqueClubType, Variant, VariantV2, variant_v2,
    };

    /// v2 queue update: AUTHENTICATION_LISTENER_V2 / method 2, body is
    /// `LogonQueueUpdateNotification { state = 1 }` wrapping a
    /// `LogonQueueState` (1.15.9.69722 authentication_listener.proto).
    #[test]
    fn queue_update_frame_v2_shape() {
        let frame = queue_update_frame(Dialect::V2Game, 3, 45, 10).unwrap();
        let mut buf = BytesMut::from(frame.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();

        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::AUTHENTICATION_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::authentication_listener::ON_LOGON_QUEUE_UPDATE_V2)
        );
        assert_eq!(parsed.header.is_response, Some(false));

        let body = parsed.body.expect("v2 queue update must carry a body");
        let note = tavern_bgs::LogonQueueUpdateNotification::decode(body.as_ref()).unwrap();
        let state = note.state.expect("state = 1");
        assert_eq!(state.position, Some(3));
        assert_eq!(state.estimated_queue_exit_time_s, Some(45));
        assert_eq!(state.exit_time_deviation_s, Some(10));
    }

    /// v1 queue update keeps the v1 shape: AUTHENTICATION_CLIENT_V1 /
    /// method 12, `LogonQueueUpdateRequest` fields at the top level.
    #[test]
    fn queue_update_frame_v1_shape() {
        let frame = queue_update_frame(Dialect::V1Game, 2, 30, 10).unwrap();
        let mut buf = BytesMut::from(frame.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();

        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::AUTHENTICATION_CLIENT_V1)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::authentication_listener::ON_LOGON_QUEUE_UPDATE)
        );

        let body = parsed.body.expect("v1 queue update must carry a body");
        let req = LogonQueueUpdateRequest::decode(body.as_ref()).unwrap();
        assert_eq!(req.position, 2);
        assert_eq!(req.estimated_time, 30);
        assert_eq!(req.eta_deviation_in_sec, 10);
    }

    /// Queue end: v2 method 3 / v1 method 13 on the dialect's listener
    /// hash, both `NoData` (no body). The end frame must not hardcode the
    /// v1 listener hash for v2 sessions.
    #[test]
    fn queue_end_frames_are_nodata_per_dialect() {
        let v2 = queue_end_frame(Dialect::V2Game).unwrap();
        let mut buf = BytesMut::from(v2.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::AUTHENTICATION_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::authentication_listener::ON_LOGON_QUEUE_END_V2)
        );
        assert!(parsed.body.is_none());

        let v1 = queue_end_frame(Dialect::V1Game).unwrap();
        let mut buf = BytesMut::from(v1.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::AUTHENTICATION_CLIENT_V1)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::authentication_listener::ON_LOGON_QUEUE_END)
        );
        assert!(parsed.body.is_none());
    }

    /// Session-queue notifications ride SessionListener (0xBCA72135) methods
    /// 5/6 — REA: bna `BattleNetSessions::RegisterServices` registers the
    /// session-queue lambdas there, not on the logon-queue listener.
    #[test]
    fn session_queue_frames_use_session_listener() {
        let upd = session_queue_update_frame(3).unwrap();
        let mut buf = BytesMut::from(upd.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::SESSION_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::session_listener::ON_SESSION_QUEUE_UPDATED)
        );
        let note = SessionQueueUpdatedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.position, Some(3));
        assert!(note.avg_creation_time_ms.is_none());
        assert!(note.queued_time_ms.is_none());

        let end = session_queue_end_frame(0).unwrap();
        let mut buf = BytesMut::from(end.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::SESSION_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::session_listener::ON_SESSION_QUEUE_END)
        );
        let note = SessionQueueEndNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.status, Some(0));
    }

    /// A dequeued session-queue entry delivers the SessionListener queue-end
    /// followed by its precomputed completion frames. Restores do not
    /// consume a login slot, so `active_logins` is untouched.
    #[tokio::test]
    async fn dequeue_session_queue_entry_sends_end_and_completion() {
        let mut arc = session_test_state();
        {
            let s: &mut BgsState = Arc::get_mut(&mut arc).unwrap();
            s.max_logins = 1;
        }
        let state = arc;
        state
            .active_logins
            .store(1, std::sync::atomic::Ordering::Release);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.push_channels.insert("s1".to_string(), tx);
        let marker_a = session_queue_update_frame(1).unwrap();
        let marker_b = session_queue_update_frame(2).unwrap();
        state.login_queue.lock().unwrap().push_back(QueueEntry {
            push_tx: state.push_channels.get("s1").unwrap().value().clone(),
            session_id: "s1".to_string(),
            dialect: Dialect::V2Desktop,
            session_queue: true,
            completion_frames: vec![marker_a.clone(), marker_b.clone()],
        });

        dequeue_next(&state);

        let end = rx.try_recv().expect("queue end frame");
        let mut buf = BytesMut::from(end.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::SESSION_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::session_listener::ON_SESSION_QUEUE_END)
        );
        assert_eq!(rx.try_recv().unwrap(), marker_a);
        assert_eq!(rx.try_recv().unwrap(), marker_b);
        assert!(rx.try_recv().is_err());
        assert_eq!(
            state
                .active_logins
                .load(std::sync::atomic::Ordering::Acquire),
            1
        );
    }

    /// A queued desktop restore completes on dequeue: SessionListener queue
    /// update on enqueue (no premature RPC response), then queue end +
    /// RestoreSessionResponse + OnSessionCreated on dequeue. Requires a live
    /// database.
    #[tokio::test]
    async fn queued_restore_completes_on_dequeue() {
        let Some(url) = std::env::var("DATABASE_URL")
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
        else {
            eprintln!("skipping: DATABASE_URL not set");
            return;
        };
        let pool = tavern_db::connect(&url).await.expect("connect");
        tavern_db::run_migrations(&pool).await.expect("migrate");

        let mut arc = session_test_state();
        {
            let s: &mut BgsState = Arc::get_mut(&mut arc).unwrap();
            s.db = pool.clone();
            s.max_logins = 1;
        }
        let state = arc;
        state
            .active_logins
            .store(1, std::sync::atomic::Ordering::Release);

        let (account_id,): (i64,) =
            sqlx::query_as("INSERT INTO accounts (email) VALUES ($1) RETURNING id")
                .bind(format!(
                    "queue-restore-{}@example.com",
                    uuid::Uuid::new_v4()
                ))
                .fetch_one(&pool)
                .await
                .expect("insert account");
        let key = [7u8; 64];
        tavern_db::bgs_sessions::insert(
            &pool,
            &[9u8; 16],
            account_id,
            "Queue#1",
            Some(1),
            Some("X86"),
            Some("enUS"),
            Some(&key),
        )
        .await
        .expect("insert session");

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.push_channels.insert("s1".to_string(), tx);
        let mut session = BgsSession::new("s1".to_string(), Transport::WebSocket);
        session.dialect = Some(Dialect::V2Desktop);

        let req = RestoreSessionRequest {
            identity: None,
            session_key: Some(key.to_vec()),
            options: None,
            state_options: None,
        };
        let header = Header {
            service_id: 1,
            method_id: Some(method_id::session::RESTORE_SESSION),
            token: 0,
            service_hash: Some(service_hash::SESSION_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        };
        let frames =
            handle_restore_session(&state, &mut session, &header, Some(&req.encode_to_vec()))
                .await
                .unwrap();
        // No premature RPC response: the deferred RestoreSessionResponse is
        // the single response to this request, delivered on dequeue.
        assert!(frames.is_empty());
        assert!(session.queued);
        assert!(session.authenticated);

        // Enqueue notification: SessionListener.OnSessionQueueUpdated.
        let upd = rx.try_recv().expect("queue update frame");
        let mut buf = BytesMut::from(upd.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::SESSION_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::session_listener::ON_SESSION_QUEUE_UPDATED)
        );
        let note = SessionQueueUpdatedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.position, Some(1));

        // The entry holds its precomputed completion frames.
        {
            let q = state.login_queue.lock().unwrap();
            assert_eq!(q.len(), 1);
            assert!(q[0].session_queue);
            assert_eq!(q[0].completion_frames.len(), 2);
        }

        // A slot frees up: dequeue delivers queue end + response + created.
        state
            .active_logins
            .store(0, std::sync::atomic::Ordering::Release);
        dequeue_next(&state);

        let end = rx.try_recv().expect("queue end frame");
        let mut buf = BytesMut::from(end.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::SESSION_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::session_listener::ON_SESSION_QUEUE_END)
        );

        let resp = rx.try_recv().expect("RestoreSessionResponse");
        let mut buf = BytesMut::from(resp.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(parsed.header.is_response, Some(true));
        assert_eq!(parsed.header.status, Some(0));
        let rsp = RestoreSessionResponse::decode(parsed.body.unwrap()).unwrap();
        let sid = rsp.session_id.expect("session id");
        assert_eq!(sid.account_id, Some(account_id as u64));

        let created = rx.try_recv().expect("OnSessionCreated");
        let mut buf = BytesMut::from(created.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::SESSION_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::session_listener::ON_SESSION_CREATED)
        );
        let note = SessionCreatedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.session_key.unwrap().key.unwrap(), key.to_vec());
        assert!(rx.try_recv().is_err());
        // Restores do not consume a login slot.
        assert_eq!(
            state
                .active_logins
                .load(std::sync::atomic::Ordering::Acquire),
            0
        );
    }

    fn session_test_state() -> Arc<BgsState> {
        Arc::new(BgsState {
            active_logins: std::sync::atomic::AtomicU64::new(0),
            max_logins: 5000,
            login_queue: std::sync::Mutex::new(std::collections::VecDeque::new()),
            push_channels: dashmap::DashMap::new(),
            active_accounts: dashmap::DashMap::new(),
            presence_state: dashmap::DashMap::new(),
            presence_subscriptions: dashmap::DashMap::new(),
            friends: dashmap::DashMap::new(),
            friend_invitations: dashmap::DashMap::new(),
            friend_labels: dashmap::DashMap::new(),
            friends_subscriptions: dashmap::DashMap::new(),
            next_friend_invitation_id: std::sync::atomic::AtomicU64::new(1),
            next_friend_label_id: std::sync::atomic::AtomicU64::new(1),
            friends_v1: dashmap::DashMap::new(),
            friend_invitations_v1: dashmap::DashMap::new(),
            friends_v1_subscriptions: dashmap::DashMap::new(),
            next_friend_v1_invitation_id: std::sync::atomic::AtomicU64::new(1),
            whispers: dashmap::DashMap::new(),
            whisper_subscriptions: dashmap::DashMap::new(),
            next_whisper_id: std::sync::atomic::AtomicU64::new(1),
            whisper_view_markers: dashmap::DashMap::new(),
            blocked_players: dashmap::DashMap::new(),
            session_blocked_players: dashmap::DashMap::new(),
            block_list_subscriptions: dashmap::DashMap::new(),
            user_manager_blocked: dashmap::DashMap::new(),
            user_manager_session_blocked: dashmap::DashMap::new(),
            user_manager_recent: dashmap::DashMap::new(),
            user_manager_subscriptions: dashmap::DashMap::new(),
            presence_v1_fields: dashmap::DashMap::new(),
            presence_v1_subscriptions: dashmap::DashMap::new(),
            diag_vars: dashmap::DashMap::new(),
            recent_players: dashmap::DashMap::new(),
            recent_players_subscriptions: dashmap::DashMap::new(),
            channels: dashmap::DashMap::new(),
            channel_messages: dashmap::DashMap::new(),
            channel_subscriptions: dashmap::DashMap::new(),
            channel_membership_subscriptions: dashmap::DashMap::new(),
            channel_invitations: dashmap::DashMap::new(),
            next_channel_id: std::sync::atomic::AtomicU32::new(1),
            next_channel_invitation_id: std::sync::atomic::AtomicU64::new(1),
            clubs: dashmap::DashMap::new(),
            club_members: dashmap::DashMap::new(),
            club_invitations: dashmap::DashMap::new(),
            club_shared_settings: dashmap::DashMap::new(),
            club_mention_view: dashmap::DashMap::new(),
            club_stream_mentions: dashmap::DashMap::new(),
            club_membership_subscriptions: dashmap::DashMap::new(),

            club_details: dashmap::DashMap::new(),
            club_streams: dashmap::DashMap::new(),
            club_stream_messages: dashmap::DashMap::new(),
            club_member_roles: dashmap::DashMap::new(),
            club_member_states: dashmap::DashMap::new(),
            club_bans: dashmap::DashMap::new(),
            club_tickets: dashmap::DashMap::new(),
            club_suggestions: dashmap::DashMap::new(),
            club_settings: dashmap::DashMap::new(),
            club_subscriptions: dashmap::DashMap::new(),
            next_club_id: std::sync::atomic::AtomicU64::new(1),
            next_club_stream_id: std::sync::atomic::AtomicU64::new(1),
            next_club_message_id: std::sync::atomic::AtomicU64::new(1),
            next_club_invitation_id: std::sync::atomic::AtomicU64::new(1),
            next_club_suggestion_id: std::sync::atomic::AtomicU64::new(1),
            next_club_ticket_id: std::sync::atomic::AtomicU64::new(1),
            realm_ip: "127.0.0.1".to_string(),
            realm_port: 8085,
            web_login_base_url: "http://127.0.0.1:8080".to_string(),
            db: sqlx::PgPool::connect_lazy("postgres://localhost/test").unwrap(),
        })
    }

    /// The SessionListener push targets 0xBCA72135 with the v2 listener
    /// method ids (bna 2.50.6 session_listener.proto).
    #[test]
    fn session_listener_frame_targets_v2_hash() {
        let mut session = BgsSession::new("sess-1".to_string(), Transport::Tcp);
        session._account_id = Some(42);
        session.session_key = Some([7u8; 64]);
        let sid = build_session_id(&session, None);
        let note = session_created_notification(&session, &sid);
        let frame =
            session_listener_frame(method_id::session_listener::ON_SESSION_CREATED, &note).unwrap();
        let mut buf = BytesMut::from(frame.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();

        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::SESSION_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::session_listener::ON_SESSION_CREATED)
        );
        assert_eq!(parsed.header.is_response, Some(false));

        let body = parsed.body.expect("notification carries a body");
        let decoded = tavern_bgs::SessionCreatedNotification::decode(body.as_ref()).unwrap();
        assert_eq!(decoded.status, None, "status meaning is unproven");
        let key = decoded.session_key.expect("session key issued");
        assert_eq!(key.key.as_deref(), Some(&[7u8; 64][..]));
        assert_eq!(decoded.session_id.unwrap().account_id, Some(42));
    }

    /// RestoreSessionRequest carries identity + session_key (bna 2.50.6
    /// session_service.proto) — not the SessionId body the old handler
    /// decoded. The handle is the v2 varint GameAccountHandle.
    #[test]
    fn restore_session_request_uses_bna_shape() {
        let req = tavern_bgs::RestoreSessionRequest {
            identity: Some(tavern_bgs::IdentityV2 {
                account: Some(42),
                game_account: Some(GameAccountHandleV2 {
                    id: Some(1001),
                    title_id: Some(0x00576F57),
                    region: Some(1),
                }),
            }),
            session_key: Some(b"key-bytes".to_vec()),
            options: None,
            state_options: None,
        };
        let mut buf = Vec::new();
        req.encode(&mut buf).unwrap();
        let decoded = tavern_bgs::RestoreSessionRequest::decode(buf.as_slice()).unwrap();
        let identity = decoded.identity.expect("identity = 1");
        assert_eq!(identity.account, Some(42));
        let handle = identity.game_account.expect("game_account = 2");
        assert_eq!(handle.id, Some(1001));
        assert_eq!(handle.title_id, Some(0x00576F57));
        assert_eq!(decoded.session_key.as_deref(), Some(&b"key-bytes"[..]));
    }

    /// DestroySession returns a NoData response frame (empty body, not
    /// an empty frame list) plus the OnSessionDestroyed push.
    #[tokio::test]
    async fn destroy_session_returns_nodata_and_push() {
        let state = session_test_state();
        let mut session = BgsSession::new("sess-1".to_string(), Transport::Tcp);
        session._account_id = Some(42);
        let header = Header {
            service_id: 1,
            method_id: Some(method_id::session::DESTROY_SESSION),
            token: 0,
            service_hash: Some(service_hash::SESSION_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        };
        let frames = handle_destroy_session(&state, &mut session, &header, None)
            .await
            .unwrap();
        assert_eq!(frames.len(), 2);

        let mut buf = BytesMut::from(frames[0].as_ref());
        let resp = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(resp.header.is_response, Some(true));
        assert_eq!(resp.header.status, Some(0));
        assert!(resp.body.is_none(), "DestroySession returns NoData");

        let mut buf = BytesMut::from(frames[1].as_ref());
        let push = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            push.header.service_hash,
            Some(service_hash::SESSION_LISTENER_V2)
        );
        assert_eq!(
            push.header.method_id,
            Some(method_id::session_listener::ON_SESSION_DESTROYED)
        );
        let body = push.body.expect("destroyed notification carries a body");
        let note = tavern_bgs::SessionDestroyedNotification::decode(body.as_ref()).unwrap();
        assert_eq!(note.session_id.unwrap().account_id, Some(42));
    }

    /// CreateSession responds with the v2 SessionVariables and pushes
    /// OnSessionCreated carrying the issued session key.
    #[tokio::test]
    async fn create_session_issues_key_and_pushes() {
        let state = session_test_state();
        let mut session = BgsSession::new("sess-1".to_string(), Transport::Tcp);
        session._account_id = Some(42);
        session.session_key = Some([9u8; 64]);
        let req = CreateSessionRequest {
            game_account: Some(GameAccountHandleV2 {
                id: Some(1001),
                title_id: Some(0x00576F57),
                region: Some(1),
            }),
            options: None,
        };
        let mut body = Vec::new();
        req.encode(&mut body).unwrap();
        let header = Header {
            service_id: 1,
            method_id: Some(method_id::session::CREATE_SESSION),
            token: 0,
            service_hash: Some(service_hash::SESSION_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        };
        let frames = handle_create_session(&state, &mut session, &header, Some(&body))
            .await
            .unwrap();
        assert_eq!(frames.len(), 2);

        let mut buf = BytesMut::from(frames[0].as_ref());
        let resp = parse_frame(&mut buf).unwrap().unwrap();
        let body = resp.body.expect("response carries a body");
        let decoded = CreateSessionResponse::decode(body.as_ref()).unwrap();
        let vars = decoded.variables.expect("variables = 2");
        assert_eq!(vars.creation_timeout_s, Some(30));
        assert_eq!(vars.recommended_mark_alive_interval_s, Some(60));
        assert_eq!(vars.max_mark_alive_interval_s, Some(120));
        let sid = decoded.session_id.expect("session_id = 1");
        assert_eq!(sid.account_id, Some(42));
        assert_eq!(sid.instance_id.as_deref(), Some("sess-1"));

        let mut buf = BytesMut::from(frames[1].as_ref());
        let push = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            push.header.service_hash,
            Some(service_hash::SESSION_LISTENER_V2)
        );
        assert_eq!(
            push.header.method_id,
            Some(method_id::session_listener::ON_SESSION_CREATED)
        );
        let body = push.body.expect("created notification carries a body");
        let note = tavern_bgs::SessionCreatedNotification::decode(body.as_ref()).unwrap();
        let key = note.session_key.expect("session key issued");
        assert_eq!(key.key.as_deref(), Some(&[9u8; 64][..]));
    }

    /// GetGameTimeRemainingInfoResponse wraps the inner message at
    /// field 1 (1.13.2 and 1.14.4 descriptors agree); the pre-C1
    /// top-level scalars matched no descriptor.
    #[test]
    fn game_time_remaining_info_is_wrapped() {
        let resp = GetGameTimeRemainingInfoResponse {
            game_time_remaining_info: Some(tavern_bgs::GameTimeRemainingInfo {
                minutes_remaining: Some(42),
                parental_daily_minutes_remaining: None,
                parental_weekly_minutes_remaining: None,
                seconds_remaining_until_kick: None,
            }),
        };
        let mut buf = Vec::new();
        resp.encode(&mut buf).unwrap();
        // field 1 (message, wire type 2) -> 0x0a, length 2, then the
        // inner minutes_remaining (field 1, varint) -> 0x08 0x2a.
        assert_eq!(buf, vec![0x0a, 0x02, 0x08, 42]);
        let decoded = GetGameTimeRemainingInfoResponse::decode(buf.as_slice()).unwrap();
        assert_eq!(
            decoded.game_time_remaining_info.unwrap().minutes_remaining,
            Some(42)
        );
    }

    /// GetGameSessionInfoResponse carries session_info at field 2 (not
    /// 1); an empty GameSessionInfo encodes as field 2, length 0.
    #[test]
    fn game_session_info_response_uses_field_2() {
        let resp = GetGameSessionInfoResponse {
            session_info: Some(GameSessionInfo::default()),
        };
        let mut buf = Vec::new();
        resp.encode(&mut buf).unwrap();
        assert_eq!(buf, vec![0x12, 0x00]);
    }

    /// v1 AccountInfo field 1 is battle_tag (string, wire type 2); the
    /// v2 AccountInfoV2 field 1 is account_id (varint). The two
    /// messages must not be confused on the wire.
    #[test]
    fn account_info_v1_and_v2_field_1_differ() {
        let v1 = tavern_bgs::AccountInfo {
            battle_tag: Some("tag".to_string()),
            ..Default::default()
        };
        let mut buf = Vec::new();
        v1.encode(&mut buf).unwrap();
        assert_eq!(buf, vec![0x0a, 0x03, b't', b'a', b'g']);

        let v2 = tavern_bgs::AccountInfoV2 {
            account_id: Some(1),
            ..Default::default()
        };
        let mut buf = Vec::new();
        v2.encode(&mut buf).unwrap();
        assert_eq!(buf, vec![0x08, 0x01]);
    }

    /// GetTitleIcons (Resources 2, 1.14.4+) gets a response frame with
    /// an empty title-icon list (the default response encodes to zero
    /// bytes); other Resources methods get no frame.
    #[tokio::test]
    async fn resources_title_icons_empty_response() {
        let session = BgsSession::new("sess-1".to_string(), Transport::Tcp);
        let header = Header {
            service_id: 1,
            method_id: Some(method_id::resources::GET_TITLE_ICONS),
            token: 0,
            service_hash: Some(service_hash::RESOURCES_V1),
            is_response: Some(false),
            ..Default::default()
        };
        let frames = handle_resources_service(
            &session,
            &header,
            method_id::resources::GET_TITLE_ICONS,
            None,
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(parsed.header.is_response, Some(true));
        assert_eq!(parsed.header.status, Some(0));
        assert!(
            parsed.body.is_none(),
            "empty title-icon list encodes to no body bytes"
        );

        let req = ContentHandleRequest {
            program: 0x576f57,
            stream: 1,
            version: None,
        };
        let frames = handle_resources_service(
            &session,
            &header,
            method_id::resources::GET_CONTENT_HANDLE,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let handle = ContentHandle::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(handle.region, 0);
        assert_eq!(handle.usage, 0);
        assert!(handle.hash.is_empty());
    }

    fn presence_header(method: u32) -> Header {
        Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::PRESENCE_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        }
    }

    fn key(group: u32, field: u32) -> PresenceFieldKey {
        PresenceFieldKey {
            title_id: Some(0),
            group: Some(group),
            field: Some(field),
            unique_id: None,
        }
    }

    /// PresenceService v2: Update stores fields and Query returns them
    /// (empty keys = all fields; a key filter and since_us narrow it).
    #[tokio::test]
    async fn presence_update_then_query_roundtrip() {
        let state = session_test_state();
        let mut session = BgsSession::new("sess-1".to_string(), Transport::Tcp);
        session._account_id = Some(42);

        let update = UpdateRequest {
            updates: vec![PresenceFieldUpdate {
                key: Some(key(0, 2)),
                value: Some(VariantV2 {
                    r#type: Some(variant_v2::Type::StringValue("Tester#1001".into())),
                }),
                delete: None,
            }],
        };
        let frames = handle_presence_service(
            &state,
            &mut session,
            &presence_header(method_id::presence::UPDATE),
            method_id::presence::UPDATE,
            Some(&update.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(parsed.header.is_response, Some(true));
        assert_eq!(parsed.header.status, Some(0));

        let query = QueryRequest {
            account_id: Some(42),
            query_behavior: None,
            keys: vec![],
            since_us: None,
        };
        let frames = handle_presence_service(
            &state,
            &mut session,
            &presence_header(method_id::presence::QUERY),
            method_id::presence::QUERY,
            Some(&query.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = QueryResponse::decode(parsed.body.unwrap_or_default()).unwrap();
        assert_eq!(resp.states.len(), 1);
        let st = &resp.states[0];
        assert_eq!(st.account_id, Some(42));
        assert_eq!(st.fields.len(), 1);
        assert_eq!(st.fields[0].key, Some(key(0, 2)));
        assert_eq!(
            st.fields[0].value,
            Some(VariantV2 {
                r#type: Some(variant_v2::Type::StringValue("Tester#1001".into())),
            })
        );

        // Filter on a different group returns no states.
        let query = QueryRequest {
            account_id: Some(42),
            query_behavior: None,
            keys: vec![key(1, 2)],
            since_us: None,
        };
        let frames = handle_presence_service(
            &state,
            &mut session,
            &presence_header(method_id::presence::QUERY),
            method_id::presence::QUERY,
            Some(&query.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = QueryResponse::decode(parsed.body.unwrap_or_default()).unwrap();
        assert!(resp.states.is_empty());
    }

    /// PresenceService v2: subscribers receive OnPresenceStateUpdated on
    /// the PresenceListener hash (`0xF4729709`, method 1) when the
    /// subscribed account publishes an update.
    #[tokio::test]
    async fn presence_update_pushes_to_subscriber() {
        let state = session_test_state();
        let mut publisher = BgsSession::new("sess-1".to_string(), Transport::Tcp);
        publisher._account_id = Some(42);
        let mut subscriber = BgsSession::new("sess-2".to_string(), Transport::Tcp);
        subscriber._account_id = Some(7);
        state.active_accounts.insert(42, "sess-1".to_string());
        state.active_accounts.insert(7, "sess-2".to_string());
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        state.push_channels.insert("sess-2".to_string(), tx);

        let subscribe = BatchSubscribeRequest {
            account_ids: vec![42],
        };
        let frames = handle_presence_service(
            &state,
            &mut subscriber,
            &presence_header(method_id::presence::BATCH_SUBSCRIBE),
            method_id::presence::BATCH_SUBSCRIBE,
            Some(&subscribe.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);

        let update = UpdateRequest {
            updates: vec![PresenceFieldUpdate {
                key: Some(key(0, 0)),
                value: Some(VariantV2 {
                    r#type: Some(variant_v2::Type::UintValue(1)),
                }),
                delete: None,
            }],
        };
        let frames = handle_presence_service(
            &state,
            &mut publisher,
            &presence_header(method_id::presence::UPDATE),
            method_id::presence::UPDATE,
            Some(&update.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);

        let pushed = rx.try_recv().expect("subscriber got a push frame");
        let mut buf = BytesMut::from(pushed.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::PRESENCE_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::presence_listener::ON_PRESENCE_STATE_UPDATED)
        );
        assert_eq!(parsed.header.is_response, Some(false));
        let note = PresenceStateUpdatedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.subscriber_id, Some(7));
        assert_eq!(note.states.len(), 1);
        assert_eq!(note.states[0].account_id, Some(42));
        assert_eq!(note.states[0].fields.len(), 1);
    }

    /// PresenceService v2: BatchSubscribe returns NoData plus an initial
    /// OnPresenceStateUpdated snapshot for subscribed accounts that have
    /// stored fields. Accounts with no fields are omitted.
    #[tokio::test]
    async fn presence_batch_subscribe_pushes_initial_state() {
        let state = session_test_state();
        let mut publisher = BgsSession::new("sess-1".to_string(), Transport::Tcp);
        publisher._account_id = Some(42);
        let mut subscriber = BgsSession::new("sess-2".to_string(), Transport::Tcp);
        subscriber._account_id = Some(7);
        state.active_accounts.insert(42, "sess-1".to_string());
        state.active_accounts.insert(7, "sess-2".to_string());

        let update = UpdateRequest {
            updates: vec![PresenceFieldUpdate {
                key: Some(key(0, 0)),
                value: Some(VariantV2 {
                    r#type: Some(variant_v2::Type::UintValue(1)),
                }),
                delete: None,
            }],
        };
        handle_presence_service(
            &state,
            &mut publisher,
            &presence_header(method_id::presence::UPDATE),
            method_id::presence::UPDATE,
            Some(&update.encode_to_vec()),
        )
        .await
        .unwrap();

        let subscribe = BatchSubscribeRequest {
            account_ids: vec![42, 99],
        };
        let frames = handle_presence_service(
            &state,
            &mut subscriber,
            &presence_header(method_id::presence::BATCH_SUBSCRIBE),
            method_id::presence::BATCH_SUBSCRIBE,
            Some(&subscribe.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(parsed.header.is_response, Some(true));

        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::PRESENCE_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::presence_listener::ON_PRESENCE_STATE_UPDATED)
        );
        let note = PresenceStateUpdatedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.subscriber_id, Some(7));
        assert_eq!(note.states.len(), 1);
        assert_eq!(note.states[0].account_id, Some(42));
        assert_eq!(note.states[0].fields.len(), 1);
    }

    fn friends_header(method: u32) -> Header {
        Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::FRIENDS_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        }
    }

    fn friends_state_with_sessions() -> (
        Arc<BgsState>,
        BgsSession,
        BgsSession,
        tokio::sync::mpsc::UnboundedReceiver<Bytes>,
    ) {
        let state = session_test_state();
        let mut a = BgsSession::new("sess-a".to_string(), Transport::Tcp);
        a._account_id = Some(42);
        a.battle_tag = Some("Tester#1001".to_string());
        let mut b = BgsSession::new("sess-b".to_string(), Transport::Tcp);
        b._account_id = Some(7);
        b.battle_tag = Some("Friend#7".to_string());
        state.active_accounts.insert(42, "sess-a".to_string());
        state.active_accounts.insert(7, "sess-b".to_string());
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        state.push_channels.insert("sess-b".to_string(), tx);
        (state, a, b, rx)
    }

    /// Friends v2: invite → accept → friend list → remove, with listener
    /// notifications delivered to subscribed sessions.
    #[tokio::test]
    async fn friends_invitation_accept_and_remove_flow() {
        let (state, mut a, mut b, mut b_rx) = friends_state_with_sessions();

        // Both subscribe to FriendsListener notifications.
        for s in [&mut a, &mut b] {
            let frames = handle_friends_service(
                &state,
                s,
                &friends_header(method_id::friends::SUBSCRIBE),
                method_id::friends::SUBSCRIBE,
                None,
            )
            .await
            .unwrap();
            assert_eq!(frames.len(), 1);
        }

        // A invites B by account id.
        let invite = SendInvitationRequestV2 {
            target: Some(SendInvitationTarget {
                name: None,
                r#type: Some(tavern_bgs::send_invitation_target::Type::AccountId(7)),
            }),
            options: Some(SendInvitationOptionsV2 {
                level: Some(2),
                note: Some("hi".to_string()),
                ..Default::default()
            }),
        };
        let frames = handle_friends_service(
            &state,
            &mut a,
            &friends_header(method_id::friends::SEND_INVITATION),
            method_id::friends::SEND_INVITATION,
            Some(&invite.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2, "NoData response + own SentInvitationAdded");

        // B got the ReceivedInvitationAdded push on the FriendsListener hash.
        let pushed = b_rx.try_recv().expect("B got ReceivedInvitationAdded");
        let mut buf = BytesMut::from(pushed.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::FRIENDS_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::friends_listener::ON_RECEIVED_INVITATION_ADDED)
        );
        let note = ReceivedInvitationAddedNotificationV2::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.agent_account_id, Some(7));
        let inv_id = note.invitations[0].id.unwrap();
        assert_eq!(note.invitations[0].level, Some(2));

        // B sees the pending invitation.
        let frames = handle_friends_service(
            &state,
            &mut b,
            &friends_header(method_id::friends::GET_RECEIVED_INVITATIONS),
            method_id::friends::GET_RECEIVED_INVITATIONS,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetReceivedInvitationsResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.invitations.len(), 1);
        assert_eq!(resp.invitations[0].id, Some(inv_id));

        // B accepts.
        let accept = AcceptInvitationRequestV2 {
            invitation_id: Some(inv_id),
            options: Some(AcceptInvitationOptionsV2 { level: Some(2) }),
        };
        let frames = handle_friends_service(
            &state,
            &mut b,
            &friends_header(method_id::friends::ACCEPT_INVITATION),
            method_id::friends::ACCEPT_INVITATION,
            Some(&accept.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(frames.len() >= 3, "response + pushes");

        // Both sides have the friend.
        for (s, expected) in [(&mut a, 7u64), (&mut b, 42u64)] {
            let frames = handle_friends_service(
                &state,
                s,
                &friends_header(method_id::friends::GET_FRIENDS),
                method_id::friends::GET_FRIENDS,
                None,
            )
            .await
            .unwrap();
            let mut buf = BytesMut::from(frames[0].as_ref());
            let parsed = parse_frame(&mut buf).unwrap().unwrap();
            let resp = GetFriendsResponse::decode(parsed.body.unwrap()).unwrap();
            assert_eq!(resp.friends.len(), 1);
            assert_eq!(resp.friends[0].id, Some(expected));
        }
        // The v2 accept also populates the v1 friend maps.
        assert!(state.friends_v1.get(&42).unwrap().contains_key(&7));
        assert!(state.friends_v1.get(&7).unwrap().contains_key(&42));

        // IsFriend reflects the friendship.
        let check = IsFriendRequest {
            target_account_id: Some(7),
        };
        let frames = handle_friends_service(
            &state,
            &mut a,
            &friends_header(method_id::friends::IS_FRIEND),
            method_id::friends::IS_FRIEND,
            Some(&check.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = IsFriendResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.result, Some(true));

        // A removes the friend.
        let remove = RemoveFriendRequestV2 {
            target_account_id: Some(7),
        };
        handle_friends_service(
            &state,
            &mut a,
            &friends_header(method_id::friends::REMOVE_FRIEND),
            method_id::friends::REMOVE_FRIEND,
            Some(&remove.encode_to_vec()),
        )
        .await
        .unwrap();
        let frames = handle_friends_service(
            &state,
            &mut a,
            &friends_header(method_id::friends::GET_FRIENDS),
            method_id::friends::GET_FRIENDS,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let raw = parsed.body.unwrap_or_default();
        let resp = GetFriendsResponse::decode(raw).unwrap_or_default();
        assert!(resp.friends.is_empty());
        assert!(
            state
                .friends_v1
                .get(&42)
                .is_none_or(|m| !m.contains_key(&7))
        );
        assert!(
            state
                .friends_v1
                .get(&7)
                .is_none_or(|m| !m.contains_key(&42))
        );
    }

    /// Friends v1 and v2 share one graph: a v1 friendship is visible to
    /// v2 queries (and updates propagate), and v2 removal removes it from v1.
    #[tokio::test]
    async fn friends_cross_version_graph_is_shared() {
        let (state, mut a, mut _b, _b_rx) = friends_state_with_sessions();
        let create = CreateFriendshipRequest {
            target_id: Some(account_entity_id(7)),
            ..Default::default()
        };
        handle_friends_v1_service(
            &state,
            &mut a,
            &friends_v1_header(method_id::friends_v1::CREATE_FRIENDSHIP),
            method_id::friends_v1::CREATE_FRIENDSHIP,
            Some(&create.encode_to_vec()),
        )
        .await
        .unwrap();

        // v1 create is visible through v2 GetFriends/IsFriend.
        let frames = handle_friends_service(
            &state,
            &mut a,
            &friends_header(method_id::friends::GET_FRIENDS),
            method_id::friends::GET_FRIENDS,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetFriendsResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.friends.len(), 1);
        assert_eq!(resp.friends[0].id, Some(7));

        // v1 attribute update is mirrored into the v2 view.
        let update = UpdateFriendStateRequest {
            target_id: account_entity_id(7),
            attribute: vec![Attribute {
                name: "note".to_string(),
                value: Variant {
                    string_value: Some("hello".to_string()),
                    ..Default::default()
                },
            }],
            ..Default::default()
        };
        handle_friends_v1_service(
            &state,
            &mut a,
            &friends_v1_header(method_id::friends_v1::UPDATE_FRIEND_STATE),
            method_id::friends_v1::UPDATE_FRIEND_STATE,
            Some(&update.encode_to_vec()),
        )
        .await
        .unwrap();
        let v2_friend = state
            .friends
            .get(&42)
            .unwrap()
            .get(&7)
            .unwrap()
            .value()
            .clone();
        assert_eq!(v2_friend.attributes.len(), 1);
        assert_eq!(v2_friend.attributes[0].name.as_deref(), Some("note"));
        assert_eq!(
            v2_friend.attributes[0].value,
            Some(VariantV2 {
                r#type: Some(variant_v2::Type::StringValue("hello".to_string())),
            })
        );

        // v2 attribute update is mirrored into the v1 view.
        let update_v2 = UpdateFriendStateRequestV2 {
            target_account_id: Some(7),
            options: Some(UpdateFriendStateOptions {
                attributes: vec![AttributeV2 {
                    name: Some("tag".to_string()),
                    value: Some(VariantV2 {
                        r#type: Some(variant_v2::Type::StringValue("x".to_string())),
                    }),
                }],
                ..Default::default()
            }),
        };
        handle_friends_service(
            &state,
            &mut a,
            &friends_header(method_id::friends::UPDATE_FRIEND_STATE),
            method_id::friends::UPDATE_FRIEND_STATE,
            Some(&update_v2.encode_to_vec()),
        )
        .await
        .unwrap();
        let v1_friend = state
            .friends_v1
            .get(&42)
            .unwrap()
            .get(&7)
            .unwrap()
            .value()
            .clone();
        assert_eq!(v1_friend.attribute.len(), 1);
        assert_eq!(v1_friend.attribute[0].name, "tag");
        assert_eq!(
            v1_friend.attribute[0].value.string_value.as_deref(),
            Some("x")
        );

        // v2 removal clears both views.
        let remove = RemoveFriendRequestV2 {
            target_account_id: Some(7),
        };
        handle_friends_service(
            &state,
            &mut a,
            &friends_header(method_id::friends::REMOVE_FRIEND),
            method_id::friends::REMOVE_FRIEND,
            Some(&remove.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(!state.friends.get(&42).unwrap().contains_key(&7));
        assert!(!state.friends_v1.get(&42).unwrap().contains_key(&7));
        assert!(!state.friends_v1.get(&7).unwrap().contains_key(&42));
    }

    /// Friends v2 labels (1.60.1.70245+ methods 15-18): create, get,
    /// rename, remove.
    #[tokio::test]
    async fn friends_labels_flow() {
        let state = session_test_state();
        let mut session = BgsSession::new("sess-a".to_string(), Transport::Tcp);
        session._account_id = Some(42);
        state.active_accounts.insert(42, "sess-a".to_string());

        let create = CreateLabelRequest {
            name: Some("Guild".to_string()),
        };
        let frames = handle_friends_service(
            &state,
            &mut session,
            &friends_header(method_id::friends::CREATE_LABEL),
            method_id::friends::CREATE_LABEL,
            Some(&create.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = CreateLabelResponse::decode(parsed.body.unwrap()).unwrap();
        let label = resp.label.unwrap();
        assert_eq!(label.name.as_deref(), Some("Guild"));
        let label_id = label.id.unwrap();

        let rename = RenameLabelRequest {
            label_id: Some(label_id),
            name: Some("Raiders".to_string()),
        };
        handle_friends_service(
            &state,
            &mut session,
            &friends_header(method_id::friends::RENAME_LABEL),
            method_id::friends::RENAME_LABEL,
            Some(&rename.encode_to_vec()),
        )
        .await
        .unwrap();

        let frames = handle_friends_service(
            &state,
            &mut session,
            &friends_header(method_id::friends::GET_LABELS),
            method_id::friends::GET_LABELS,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetLabelsResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.labels.len(), 1);
        assert_eq!(resp.labels[0].name.as_deref(), Some("Raiders"));

        let remove = RemoveLabelRequest {
            label_id: Some(label_id),
        };
        handle_friends_service(
            &state,
            &mut session,
            &friends_header(method_id::friends::REMOVE_LABEL),
            method_id::friends::REMOVE_LABEL,
            Some(&remove.encode_to_vec()),
        )
        .await
        .unwrap();
        let frames = handle_friends_service(
            &state,
            &mut session,
            &friends_header(method_id::friends::GET_LABELS),
            method_id::friends::GET_LABELS,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let raw = parsed.body.unwrap_or_default();
        let resp = GetLabelsResponse::decode(raw).unwrap_or_default();
        assert!(resp.labels.is_empty());
    }

    fn friends_v1_header(method: u32) -> Header {
        Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::FRIENDS_SERVICE_V1),
            is_response: Some(false),
            ..Default::default()
        }
    }

    fn frame_methods(frames: &[Bytes]) -> Vec<Option<u32>> {
        frames
            .iter()
            .map(|f| {
                let mut buf = BytesMut::from(f.as_ref());
                parse_frame(&mut buf).unwrap().unwrap().header.method_id
            })
            .collect()
    }

    /// Friends v1: subscribe → invite → accept → get friend list →
    /// view friends → update state → remove, with FriendsNotify pushes on
    /// `0x6F259A13`.
    #[tokio::test]
    async fn friends_v1_invitation_accept_and_remove_flow() {
        let (state, mut a, mut b, mut b_rx) = friends_state_with_sessions();

        for (s, object_id) in [(&mut a, 42u64), (&mut b, 7u64)] {
            let sub = SubscribeRequest {
                object_id,
                ..Default::default()
            };
            let frames = handle_friends_v1_service(
                &state,
                s,
                &friends_v1_header(method_id::friends_v1::SUBSCRIBE),
                method_id::friends_v1::SUBSCRIBE,
                Some(&sub.encode_to_vec()),
            )
            .await
            .unwrap();
            assert_eq!(frames.len(), 1);
            let mut buf = BytesMut::from(frames[0].as_ref());
            let parsed = parse_frame(&mut buf).unwrap().unwrap();
            let raw = parsed.body.unwrap_or_default();
            let resp = SubscribeResponse::decode(raw).unwrap_or_default();
            assert!(resp.friends.is_empty());
        }

        // A invites B by account EntityId.
        let invite = SendInvitationRequest {
            target_id: account_entity_id(7),
            params: InvitationParams {
                #[allow(deprecated)]
                invitation_message: Some("hi".to_string()),
                expiration_time: None,
            },
            ..Default::default()
        };
        let frames = handle_friends_v1_service(
            &state,
            &mut a,
            &friends_v1_header(method_id::friends_v1::SEND_INVITATION),
            method_id::friends_v1::SEND_INVITATION,
            Some(&invite.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2, "NoData response + own SentInvitationAdded");

        // B got InvitationNotification on the FriendsNotify hash.
        let pushed = b_rx.try_recv().expect("B got ReceivedInvitationAdded");
        let mut buf = BytesMut::from(pushed.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::FRIENDS_NOTIFY_V1)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::friends_notify_v1::ON_RECEIVED_INVITATION_ADDED)
        );
        let note = InvitationNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.account_id.unwrap().low, 7);
        let inv = note.invitation;
        let inv_id = inv.id;
        assert_eq!(inv.invitation_message.as_deref(), Some("hi"));
        assert_eq!(inv.inviter_identity.account_id.unwrap().low, 42);

        // B accepts.
        let accept = AcceptInvitationRequest {
            invitation_id: inv_id,
            options: Some(AcceptInvitationOptions {
                role: Some(1),
                ..Default::default()
            }),
            ..Default::default()
        };
        let frames = handle_friends_v1_service(
            &state,
            &mut b,
            &friends_v1_header(method_id::friends_v1::ACCEPT_INVITATION),
            method_id::friends_v1::ACCEPT_INVITATION,
            Some(&accept.encode_to_vec()),
        )
        .await
        .unwrap();
        let methods = frame_methods(&frames);
        assert!(
            methods.contains(&Some(method_id::friends_notify_v1::ON_FRIEND_ADDED)),
            "accepter got FriendNotification"
        );
        assert!(
            methods.contains(&Some(
                method_id::friends_notify_v1::ON_RECEIVED_INVITATION_REMOVED
            )),
            "accepter got InvitationNotification removal"
        );

        // Both sides have the friend via GetFriendList.
        for (s, expected) in [(&mut a, 7u64), (&mut b, 42u64)] {
            let frames = handle_friends_v1_service(
                &state,
                s,
                &friends_v1_header(method_id::friends_v1::GET_FRIEND_LIST),
                method_id::friends_v1::GET_FRIEND_LIST,
                None,
            )
            .await
            .unwrap();
            let mut buf = BytesMut::from(frames[0].as_ref());
            let parsed = parse_frame(&mut buf).unwrap().unwrap();
            let resp = GetFriendListResponse::decode(parsed.body.unwrap()).unwrap();
            assert_eq!(resp.friends.len(), 1);
            assert_eq!(resp.friends[0].account_id.low, expected);
        }

        // ViewFriends lists A's friend (B, 7) with the role assigned on
        // accept when asked about A.
        let view = ViewFriendsRequest {
            target_id: account_entity_id(42),
            ..Default::default()
        };
        let frames = handle_friends_v1_service(
            &state,
            &mut a,
            &friends_v1_header(method_id::friends_v1::VIEW_FRIENDS),
            method_id::friends_v1::VIEW_FRIENDS,
            Some(&view.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = ViewFriendsResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.friends.len(), 1);
        assert_eq!(resp.friends[0].account_id.unwrap().low, 7);
        assert_eq!(resp.friends[0].role, vec![1]);

        // UpdateFriendState replaces attributes and pushes the notification.
        let update = UpdateFriendStateRequest {
            target_id: account_entity_id(7),
            attribute: vec![Attribute {
                name: "note".to_string(),
                value: Variant::default(),
            }],
            ..Default::default()
        };
        let frames = handle_friends_v1_service(
            &state,
            &mut a,
            &friends_v1_header(method_id::friends_v1::UPDATE_FRIEND_STATE),
            method_id::friends_v1::UPDATE_FRIEND_STATE,
            Some(&update.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(
            frame_methods(&frames)
                .contains(&Some(method_id::friends_notify_v1::ON_UPDATE_FRIEND_STATE))
        );

        // A removes the friend.
        let remove = RemoveFriendRequest {
            target_id: account_entity_id(7),
            ..Default::default()
        };
        let frames = handle_friends_v1_service(
            &state,
            &mut a,
            &friends_v1_header(method_id::friends_v1::REMOVE_FRIEND),
            method_id::friends_v1::REMOVE_FRIEND,
            Some(&remove.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(
            frame_methods(&frames).contains(&Some(method_id::friends_notify_v1::ON_FRIEND_REMOVED))
        );
        for (s, expect_empty) in [(&mut a, true), (&mut b, true)] {
            let frames = handle_friends_v1_service(
                &state,
                s,
                &friends_v1_header(method_id::friends_v1::GET_FRIEND_LIST),
                method_id::friends_v1::GET_FRIEND_LIST,
                None,
            )
            .await
            .unwrap();
            let mut buf = BytesMut::from(frames[0].as_ref());
            let parsed = parse_frame(&mut buf).unwrap().unwrap();
            let raw = parsed.body.unwrap_or_default();
            let resp = GetFriendListResponse::decode(raw).unwrap_or_default();
            assert_eq!(resp.friends.is_empty(), expect_empty);
        }
    }

    /// Friends v1: decline/ignore/revoke-all remove the invitation with
    /// the right reason; CreateFriendship adds both sides directly.
    #[tokio::test]
    async fn friends_v1_decline_ignore_revoke_and_create_flow() {
        let (state, mut a, _b, _b_rx) = friends_state_with_sessions();

        let send = |target: u64| SendInvitationRequest {
            target_id: account_entity_id(target),
            params: InvitationParams::default(),
            ..Default::default()
        };
        let mut ids = Vec::new();
        for _ in 0..3 {
            let frames = handle_friends_v1_service(
                &state,
                &mut a,
                &friends_v1_header(method_id::friends_v1::SEND_INVITATION),
                method_id::friends_v1::SEND_INVITATION,
                Some(&send(7).encode_to_vec()),
            )
            .await
            .unwrap();
            assert_eq!(frames.len(), 1, "B unsubscribed: no pushes");
        }
        ids.extend(state.friend_invitations_v1.iter().map(|e| *e.key()));
        ids.sort();
        assert_eq!(ids.len(), 3);

        let mut b = BgsSession::new("sess-b".to_string(), Transport::Tcp);
        b._account_id = Some(7);
        state.active_accounts.insert(7, "sess-b".to_string());

        let decline = DeclineInvitationRequest {
            invitation_id: ids[0],
            ..Default::default()
        };
        handle_friends_v1_service(
            &state,
            &mut b,
            &friends_v1_header(method_id::friends_v1::DECLINE_INVITATION),
            method_id::friends_v1::DECLINE_INVITATION,
            Some(&decline.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(!state.friend_invitations_v1.contains_key(&ids[0]));

        let ignore = IgnoreInvitationRequest {
            invitation_id: ids[1],
            ..Default::default()
        };
        handle_friends_v1_service(
            &state,
            &mut b,
            &friends_v1_header(method_id::friends_v1::IGNORE_INVITATION),
            method_id::friends_v1::IGNORE_INVITATION,
            Some(&ignore.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(!state.friend_invitations_v1.contains_key(&ids[1]));

        handle_friends_v1_service(
            &state,
            &mut a,
            &friends_v1_header(method_id::friends_v1::REVOKE_ALL_INVITATIONS),
            method_id::friends_v1::REVOKE_ALL_INVITATIONS,
            None,
        )
        .await
        .unwrap();
        assert!(state.friend_invitations_v1.is_empty());

        let create = CreateFriendshipRequest {
            target_id: Some(account_entity_id(7)),
            role: vec![2],
            ..Default::default()
        };
        handle_friends_v1_service(
            &state,
            &mut a,
            &friends_v1_header(method_id::friends_v1::CREATE_FRIENDSHIP),
            method_id::friends_v1::CREATE_FRIENDSHIP,
            Some(&create.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(state.friends_v1.get(&42).unwrap().contains_key(&7));
        assert!(state.friends_v1.get(&7).unwrap().contains_key(&42));
        assert_eq!(
            state.friends_v1.get(&42).unwrap().get(&7).unwrap().role,
            vec![2]
        );
    }

    fn whisper_header(method: u32) -> Header {
        Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::WHISPER_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        }
    }

    /// Whisper v2: subscribe → send → listener push → history → views →
    /// typing/advance notifications → unsubscribe suppresses pushes.
    #[tokio::test]
    async fn whisper_send_history_and_listener_flow() {
        let (state, mut a, mut b, mut b_rx) = friends_state_with_sessions();

        for s in [&mut a, &mut b] {
            let frames = handle_whisper_service(
                &state,
                s,
                &whisper_header(method_id::whisper::SUBSCRIBE),
                method_id::whisper::SUBSCRIBE,
                None,
            )
            .await
            .unwrap();
            assert_eq!(frames.len(), 1);
        }

        // A whispers B.
        let req = SendWhisperRequest {
            target_account_id: Some(7),
            options: Some(SendWhisperOptions {
                content: Some("hello".to_string()),
                whisper_type: Some(1),
            }),
        };
        let frames = handle_whisper_service(
            &state,
            &mut a,
            &whisper_header(method_id::whisper::SEND_WHISPER),
            method_id::whisper::SEND_WHISPER,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1, "response only; B gets push via channel");
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = SendWhisperResponse::decode(parsed.body.unwrap()).unwrap();
        let sent = resp.whisper.unwrap();
        assert_eq!(sent.content.as_deref(), Some("hello"));
        assert_eq!(sent.sender_account_id, Some(42));
        assert_eq!(sent.receiver_account_id, Some(7));
        assert_eq!(sent.whisper_type, Some(1));

        // B got WhisperNotification on WhisperListener.
        let pushed = b_rx.try_recv().expect("B got OnWhisper");
        let mut buf = BytesMut::from(pushed.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::WHISPER_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::whisper_listener::ON_WHISPER)
        );
        let note = WhisperNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.subscriber_account_id, Some(7));
        assert_eq!(note.target_battle_tag.as_deref(), Some("Tester#1001"));
        assert_eq!(note.whisper.unwrap().content.as_deref(), Some("hello"));

        // B reads the history with A.
        let req = GetWhisperHistoryRequest {
            target_account_id: Some(42),
            ..Default::default()
        };
        let frames = handle_whisper_service(
            &state,
            &mut b,
            &whisper_header(method_id::whisper::GET_WHISPER_HISTORY),
            method_id::whisper::GET_WHISPER_HISTORY,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetWhisperHistoryResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.whispers.len(), 1);
        assert_eq!(resp.whispers[0].content.as_deref(), Some("hello"));

        // A re-subscribes and gets the conversation view for B.
        let frames = handle_whisper_service(
            &state,
            &mut a,
            &whisper_header(method_id::whisper::SUBSCRIBE),
            method_id::whisper::SUBSCRIBE,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = SubscribeResponseV2::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.view.len(), 1);
        assert_eq!(resp.view[0].target_account_id, Some(7));

        // Typing indicator reaches B with A as the peer.
        let req = SetTypingIndicatorRequest {
            target_account_id: Some(7),
            indicator: Some(tavern_bgs::TypingIndicator::TypingStart as i32),
            whisper_type: Some(1),
        };
        handle_whisper_service(
            &state,
            &mut a,
            &whisper_header(method_id::whisper::SET_TYPING_INDICATOR),
            method_id::whisper::SET_TYPING_INDICATOR,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let pushed = b_rx.try_recv().expect("B got OnTypingIndicator");
        let mut buf = BytesMut::from(pushed.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::whisper_listener::ON_TYPING_INDICATOR)
        );
        let note = TypingIndicatorNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.subscriber_account_id, Some(7));
        assert_eq!(note.target_account_id, Some(42));
        assert_eq!(note.indicator, Some(0));
        assert_eq!(note.whisper_type, Some(1));

        // Advanced view time is stored and pushed to B.
        let req = AdvanceViewTimeRequest {
            target_account_id: Some(7),
        };
        handle_whisper_service(
            &state,
            &mut a,
            &whisper_header(method_id::whisper::ADVANCE_VIEW_TIME),
            method_id::whisper::ADVANCE_VIEW_TIME,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(state.whisper_view_markers.contains_key(&(42, 7)));
        let pushed = b_rx.try_recv().expect("B got OnAdvanceViewTime");
        let mut buf = BytesMut::from(pushed.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::whisper_listener::ON_ADVANCE_VIEW_TIME)
        );
        let note = AdvanceViewTimeNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.subscriber_account_id, Some(7));
        assert_eq!(note.target_account_id, Some(42));
        assert!(note.view_time_us.unwrap() > 0);

        // Clear time notification reaches B.
        let req = AdvanceClearTimeRequest {
            target_account_id: Some(7),
        };
        handle_whisper_service(
            &state,
            &mut a,
            &whisper_header(method_id::whisper::ADVANCE_CLEAR_TIME),
            method_id::whisper::ADVANCE_CLEAR_TIME,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let pushed = b_rx.try_recv().expect("B got OnAdvanceClearTime");
        let mut buf = BytesMut::from(pushed.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::whisper_listener::ON_ADVANCE_CLEAR_TIME)
        );
        let note = AdvanceClearTimeNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.subscriber_account_id, Some(7));
        assert_eq!(note.target_account_id, Some(42));
        assert!(note.clear_time_us.unwrap() > 0);

        // Unsubscribe suppresses further pushes.
        handle_whisper_service(
            &state,
            &mut b,
            &whisper_header(method_id::whisper::UNSUBSCRIBE),
            method_id::whisper::UNSUBSCRIBE,
            None,
        )
        .await
        .unwrap();
        let req = SendWhisperRequest {
            target_account_id: Some(7),
            options: Some(SendWhisperOptions {
                content: Some("again".to_string()),
                whisper_type: None,
            }),
        };
        let frames = handle_whisper_service(
            &state,
            &mut a,
            &whisper_header(method_id::whisper::SEND_WHISPER),
            method_id::whisper::SEND_WHISPER,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        assert!(b_rx.try_recv().is_err());
    }
    fn notification_header(method: u32) -> Header {
        Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::NOTIFICATION_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        }
    }

    /// Notification v2: SendNotification reaches the target session on
    /// NotificationListener; a self-target push returns in the caller
    /// frame list.
    #[tokio::test]
    async fn notification_send_reaches_target_listener() {
        let (state, mut a, _b, mut b_rx) = friends_state_with_sessions();
        let req = SendNotificationRequest {
            options: Some(SendNotificationOptions {
                r#type: Some("FriendRequestId".to_string()),
                target_account_id: Some(7),
                filter: None,
                attribute: vec![AttributeV2 {
                    name: Some("k".to_string()),
                    value: Some(VariantV2 {
                        r#type: Some(variant_v2::Type::StringValue("v".to_string())),
                    }),
                }],
            }),
        };
        let frames = handle_notification_service(
            &state,
            &mut a,
            &notification_header(method_id::notification::SEND_NOTIFICATION),
            method_id::notification::SEND_NOTIFICATION,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1, "NoData response; B gets push via channel");

        let pushed = b_rx.try_recv().expect("B got OnNotificationReceived");
        let mut buf = BytesMut::from(pushed.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::NOTIFICATION_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::notification_listener::ON_NOTIFICATION_RECEIVED)
        );
        let note = NotificationReceivedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.notifications.len(), 1);
        let n = &note.notifications[0];
        assert_eq!(n.r#type.as_deref(), Some("FriendRequestId"));
        assert_eq!(n.sender.as_ref().unwrap().account_id, Some(42));
        assert_eq!(n.target.as_ref().unwrap().account_id, Some(7));
        assert_eq!(n.attribute.len(), 1);
        assert!(n.creation_time_ms.unwrap() > 0);

        // Self-target: the listener frame comes back with the response.
        let req = SendNotificationRequest {
            options: Some(SendNotificationOptions {
                r#type: Some("SelfPing".to_string()),
                target_account_id: Some(42),
                filter: None,
                attribute: vec![],
            }),
        };
        let frames = handle_notification_service(
            &state,
            &mut a,
            &notification_header(method_id::notification::SEND_NOTIFICATION),
            method_id::notification::SEND_NOTIFICATION,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::notification_listener::ON_NOTIFICATION_RECEIVED)
        );
    }
    fn legacy_notification_header(method: u32) -> Header {
        Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::NOTIFICATION_SERVICE_V1_LEGACY),
            is_response: Some(false),
            ..Default::default()
        }
    }

    /// Legacy NotificationService v1: SendNotification relays the v1
    /// Notification body to the target session on the legacy listener
    /// (hash 0xE1CB2EA8, method 1) and acknowledges with NoData; the
    /// unproven Subscribe/Unsubscribe/Publish bindings do nothing.
    #[tokio::test]
    async fn legacy_notification_send_reaches_target_listener() {
        let (state, mut a, _b, mut b_rx) = friends_state_with_sessions();
        let note = NotificationV1 {
            sender_id: None,
            target_id: EntityId { high: 0, low: 7 },
            r#type: "FriendRequestId".to_string(),
            attribute: vec![Attribute {
                name: "k".to_string(),
                value: Variant {
                    string_value: Some("v".to_string()),
                    ..Default::default()
                },
            }],
            sender_account_id: Some(EntityId { high: 0, low: 42 }),
            target_account_id: Some(EntityId { high: 0, low: 7 }),
            sender_battle_tag: None,
            target_battle_tag: None,
            forwarding_identity: None,
        };
        let frames = handle_notification_v1_service(
            &state,
            &mut a,
            &legacy_notification_header(method_id::notification_v1::SEND_NOTIFICATION),
            method_id::notification_v1::SEND_NOTIFICATION,
            Some(&note.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1, "NoData response; B gets push via channel");
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(parsed.header.is_response, Some(true));
        assert_eq!(parsed.header.status, Some(0));

        let pushed = b_rx.try_recv().expect("B got OnNotificationReceived");
        let mut buf = BytesMut::from(pushed.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::NOTIFICATION_LISTENER_V1_LEGACY)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::notification_listener_v1::ON_NOTIFICATION_RECEIVED)
        );
        assert_eq!(parsed.header.is_response, Some(false));
        let relayed = NotificationV1::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(relayed.r#type, "FriendRequestId");
        assert_eq!(relayed.target_account_id.unwrap().low, 7);
        assert_eq!(relayed.attribute.len(), 1);

        // Unproven legacy methods (Subscribe 6, Unsubscribe 7, Publish 8)
        // get no fabricated reply (PLAN §E7 audit).
        for method in [
            method_id::notification_v1::SUBSCRIBE,
            method_id::notification_v1::UNSUBSCRIBE,
            method_id::notification_v1::PUBLISH,
        ] {
            let frames = handle_notification_v1_service(
                &state,
                &mut a,
                &legacy_notification_header(method),
                method,
                None,
            )
            .await
            .unwrap();
            assert!(
                frames.is_empty(),
                "unproven legacy notification method {method}"
            );
        }
    }
    fn block_list_header(method: u32) -> Header {
        Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::BLOCK_LIST_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        }
    }

    /// BlockList: subscribe → block → state → session block → unblock →
    /// unsubscribe suppresses listener pushes.
    #[tokio::test]
    async fn block_list_block_unblock_and_listener_flow() {
        let (state, mut a, _b, _b_rx) = friends_state_with_sessions();
        let frames = handle_block_list_service(
            &state,
            &mut a,
            &block_list_header(method_id::block_list::SUBSCRIBE),
            method_id::block_list::SUBSCRIBE,
            None,
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = SubscribeResponseV3::decode(parsed.body.unwrap_or_default()).unwrap_or_default();
        assert!(resp.state.unwrap().player.is_empty());

        // Block B: response + own OnBlockedPlayerAdded both returned.
        let req = BlockPlayerRequest {
            options: Some(BlockPlayerOptions {
                account_id: Some(7),
            }),
        };
        let frames = handle_block_list_service(
            &state,
            &mut a,
            &block_list_header(method_id::block_list::BLOCK_PLAYER),
            method_id::block_list::BLOCK_PLAYER,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::BLOCK_LIST_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::block_list_listener::ON_BLOCKED_PLAYER_ADDED)
        );
        let note = BlockedPlayerAddedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.agent_account_id, Some(42));
        assert_eq!(note.player.len(), 1);
        assert_eq!(note.player[0].id, Some(7));

        // Session-scoped block is visible in GetState.
        let req = BlockPlayerRequest {
            options: Some(BlockPlayerOptions {
                account_id: Some(99),
            }),
        };
        handle_block_list_service(
            &state,
            &mut a,
            &block_list_header(method_id::block_list::BLOCK_PLAYER_FOR_SESSION),
            method_id::block_list::BLOCK_PLAYER_FOR_SESSION,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let frames = handle_block_list_service(
            &state,
            &mut a,
            &block_list_header(method_id::block_list::GET_STATE),
            method_id::block_list::GET_STATE,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetStateResponse::decode(parsed.body.unwrap()).unwrap();
        let players = resp.state.unwrap().player;
        assert_eq!(players.len(), 2);
        assert_eq!(players[0].id, Some(7));
        assert_eq!(players[1].id, Some(99));
        assert!(state.session_blocked_players.contains_key("sess-a"));

        // Unblock B removes it and pushes OnBlockedPlayerRemoved.
        let req = UnblockPlayerRequest {
            options: Some(UnblockPlayerOptions {
                account_id: Some(7),
            }),
        };
        let frames = handle_block_list_service(
            &state,
            &mut a,
            &block_list_header(method_id::block_list::UNBLOCK_PLAYER),
            method_id::block_list::UNBLOCK_PLAYER,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::block_list_listener::ON_BLOCKED_PLAYER_REMOVED)
        );
        let note = BlockedPlayerRemovedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.agent_account_id, Some(42));
        assert_eq!(note.player[0].id, Some(7));

        // PassExternalBlockList (G4/G5 method 7) acknowledges with NoData.
        let req = PassExternalBlockListRequest {
            blocked_external_ids: vec!["ext-1".to_string()],
        };
        let frames = handle_block_list_service(
            &state,
            &mut a,
            &block_list_header(method_id::block_list::PASS_EXTERNAL_BLOCK_LIST),
            method_id::block_list::PASS_EXTERNAL_BLOCK_LIST,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert!(parsed.body.is_none());

        // Unsubscribe suppresses listener pushes.
        handle_block_list_service(
            &state,
            &mut a,
            &block_list_header(method_id::block_list::UNSUBSCRIBE),
            method_id::block_list::UNSUBSCRIBE,
            None,
        )
        .await
        .unwrap();
        let req = BlockPlayerRequest {
            options: Some(BlockPlayerOptions {
                account_id: Some(8),
            }),
        };
        let frames = handle_block_list_service(
            &state,
            &mut a,
            &block_list_header(method_id::block_list::BLOCK_PLAYER),
            method_id::block_list::BLOCK_PLAYER,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
    }
    /// Report services (v1 SendReport/SubmitReport, v2 legacy, v3) decode
    /// their request shapes and acknowledge with NoData.
    #[tokio::test]
    async fn report_services_acknowledge_requests() {
        let state = session_test_state();
        let mut session = BgsSession::new("sess-a".to_string(), Transport::Tcp);
        session._account_id = Some(42);

        let v1_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::REPORT_SERVICE_V1),
            is_response: Some(false),
            ..Default::default()
        };
        let req = SendReportRequest {
            report: Report {
                report_type: "spam".to_string(),
                ..Default::default()
            },
            program: Some(0x576f57),
        };
        let frames = handle_report_v1_service(
            &state,
            &mut session,
            &v1_header(method_id::report_v1::SEND_REPORT),
            method_id::report_v1::SEND_REPORT,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(parsed.header.is_response, Some(true));
        assert_eq!(parsed.header.status, Some(0));
        assert!(parsed.body.is_none());

        let req = SubmitReportRequest {
            program: Some(1),
            ..Default::default()
        };
        handle_report_v1_service(
            &state,
            &mut session,
            &v1_header(method_id::report_v1::SUBMIT_REPORT),
            method_id::report_v1::SUBMIT_REPORT,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();

        let v2_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::REPORT_SERVICE_V2_LEGACY),
            is_response: Some(false),
            ..Default::default()
        };
        let req = SubmitReportRequestV2 {
            user_description: Some("spam".to_string()),
            ..Default::default()
        };
        let frames = handle_report_v2_legacy_service(
            &state,
            &mut session,
            &v2_header(method_id::report_v2_legacy::SUBMIT_REPORT),
            method_id::report_v2_legacy::SUBMIT_REPORT,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);

        let v3_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::REPORT_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        };
        let req = SubmitReportRequestV3 {
            user_description: Some("spam".to_string()),
            ..Default::default()
        };
        let frames = handle_report_v3_service(
            &state,
            &mut session,
            &v3_header(method_id::report_v3::SUBMIT_REPORT),
            method_id::report_v3::SUBMIT_REPORT,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert!(parsed.body.is_none());
    }
    /// UserManager: subscribe, recent players add/clear, persistent and
    /// session blocks, unblock, unsubscribe.
    #[tokio::test]
    async fn user_manager_recent_and_block_flow() {
        let (state, mut a, _b, _b_rx) = friends_state_with_sessions();
        let um_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::USER_MANAGER_SERVICE_V1),
            is_response: Some(false),
            ..Default::default()
        };
        let frames = handle_user_manager_service(
            &state,
            &mut a,
            &um_header(method_id::user_manager::SUBSCRIBE),
            method_id::user_manager::SUBSCRIBE,
            None,
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);

        let req = AddRecentPlayersRequest {
            players: vec![RecentPlayer {
                entity_id: account_entity_id(7),
                program: Some("WoW".to_string()),
                timestamp_played: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        };
        let frames = handle_user_manager_service(
            &state,
            &mut a,
            &um_header(method_id::user_manager::ADD_RECENT_PLAYERS),
            method_id::user_manager::ADD_RECENT_PLAYERS,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::USER_MANAGER_NOTIFY_V1)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::user_manager_notify::ON_RECENT_PLAYERS_ADDED)
        );
        let note = RecentPlayersAddedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.player.len(), 1);
        assert_eq!(note.player[0].entity_id.low, 7);
        assert_eq!(state.user_manager_recent.get(&42).unwrap().len(), 1);

        let frames = handle_user_manager_service(
            &state,
            &mut a,
            &um_header(method_id::user_manager::CLEAR_RECENT_PLAYERS),
            method_id::user_manager::CLEAR_RECENT_PLAYERS,
            Some(&ClearRecentPlayersRequest::default().encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::user_manager_notify::ON_RECENT_PLAYERS_REMOVED)
        );
        assert!(state.user_manager_recent.get(&42).unwrap().is_empty());

        let req = BlockPlayerRequestV2 {
            target_id: account_entity_id(7),
            role: Some(1),
            ..Default::default()
        };
        let frames = handle_user_manager_service(
            &state,
            &mut a,
            &um_header(method_id::user_manager::BLOCK_PLAYER),
            method_id::user_manager::BLOCK_PLAYER,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::user_manager_notify::ON_BLOCKED_PLAYER_ADDED)
        );
        let note = BlockedPlayerAddedNotificationV2::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.player.account_id.low, 7);
        assert_eq!(note.player.role, vec![1]);

        let req = BlockPlayerRequestV2 {
            target_id: account_entity_id(99),
            role: None,
            ..Default::default()
        };
        handle_user_manager_service(
            &state,
            &mut a,
            &um_header(method_id::user_manager::BLOCK_PLAYER_FOR_SESSION),
            method_id::user_manager::BLOCK_PLAYER_FOR_SESSION,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(state.user_manager_session_blocked.contains_key("sess-a"));

        // SubscribeResponse lists persistent + session blocks.
        let frames = handle_user_manager_service(
            &state,
            &mut a,
            &um_header(method_id::user_manager::SUBSCRIBE),
            method_id::user_manager::SUBSCRIBE,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = SubscribeResponseV4::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.blocked_players.len(), 2);
        assert_eq!(resp.blocked_players[0].account_id.low, 7);
        assert_eq!(resp.blocked_players[1].account_id.low, 99);
        assert!(resp.recent_players.is_empty());

        let req = UnblockPlayerRequestV2 {
            target_id: account_entity_id(7),
            ..Default::default()
        };
        let frames = handle_user_manager_service(
            &state,
            &mut a,
            &um_header(method_id::user_manager::UNBLOCK_PLAYER),
            method_id::user_manager::UNBLOCK_PLAYER,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::user_manager_notify::ON_BLOCKED_PLAYER_REMOVED)
        );
        let note = BlockedPlayerRemovedNotificationV2::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.player.account_id.low, 7);

        // Unsubscribe suppresses listener pushes.
        handle_user_manager_service(
            &state,
            &mut a,
            &um_header(method_id::user_manager::UNSUBSCRIBE),
            method_id::user_manager::UNSUBSCRIBE,
            None,
        )
        .await
        .unwrap();
        let req = AddRecentPlayersRequest::default();
        let frames = handle_user_manager_service(
            &state,
            &mut a,
            &um_header(method_id::user_manager::ADD_RECENT_PLAYERS),
            method_id::user_manager::ADD_RECENT_PLAYERS,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
    }
    /// Presence v1: subscribe (OnSubscribe snapshot), update
    /// (OnStateChanged push), query by key, batch subscribe/unsubscribe.
    #[tokio::test]
    async fn presence_v1_update_query_and_listener_flow() {
        let (state, mut a, mut b, mut b_rx) = friends_state_with_sessions();
        let pv1_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::PRESENCE_SERVICE_V1),
            is_response: Some(false),
            ..Default::default()
        };
        let field_key = FieldKey {
            program: 0x576f57,
            group: 0,
            field: 1,
            unique_id: None,
        };
        let field = |value: u64| Field {
            key: field_key,
            value: Variant {
                uint_value: Some(value),
                ..Default::default()
            },
        };
        let op = |value: u64, clear: bool| FieldOperation {
            field: field(value),
            operation: Some(if clear {
                OperationType::Clear as i32
            } else {
                OperationType::Set as i32
            }),
        };

        // A subscribes to its own entity; gets NoData + OnSubscribe.
        let req = SubscribeRequestV4 {
            entity_id: account_entity_id(42),
            object_id: 42,
            ..Default::default()
        };
        let frames = handle_presence_v1_service(
            &state,
            &mut a,
            &pv1_header(method_id::presence_v1::SUBSCRIBE),
            method_id::presence_v1::SUBSCRIBE,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::PRESENCE_LISTENER_V1)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::presence_listener_v1::ON_SUBSCRIBE)
        );
        let note = SubscribeNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.subscriber_id.unwrap().id, 42);
        assert_eq!(note.state[0].entity_id.unwrap().low, 42);

        // A updates the field; A's subscription receives OnStateChanged.
        let req = UpdateRequestV2 {
            entity_id: account_entity_id(42),
            field_operation: vec![op(5, false)],
            ..Default::default()
        };
        let frames = handle_presence_v1_service(
            &state,
            &mut a,
            &pv1_header(method_id::presence_v1::UPDATE),
            method_id::presence_v1::UPDATE,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::presence_listener_v1::ON_STATE_CHANGED)
        );
        let note = StateChangedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.subscriber_id.unwrap().id, 42);
        assert_eq!(note.state[0].field_operation[0].operation, Some(0));

        // B queries A's entity.
        let req = QueryRequestV2 {
            entity_id: account_entity_id(42),
            ..Default::default()
        };
        let frames = handle_presence_v1_service(
            &state,
            &mut b,
            &pv1_header(method_id::presence_v1::QUERY),
            method_id::presence_v1::QUERY,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = QueryResponseV2::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.field.len(), 1);
        assert_eq!(resp.field[0].value.uint_value, Some(5));

        // B subscribes via BatchSubscribe, then A's update pushes to B.
        let req = BatchSubscribeRequestV2 {
            entity_id: vec![account_entity_id(42)],
            ..Default::default()
        };
        let frames = handle_presence_v1_service(
            &state,
            &mut b,
            &pv1_header(method_id::presence_v1::BATCH_SUBSCRIBE),
            method_id::presence_v1::BATCH_SUBSCRIBE,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp =
            BatchSubscribeResponse::decode(parsed.body.unwrap_or_default()).unwrap_or_default();
        assert!(resp.subscribe_failed.is_empty());
        // The batch subscribe also returns the initial OnSubscribe snapshot.
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::presence_listener_v1::ON_SUBSCRIBE)
        );
        let snap = SubscribeNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(snap.subscriber_id.unwrap().id, 7);
        assert_eq!(snap.state.len(), 1);
        assert_eq!(snap.state[0].entity_id.unwrap().low, 42);
        assert_eq!(
            snap.state[0].field_operation[0].field.value.uint_value,
            Some(5)
        );

        let req = UpdateRequestV2 {
            entity_id: account_entity_id(42),
            field_operation: vec![op(6, false)],
            ..Default::default()
        };
        handle_presence_v1_service(
            &state,
            &mut a,
            &pv1_header(method_id::presence_v1::UPDATE),
            method_id::presence_v1::UPDATE,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let pushed = b_rx.try_recv().expect("B got OnStateChanged");
        let mut buf = BytesMut::from(pushed.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::presence_listener_v1::ON_STATE_CHANGED)
        );
        let note = StateChangedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.subscriber_id.unwrap().id, 7);
        assert_eq!(note.state[0].entity_id.unwrap().low, 42);

        // Clear removes the field from Query.
        let req = UpdateRequestV2 {
            entity_id: account_entity_id(42),
            field_operation: vec![op(6, true)],
            ..Default::default()
        };
        handle_presence_v1_service(
            &state,
            &mut a,
            &pv1_header(method_id::presence_v1::UPDATE),
            method_id::presence_v1::UPDATE,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(b_rx.try_recv().is_ok(), "B got the clear push");
        let req = QueryRequestV2 {
            entity_id: account_entity_id(42),
            ..Default::default()
        };
        let frames = handle_presence_v1_service(
            &state,
            &mut b,
            &pv1_header(method_id::presence_v1::QUERY),
            method_id::presence_v1::QUERY,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = QueryResponseV2::decode(parsed.body.unwrap_or_default()).unwrap_or_default();
        assert!(resp.field.is_empty());

        // BatchUnsubscribe stops pushes to B.
        let req = BatchUnsubscribeRequestV2 {
            entity_id: vec![account_entity_id(42)],
            ..Default::default()
        };
        handle_presence_v1_service(
            &state,
            &mut b,
            &pv1_header(method_id::presence_v1::BATCH_UNSUBSCRIBE),
            method_id::presence_v1::BATCH_UNSUBSCRIBE,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let req = UpdateRequestV2 {
            entity_id: account_entity_id(42),
            field_operation: vec![op(7, false)],
            ..Default::default()
        };
        handle_presence_v1_service(
            &state,
            &mut a,
            &pv1_header(method_id::presence_v1::UPDATE),
            method_id::presence_v1::UPDATE,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        // Only A's own OnStateChanged frame (returned) exists; B's channel is empty.
        assert!(b_rx.try_recv().is_err());
    }
    /// Diag GetVar/SetVar/Query, Voice acknowledgements, and the
    /// PublicationListener hash ignored on inbound frames.
    #[tokio::test]
    async fn diag_voice_and_publication_flow() {
        let state = session_test_state();
        let mut session = BgsSession::new("sess-d".to_string(), Transport::WebSocket);
        session._account_id = Some(42);
        let diag_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::DIAG_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        };
        let req = SetVarRequest {
            name: "x".to_string(),
            value: "42".to_string(),
        };
        let frames = handle_diag_service(
            &state,
            &mut session,
            &diag_header(method_id::diag::SET_VAR),
            method_id::diag::SET_VAR,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        assert_eq!(state.diag_vars.get("x").unwrap().value(), "42");

        let req = GetVarRequest {
            name: "x".to_string(),
        };
        let frames = handle_diag_service(
            &state,
            &mut session,
            &diag_header(method_id::diag::GET_VAR),
            method_id::diag::GET_VAR,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetVarResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.value, "42");

        let req = QueryRequestV3 {
            name: "status".to_string(),
            args: vec![],
        };
        let frames = handle_diag_service(
            &state,
            &mut session,
            &diag_header(method_id::diag::QUERY),
            method_id::diag::QUERY,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = QueryResponseV3::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.name, "status");
        assert!(resp.columns.is_empty());
        assert!(resp.rows.is_empty());

        let voice_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::VOICE_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        };
        let frames = handle_voice_service(
            &state,
            &mut session,
            &voice_header(method_id::voice::CREATE_LOGIN_CREDENTIALS),
            method_id::voice::CREATE_LOGIN_CREDENTIALS,
            Some(&CreateLoginCredentialsRequest::default().encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = CreateLoginCredentialsResponse::decode(parsed.body.unwrap_or_default())
            .unwrap_or_default();
        assert!(resp.credentials.is_none());

        let req = CreateChannelSttTokenRequest {
            channel_uri: Some("channel://x".to_string()),
        };
        let frames = handle_voice_service(
            &state,
            &mut session,
            &voice_header(method_id::voice::CREATE_CHANNEL_STT_TOKEN),
            method_id::voice::CREATE_CHANNEL_STT_TOKEN,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = CreateChannelSttTokenResponse::decode(parsed.body.unwrap_or_default())
            .unwrap_or_default();
        assert!(resp.token.is_none());

        let pub_header = Header {
            service_id: 1,
            method_id: Some(method_id::publication_listener::ON_PUBLICATION_RECEIVED),
            token: 0,
            service_hash: Some(service_hash::PUBLICATION_LISTENER_V2),
            is_response: Some(false),
            ..Default::default()
        };
        let frames = dispatch_frame(&state, &mut session, &pub_header, None)
            .await
            .unwrap();
        assert!(frames.is_empty());
    }
    /// SocialNetwork acknowledgements and RecentPlayers add/get/clear
    /// flow with listener pushes.
    #[tokio::test]
    async fn social_network_and_recent_players_flow() {
        let (state, mut a, _b, _b_rx) = friends_state_with_sessions();

        let sns_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::SOCIAL_NETWORK_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        };
        let req = GetFacebookAuthCodeRequest::default();
        let frames = handle_social_network_service(
            &state,
            &mut a,
            &sns_header(method_id::social_network::GET_FACEBOOK_AUTH_CODE),
            method_id::social_network::GET_FACEBOOK_AUTH_CODE,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);

        let req = GetFacebookAccountLinkStatusRequest::default();
        let frames = handle_social_network_service(
            &state,
            &mut a,
            &sns_header(method_id::social_network::GET_FACEBOOK_ACCOUNT_LINK_STATUS),
            method_id::social_network::GET_FACEBOOK_ACCOUNT_LINK_STATUS,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetFacebookAccountLinkStatusResponse::decode(parsed.body.unwrap_or_default())
            .unwrap_or_default();
        assert_eq!(resp.account_linked, Some(false));

        let rp_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::RECENT_PLAYERS_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        };
        let frames = handle_recent_players_service(
            &state,
            &mut a,
            &rp_header(method_id::recent_players::SUBSCRIBE),
            method_id::recent_players::SUBSCRIBE,
            None,
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);

        let req = AddRecentPlayersRequestV2 {
            options: Some(AddRecentPlayersOptions {
                program: Some(0x576f57),
                recent_player: vec![RecentPlayerOptions {
                    account_id: Some(7),
                    attribute: vec![],
                }],
            }),
        };
        let frames = handle_recent_players_service(
            &state,
            &mut a,
            &rp_header(method_id::recent_players::ADD_RECENT_PLAYERS),
            method_id::recent_players::ADD_RECENT_PLAYERS,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::RECENT_PLAYERS_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::recent_players_listener::ON_RECENT_PLAYERS_ADDED)
        );
        let note = RecentPlayersAddedNotificationV2::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.agent_account_id, Some(42));
        assert_eq!(note.player.len(), 1);
        assert_eq!(note.player[0].id, Some(7));
        assert_eq!(note.player[0].program, Some(0x576f57));

        let frames = handle_recent_players_service(
            &state,
            &mut a,
            &rp_header(method_id::recent_players::GET_STATE),
            method_id::recent_players::GET_STATE,
            Some(&GetStateRequestV2::default().encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetStateResponseV2::decode(parsed.body.unwrap()).unwrap();
        let players = resp.state.unwrap().player;
        assert_eq!(players.len(), 1);
        assert_eq!(players[0].id, Some(7));

        // Wrong program clears nothing.
        let req = ClearRecentPlayersRequestV2 {
            options: Some(ClearRecentPlayersOptions {
                program: Some(0x1111),
            }),
        };
        let frames = handle_recent_players_service(
            &state,
            &mut a,
            &rp_header(method_id::recent_players::CLEAR_RECENT_PLAYERS),
            method_id::recent_players::CLEAR_RECENT_PLAYERS,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);

        let req = ClearRecentPlayersRequestV2 {
            options: Some(ClearRecentPlayersOptions {
                program: Some(0x576f57),
            }),
        };
        let frames = handle_recent_players_service(
            &state,
            &mut a,
            &rp_header(method_id::recent_players::CLEAR_RECENT_PLAYERS),
            method_id::recent_players::CLEAR_RECENT_PLAYERS,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::recent_players_listener::ON_RECENT_PLAYERS_REMOVED)
        );
        let note = RecentPlayersRemovedNotificationV2::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.agent_account_id, Some(42));
        assert_eq!(note.player[0].id, Some(7));
        assert!(state.recent_players.get(&42).unwrap().is_empty());

        // Unsubscribe suppresses listener pushes.
        handle_recent_players_service(
            &state,
            &mut a,
            &rp_header(method_id::recent_players::UNSUBSCRIBE),
            method_id::recent_players::UNSUBSCRIBE,
            None,
        )
        .await
        .unwrap();
        let req = AddRecentPlayersRequestV2 {
            options: Some(AddRecentPlayersOptions {
                program: Some(0x576f57),
                recent_player: vec![RecentPlayerOptions {
                    account_id: Some(7),
                    attribute: vec![],
                }],
            }),
        };
        let frames = handle_recent_players_service(
            &state,
            &mut a,
            &rp_header(method_id::recent_players::ADD_RECENT_PLAYERS),
            method_id::recent_players::ADD_RECENT_PLAYERS,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);

        let inbound = Header {
            service_id: 1,
            method_id: Some(method_id::recent_players_listener::ON_RECENT_PLAYERS_ADDED),
            token: 0,
            service_hash: Some(service_hash::RECENT_PLAYERS_LISTENER_V2),
            is_response: Some(false),
            ..Default::default()
        };
        let frames = dispatch_frame(&state, &mut a, &inbound, None)
            .await
            .unwrap();
        assert!(frames.is_empty());
    }
    /// ClubMembership: seeded club/invitation state, filtered GetState,
    /// stream mentions, shared settings, mention removal/advance view time,
    /// and listener pushes.
    #[tokio::test]
    async fn club_membership_service_flow() {
        let (state, mut a, _b, _b_rx) = friends_state_with_sessions();
        let club_type = UniqueClubType {
            program: Some(1),
            name: Some("wow".to_string()),
        };
        let club = ClubDescription {
            id: Some(100),
            r#type: Some(club_type.clone()),
            name: Some("GuildClub".to_string()),
            ..Default::default()
        };
        state.clubs.insert(100, club.clone());
        state.club_members.insert(100, vec![42]);
        let invitation = ClubInvitation {
            id: Some(7),
            club: Some(club.clone()),
            ..Default::default()
        };
        state.club_invitations.insert(7, (42, invitation));
        let mention = |epoch: u64, pos: u64| StreamMention {
            club_id: Some(100),
            stream_id: Some(1),
            mention_id: Some(TimeSeriesId {
                epoch: Some(epoch),
                position: Some(pos),
            }),
            ..Default::default()
        };
        state
            .club_stream_mentions
            .insert(42, vec![mention(10, 1), mention(11, 2)]);

        let club_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::CLUB_MEMBERSHIP_SERVICE_V1),
            is_response: Some(false),
            ..Default::default()
        };

        let frames = handle_club_membership_service(
            &state,
            &mut a,
            &club_header(method_id::club_membership::SUBSCRIBE),
            method_id::club_membership::SUBSCRIBE,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = SubscribeResponseV6::decode(parsed.body.unwrap()).unwrap();
        let st = resp.state.unwrap();
        assert_eq!(st.description.len(), 1);
        assert_eq!(
            st.description[0].club.as_ref().unwrap().name.as_deref(),
            Some("GuildClub")
        );
        assert_eq!(st.invitation.len(), 1);
        assert_eq!(st.invitation[0].id, Some(7));

        // GetState with a matching type filter keeps the club; a
        // non-matching filter drops it.
        let req = GetStateRequestV3 {
            options: Some(ClubMembershipGetStateOptions {
                filter: vec![tavern_bgs::ClubMembershipFilter {
                    member_id: None,
                    r#type: Some(club_type.clone()),
                }],
            }),
        };
        let frames = handle_club_membership_service(
            &state,
            &mut a,
            &club_header(method_id::club_membership::GET_STATE),
            method_id::club_membership::GET_STATE,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetStateResponseV3::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.state.unwrap().description.len(), 1);

        let req = GetStateRequestV3 {
            options: Some(ClubMembershipGetStateOptions {
                filter: vec![tavern_bgs::ClubMembershipFilter {
                    member_id: None,
                    r#type: Some(UniqueClubType {
                        program: Some(2),
                        name: Some("other".to_string()),
                    }),
                }],
            }),
        };
        let frames = handle_club_membership_service(
            &state,
            &mut a,
            &club_header(method_id::club_membership::GET_STATE),
            method_id::club_membership::GET_STATE,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetStateResponseV3::decode(parsed.body.unwrap()).unwrap();
        let st = resp.state.unwrap();
        assert!(st.description.is_empty());
        assert!(st.invitation.is_empty());

        // Shared settings update stores the position and pushes to the
        // subscribed session.
        let req = UpdateClubSharedSettingsRequest {
            options: Some(tavern_bgs::ClubSharedSettingsOptions {
                club_position: Some(ClubPosition {
                    club_id: vec![100, 200],
                }),
            }),
        };
        let frames = handle_club_membership_service(
            &state,
            &mut a,
            &club_header(method_id::club_membership::UPDATE_CLUB_SHARED_SETTINGS),
            method_id::club_membership::UPDATE_CLUB_SHARED_SETTINGS,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::CLUB_MEMBERSHIP_LISTENER_V1)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::club_membership_listener::ON_SHARED_SETTINGS_CHANGED)
        );
        let note = SharedSettingsChangedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.agent_id, Some(42));
        assert_eq!(
            note.assignment.unwrap().club_position.unwrap().club_id,
            vec![100, 200]
        );

        // Stream mentions: two stored; max_events=1 returns one.
        let req = GetStreamMentionsRequest {
            options: Some(tavern_bgs::GetEventOptions {
                max_events: Some(1),
                ..Default::default()
            }),
            fetch_messages: Some(false),
        };
        let frames = handle_club_membership_service(
            &state,
            &mut a,
            &club_header(method_id::club_membership::GET_STREAM_MENTIONS),
            method_id::club_membership::GET_STREAM_MENTIONS,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetStreamMentionsResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.mention.len(), 1);

        // Remove mention (10,1) and advance view time.
        let req = RemoveStreamMentionsRequest {
            mention_id: vec![TimeSeriesId {
                epoch: Some(10),
                position: Some(1),
            }],
        };
        let frames = handle_club_membership_service(
            &state,
            &mut a,
            &club_header(method_id::club_membership::REMOVE_STREAM_MENTIONS),
            method_id::club_membership::REMOVE_STREAM_MENTIONS,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::club_membership_listener::ON_STREAM_MENTION_REMOVED)
        );
        assert_eq!(state.club_stream_mentions.get(&42).unwrap().len(), 1);

        let frames = handle_club_membership_service(
            &state,
            &mut a,
            &club_header(method_id::club_membership::ADVANCE_STREAM_MENTION_VIEW_TIME),
            method_id::club_membership::ADVANCE_STREAM_MENTION_VIEW_TIME,
            Some(&AdvanceStreamMentionViewTimeRequest::default().encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::club_membership_listener::ON_STREAM_MENTION_ADVANCE_VIEW_TIME)
        );
        assert!(state.club_mention_view.get(&42).is_some());

        let frames = handle_club_membership_service(
            &state,
            &mut a,
            &club_header(method_id::club_membership::GET_STATE),
            method_id::club_membership::GET_STATE,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetStateResponseV3::decode(parsed.body.unwrap()).unwrap();
        let st = resp.state.unwrap();
        assert!(st.setting.is_some());
        assert!(st.mention_view.is_some());

        // Unsubscribe suppresses listener pushes.
        let frames = handle_club_membership_service(
            &state,
            &mut a,
            &club_header(method_id::club_membership::UNSUBSCRIBE),
            method_id::club_membership::UNSUBSCRIBE,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert!(parsed.body.is_none());
        let frames = handle_club_membership_service(
            &state,
            &mut a,
            &club_header(method_id::club_membership::ADVANCE_STREAM_MENTION_VIEW_TIME),
            method_id::club_membership::ADVANCE_STREAM_MENTION_VIEW_TIME,
            None,
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);

        let listener = Header {
            service_id: 1,
            method_id: Some(method_id::club_membership_listener::ON_CLUB_ADDED),
            token: 0,
            service_hash: Some(service_hash::CLUB_MEMBERSHIP_LISTENER_V1),
            is_response: Some(false),
            ..Default::default()
        };
        let frames = dispatch_frame(&state, &mut a, &listener, None)
            .await
            .unwrap();
        assert!(frames.is_empty());
    }

    /// Channel v2 + ChannelMembership v2: create channel, subscribe, join,
    /// send message, typing/attribute/privacy/member/role/suggestion
    /// notifications, leave, dissolve, membership state.
    #[tokio::test]
    async fn channel_and_channel_membership_flow() {
        let (state, mut a, mut b, _b_rx) = friends_state_with_sessions();
        let chan_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::CHANNEL_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        };
        let membership_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::CHANNEL_MEMBERSHIP_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        };

        // Both subscribe to ChannelMembershipListener.
        for s in [&mut a, &mut b] {
            let frames = handle_channel_membership_service(
                &state,
                s,
                &membership_header(method_id::channel_membership::SUBSCRIBE),
                method_id::channel_membership::SUBSCRIBE,
                None,
            )
            .await
            .unwrap();
            let mut buf = BytesMut::from(frames[0].as_ref());
            let parsed = parse_frame(&mut buf).unwrap().unwrap();
            let resp =
                SubscribeResponseV8::decode(parsed.body.unwrap_or_default()).unwrap_or_default();
            assert!(resp.state.unwrap().description.is_empty());
        }

        // A creates a channel; A (subscribed) gets OnChannelAdded.
        let create = CreateChannelRequest {
            options: Some(CreateChannelOptions {
                r#type: Some(UniqueChannelType {
                    program: Some(0x576f57),
                    channel_type: Some("chat".to_string()),
                }),
                name: Some("Test".to_string()),
                privacy_level: Some(3),
                attribute: vec![],
                member: Some(CreateMemberOptions::default()),
            }),
            ..Default::default()
        };
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::CREATE_CHANNEL),
            method_id::channel::CREATE_CHANNEL,
            Some(&create.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2, "NoData response + OnChannelAdded");
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::CHANNEL_MEMBERSHIP_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::channel_membership_listener::ON_CHANNEL_ADDED)
        );
        let note = ChannelAddedNotification::decode(parsed.body.unwrap()).unwrap();
        let membership = note.membership.unwrap();
        assert_eq!(membership.name.as_deref(), Some("Test"));
        let channel_id = membership.id.unwrap();
        let channel_key = channel_id.id.unwrap();

        // GetChannel returns the created channel with A as member.
        let req = GetChannelRequest {
            channel_id: Some(channel_id),
            ..Default::default()
        };
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::GET_CHANNEL),
            method_id::channel::GET_CHANNEL,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetChannelResponse::decode(parsed.body.unwrap()).unwrap();
        let channel = resp.channel.unwrap();
        assert_eq!(channel.member.len(), 1);
        assert_eq!(channel.member[0].account_id, Some(42));

        // GetPublicChannelTypes lists the unique channel type.
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::GET_PUBLIC_CHANNEL_TYPES),
            method_id::channel::GET_PUBLIC_CHANNEL_TYPES,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetPublicChannelTypesResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(resp.channel.len(), 1);

        // A subscribes to the channel.
        let req = SubscribeRequestV6 {
            channel_id: Some(channel_id),
            ..Default::default()
        };
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::SUBSCRIBE),
            method_id::channel::SUBSCRIBE,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = SubscribeResponseV7::decode(parsed.body.unwrap()).unwrap();
        assert!(resp.channel.is_some());

        // B joins; membership state now lists the channel for B.
        let join = JoinRequest {
            channel_id: Some(channel_id),
            member: Some(CreateMemberOptions::default()),
            ..Default::default()
        };
        handle_channel_service(
            &state,
            &mut b,
            &chan_header(method_id::channel::JOIN),
            method_id::channel::JOIN,
            Some(&join.encode_to_vec()),
        )
        .await
        .unwrap();
        let frames = handle_channel_membership_service(
            &state,
            &mut b,
            &membership_header(method_id::channel_membership::GET_STATE),
            method_id::channel_membership::GET_STATE,
            Some(&GetStateRequestV4::default().encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetStateResponseV4::decode(parsed.body.unwrap()).unwrap();
        let st = resp.state.unwrap();
        assert_eq!(st.description.len(), 1);
        assert_eq!(st.description[0].member_count, Some(2));

        // A sends a message; A's subscription returns OnSendMessage.
        let send = SendMessageRequest {
            channel_id: Some(channel_id),
            options: Some(SendMessageOptions {
                content: Some("hello".to_string()),
                attribute: vec![],
            }),
            ..Default::default()
        };
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::SEND_MESSAGE),
            method_id::channel::SEND_MESSAGE,
            Some(&send.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 2);
        let mut buf = BytesMut::from(frames[1].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::CHANNEL_LISTENER_V2)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::channel_listener::ON_SEND_MESSAGE)
        );
        let note = SendMessageNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.message.unwrap().content.as_deref(), Some("hello"));
        assert_eq!(state.channel_messages.get(&channel_key).unwrap().len(), 1);

        // Typing indicator push.
        let typing = SetTypingIndicatorRequestV2 {
            channel_id: Some(channel_id),
            action: Some(0),
            ..Default::default()
        };
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::SET_TYPING_INDICATOR),
            method_id::channel::SET_TYPING_INDICATOR,
            Some(&typing.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(
            frame_methods(&frames)
                .contains(&Some(method_id::channel_listener::ON_TYPING_INDICATOR))
        );

        // SetAttribute + SetPrivacyLevel mutate the channel and push.
        let attr = SetAttributeRequest {
            channel_id: Some(channel_id),
            attribute: vec![AttributeV2 {
                name: Some("k".to_string()),
                value: None,
            }],
            ..Default::default()
        };
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::SET_ATTRIBUTE),
            method_id::channel::SET_ATTRIBUTE,
            Some(&attr.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(
            frame_methods(&frames)
                .contains(&Some(method_id::channel_listener::ON_ATTRIBUTE_CHANGED))
        );
        let privacy = SetPrivacyLevelRequest {
            channel_id: Some(channel_id),
            privacy_level: Some(4),
            ..Default::default()
        };
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::SET_PRIVACY_LEVEL),
            method_id::channel::SET_PRIVACY_LEVEL,
            Some(&privacy.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(
            frame_methods(&frames)
                .contains(&Some(method_id::channel_listener::ON_PRIVACY_LEVEL_CHANGED))
        );
        let req = GetChannelRequest {
            channel_id: Some(channel_id),
            ..Default::default()
        };
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::GET_CHANNEL),
            method_id::channel::GET_CHANNEL,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetChannelResponse::decode(parsed.body.unwrap()).unwrap();
        let channel = resp.channel.unwrap();
        assert_eq!(channel.privacy_level, Some(4));
        assert_eq!(channel.attribute.len(), 1);

        // Member attribute + role changes.
        let ma = SetMemberAttributeRequest {
            channel_id: Some(channel_id),
            assignment: Some(AttributeAssignment {
                attribute: vec![AttributeV2 {
                    name: Some("rank".to_string()),
                    value: None,
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::SET_MEMBER_ATTRIBUTE),
            method_id::channel::SET_MEMBER_ATTRIBUTE,
            Some(&ma.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(frame_methods(&frames).contains(&Some(
            method_id::channel_listener::ON_MEMBER_ATTRIBUTE_CHANGED
        )));
        let assign = AssignRoleRequest {
            channel_id: Some(channel_id),
            assignment: Some(RoleAssignment {
                role: vec![5],
                ..Default::default()
            }),
            ..Default::default()
        };
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::ASSIGN_ROLE),
            method_id::channel::ASSIGN_ROLE,
            Some(&assign.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(
            frame_methods(&frames)
                .contains(&Some(method_id::channel_listener::ON_MEMBER_ROLE_CHANGED))
        );
        let unassign = UnassignRoleRequest {
            channel_id: Some(channel_id),
            assignment: Some(RoleAssignment {
                role: vec![5],
                ..Default::default()
            }),
            ..Default::default()
        };
        handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::UNASSIGN_ROLE),
            method_id::channel::UNASSIGN_ROLE,
            Some(&unassign.encode_to_vec()),
        )
        .await
        .unwrap();

        // Suggestion notification.
        let suggestion = SendSuggestionRequest {
            options: Some(SendSuggestionOptions {
                channel_id: Some(channel_id),
                ..Default::default()
            }),
            ..Default::default()
        };
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::SEND_SUGGESTION),
            method_id::channel::SEND_SUGGESTION,
            Some(&suggestion.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(
            frame_methods(&frames)
                .contains(&Some(method_id::channel_listener::ON_SUGGESTION_ADDED))
        );

        // B leaves; membership state is empty for B, channel still has A.
        let leave = LeaveRequest {
            channel_id: Some(channel_id),
            ..Default::default()
        };
        handle_channel_service(
            &state,
            &mut b,
            &chan_header(method_id::channel::LEAVE),
            method_id::channel::LEAVE,
            Some(&leave.encode_to_vec()),
        )
        .await
        .unwrap();
        let frames = handle_channel_membership_service(
            &state,
            &mut b,
            &membership_header(method_id::channel_membership::GET_STATE),
            method_id::channel_membership::GET_STATE,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetStateResponseV4::decode(parsed.body.unwrap()).unwrap();
        assert!(resp.state.unwrap().description.is_empty());

        // A dissolves the channel; A's membership state empties.
        let dissolve = DissolveChannelRequest {
            channel_id: Some(channel_id),
            ..Default::default()
        };
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::DISSOLVE_CHANNEL),
            method_id::channel::DISSOLVE_CHANNEL,
            Some(&dissolve.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(frame_methods(&frames).contains(&Some(
            method_id::channel_membership_listener::ON_CHANNEL_REMOVED
        )));
        let frames = handle_channel_membership_service(
            &state,
            &mut a,
            &membership_header(method_id::channel_membership::GET_STATE),
            method_id::channel_membership::GET_STATE,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp = GetStateResponseV4::decode(parsed.body.unwrap()).unwrap();
        assert!(resp.state.unwrap().description.is_empty());

        // GetJoinVoiceToken still returns an empty response; listener hashes
        // ignore inbound frames.
        let frames = handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::GET_JOIN_VOICE_TOKEN),
            method_id::channel::GET_JOIN_VOICE_TOKEN,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let resp =
            GetJoinVoiceTokenResponse::decode(parsed.body.unwrap_or_default()).unwrap_or_default();
        assert!(resp.credentials.is_none());

        let frames = handle_channel_membership_service(
            &state,
            &mut a,
            &membership_header(method_id::channel_membership::UNSUBSCRIBE),
            method_id::channel_membership::UNSUBSCRIBE,
            None,
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert!(parsed.body.is_none());

        for (hash, method) in [
            (
                service_hash::CHANNEL_LISTENER_V2,
                method_id::channel_listener::ON_MEMBER_ADDED,
            ),
            (
                service_hash::CHANNEL_MEMBERSHIP_LISTENER_V2,
                method_id::channel_membership_listener::ON_CHANNEL_ADDED,
            ),
        ] {
            let header = Header {
                service_id: 1,
                method_id: Some(method),
                token: 0,
                service_hash: Some(hash),
                is_response: Some(false),
                ..Default::default()
            };
            let frames = dispatch_frame(&state, &mut a, &header, None).await.unwrap();
            assert!(frames.is_empty());
        }
    }

    /// Channel invitations: accept adds the member, decline/revoke remove
    /// the invitation without adding; unknown/wrong-invitee calls no-op.
    #[tokio::test]
    async fn channel_invitation_flow() {
        let (state, mut a, mut b, _b_rx) = friends_state_with_sessions();
        let chan_header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::CHANNEL_SERVICE_V2),
            is_response: Some(false),
            ..Default::default()
        };
        let create = CreateChannelRequest {
            options: Some(CreateChannelOptions {
                name: Some("Invite".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };
        handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::CREATE_CHANNEL),
            method_id::channel::CREATE_CHANNEL,
            Some(&create.encode_to_vec()),
        )
        .await
        .unwrap();
        let (key, channel_id) = state
            .channels
            .iter()
            .find(|e| e.value().name.as_deref() == Some("Invite"))
            .map(|e| (*e.key(), e.value().id.unwrap()))
            .unwrap();
        let seed = |id: u64| {
            let invitation = ChannelInvitation {
                id: Some(id),
                channel: Some(ChannelDescription {
                    id: Some(channel_id),
                    ..Default::default()
                }),
                ..Default::default()
            };
            state.channel_invitations.insert(
                id,
                ChannelInvitationRecord {
                    from: 42,
                    to: 7,
                    invitation,
                },
            );
        };
        seed(10);
        seed(11);
        seed(12);

        // Wrong invitee (A) cannot accept B's invitation.
        let req = AcceptInvitationRequestV3 {
            channel_id: Some(channel_id),
            invitation_id: Some(10),
            ..Default::default()
        };
        handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::ACCEPT_INVITATION),
            method_id::channel::ACCEPT_INVITATION,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(state.channel_invitations.contains_key(&10));

        // B accepts: member added, invitation consumed.
        handle_channel_service(
            &state,
            &mut b,
            &chan_header(method_id::channel::ACCEPT_INVITATION),
            method_id::channel::ACCEPT_INVITATION,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(!state.channel_invitations.contains_key(&10));
        assert!(
            state
                .channels
                .get(&key)
                .unwrap()
                .member
                .iter()
                .any(|m| m.account_id == Some(7))
        );

        // B declines 11; A revokes 12.
        let req = DeclineInvitationRequestV2 {
            channel_id: Some(channel_id),
            invitation_id: Some(11),
            ..Default::default()
        };
        handle_channel_service(
            &state,
            &mut b,
            &chan_header(method_id::channel::DECLINE_INVITATION),
            method_id::channel::DECLINE_INVITATION,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(!state.channel_invitations.contains_key(&11));
        let req = RevokeInvitationRequestV3 {
            channel_id: Some(channel_id),
            invitation_id: Some(12),
            ..Default::default()
        };
        handle_channel_service(
            &state,
            &mut a,
            &chan_header(method_id::channel::REVOKE_INVITATION),
            method_id::channel::REVOKE_INVITATION,
            Some(&req.encode_to_vec()),
        )
        .await
        .unwrap();
        assert!(!state.channel_invitations.contains_key(&12));
    }

    /// Connection Bind (2) returns an empty BindResponse; Encrypt (6)
    /// returns NoData.
    #[tokio::test]
    async fn connection_bind_and_encrypt_acknowledge() {
        let state = session_test_state();
        let mut session = BgsSession::new("sess-bind".to_string(), Transport::Tcp);
        let header = |method: u32| Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::CONNECTION_SERVICE),
            is_response: Some(false),
            ..Default::default()
        };
        let frames = handle_connection_service(
            &state,
            &mut session,
            &header(method_id::connection::BIND),
            method_id::connection::BIND,
            Some(&tavern_bgs::BindRequest::default().encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(parsed.header.is_response, Some(true));
        assert_eq!(parsed.header.status, Some(0));
        assert!(
            parsed.body.is_none(),
            "empty BindResponse encodes to no body"
        );

        let frames = handle_connection_service(
            &state,
            &mut session,
            &header(method_id::connection::ENCRYPT),
            method_id::connection::ENCRYPT,
            Some(&EncryptRequest::default().encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(parsed.header.is_response, Some(true));
        assert!(parsed.body.is_none());
    }
    fn club_service_header(method: u32) -> Header {
        Header {
            service_id: 1,
            method_id: Some(method),
            token: 0,
            service_hash: Some(service_hash::CLUB_SERVICE_V1),
            is_response: Some(false),
            ..Default::default()
        }
    }

    /// ClubService v1: create a club with a stream, subscribe, join,
    /// send a message and receive ClubListener pushes; unproven bindings
    /// are no-ops.
    #[tokio::test]
    async fn club_service_create_subscribe_message_flow() {
        let (state, mut a, mut b, mut b_rx) = friends_state_with_sessions();
        let create = CreateRequest {
            options: Some(ClubCreateOptions {
                r#type: Some(UniqueClubType {
                    program: Some(0x576f57),
                    name: Some("Test".to_string()),
                }),
                name: Some("Test Club".to_string()),
                stream: Some(CreateStreamOptions {
                    name: Some("General".to_string()),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        let frames = handle_club_service(
            &state,
            &mut a,
            &club_service_header(method_id::club::CREATE),
            method_id::club::CREATE,
            Some(&create.encode_to_vec()),
        )
        .await
        .unwrap();
        assert_eq!(frames.len(), 1);
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let created = CreateResponse::decode(parsed.body.unwrap()).unwrap();
        let club_id = created.club_id.unwrap();
        let stream_id = state
            .club_streams
            .get(&club_id)
            .and_then(|m| m.iter().next().map(|e| *e.key()))
            .unwrap();

        // Both subscribe; each receives its own SubscribeNotification push.
        for s in [&mut a, &mut b] {
            let req = SubscribeRequestV8 {
                club_id: Some(club_id),
                ..Default::default()
            };
            let frames = handle_club_service(
                &state,
                s,
                &club_service_header(method_id::club::SUBSCRIBE),
                method_id::club::SUBSCRIBE,
                Some(&req.encode_to_vec()),
            )
            .await
            .unwrap();
            assert_eq!(frames.len(), 2, "NoData + SubscribeNotification");
        }
        // B also gets A's later message through its push channel.
        let join = JoinRequestV2 {
            club_id: Some(club_id),
            ..Default::default()
        };
        let frames = handle_club_service(
            &state,
            &mut b,
            &club_service_header(method_id::club::JOIN),
            method_id::club::JOIN,
            Some(&join.encode_to_vec()),
        )
        .await
        .unwrap();
        // B received its own MemberAdded push in frames[1] (subscribed).
        assert_eq!(frames.len(), 2);

        // macOS-bna-proven GetMember / GetStream / GetSuggestion bindings.
        let member_req = GetMemberRequest {
            club_id: Some(club_id),
            member_id: Some(club_member_id(7)),
            ..Default::default()
        };
        let frames = handle_club_service(
            &state,
            &mut a,
            &club_service_header(method_id::club::GET_MEMBER),
            method_id::club::GET_MEMBER,
            Some(&member_req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let member = GetMemberResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(
            member
                .member
                .and_then(|m| m.id)
                .and_then(|id| id.account_id),
            Some(7)
        );

        let stream_req = GetStreamRequest {
            club_id: Some(club_id),
            stream_id: Some(stream_id),
            ..Default::default()
        };
        let frames = handle_club_service(
            &state,
            &mut a,
            &club_service_header(method_id::club::GET_STREAM),
            method_id::club::GET_STREAM,
            Some(&stream_req.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let stream = GetStreamResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(stream.stream.and_then(|s| s.id), Some(stream_id));

        let suggestion_req = SendSuggestionRequestV2 {
            club_id: Some(club_id),
            options: Some(SendSuggestionOptionsV2 {
                target_id: Some(club_member_id(7)),
                ..Default::default()
            }),
            ..Default::default()
        };
        handle_club_service(
            &state,
            &mut a,
            &club_service_header(method_id::club::SEND_SUGGESTION),
            method_id::club::SEND_SUGGESTION,
            Some(&suggestion_req.encode_to_vec()),
        )
        .await
        .unwrap();
        let suggestion_id = state
            .club_suggestions
            .get(&club_id)
            .and_then(|m| m.iter().next().map(|e| *e.key()))
            .unwrap();
        let get_suggestion = GetSuggestionRequest {
            club_id: Some(club_id),
            suggestion_id: Some(suggestion_id),
            ..Default::default()
        };
        let frames = handle_club_service(
            &state,
            &mut a,
            &club_service_header(method_id::club::GET_SUGGESTION),
            method_id::club::GET_SUGGESTION,
            Some(&get_suggestion.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let suggestion = GetSuggestionResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(
            suggestion.suggestion.and_then(|s| s.id),
            Some(suggestion_id)
        );
        // B is subscribed: drain the suggestion push before the message push.
        let pushed = b_rx.try_recv().expect("B got SuggestionAdded");
        let mut buf = BytesMut::from(pushed.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::club_listener::ON_SUGGESTION_ADDED)
        );

        let msg = CreateMessageRequest {
            club_id: Some(club_id),
            stream_id: Some(stream_id),
            options: Some(CreateMessageOptions {
                content: Some("hello".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let frames = handle_club_service(
            &state,
            &mut a,
            &club_service_header(method_id::club::CREATE_MESSAGE),
            method_id::club::CREATE_MESSAGE,
            Some(&msg.encode_to_vec()),
        )
        .await
        .unwrap();
        // A is subscribed, so club_notify returns its own push too.
        assert_eq!(frames.len(), 2);
        let pushed = b_rx.try_recv().expect("B got StreamMessageAdded");
        let mut buf = BytesMut::from(pushed.as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        assert_eq!(
            parsed.header.service_hash,
            Some(service_hash::CLUB_LISTENER_V1)
        );
        assert_eq!(
            parsed.header.method_id,
            Some(method_id::club_listener::ON_STREAM_MESSAGE_ADDED)
        );
        let note = StreamMessageAddedNotification::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(note.club_id, Some(club_id));
        assert_eq!(note.stream_id, Some(stream_id));

        let history = GetStreamHistoryRequest {
            club_id: Some(club_id),
            stream_id: Some(stream_id),
            ..Default::default()
        };
        let frames = handle_club_service(
            &state,
            &mut a,
            &club_service_header(method_id::club::GET_STREAM_HISTORY),
            method_id::club::GET_STREAM_HISTORY,
            Some(&history.encode_to_vec()),
        )
        .await
        .unwrap();
        let mut buf = BytesMut::from(frames[0].as_ref());
        let parsed = parse_frame(&mut buf).unwrap().unwrap();
        let hist = GetStreamHistoryResponse::decode(parsed.body.unwrap()).unwrap();
        assert_eq!(hist.message.len(), 1);
        assert_eq!(
            hist.message[0]
                .content_chain
                .first()
                .unwrap()
                .content
                .as_deref(),
            Some("hello")
        );

        // Unproven bindings (AddMember 0x1d, GetInvitation 0x36,
        // SetMessagePinned 0x99) return no frames (PLAN §E7 audit).
        for method in [
            method_id::club::ADD_MEMBER,
            method_id::club::GET_INVITATION,
            method_id::club::SET_MESSAGE_PINNED,
        ] {
            let frames =
                handle_club_service(&state, &mut a, &club_service_header(method), method, None)
                    .await
                    .unwrap();
            assert!(frames.is_empty(), "unproven ClubService method {method:#x}");
        }
    }
}
