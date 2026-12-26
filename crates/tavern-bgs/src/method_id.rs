// SPDX-License-Identifier: AGPL-3.0-only

//! BGS protocol method IDs.
//!
//! Per-service constants for the `method_id` field in the RPC header.
//! Sourced from the reverse-engineering routing table at
//! `management/src/reverse-engineering/`.

/// ConnectionService (0x65446991) — v1 and v2 identical.
pub mod connection {
    pub const CONNECT: u32 = 1;
    pub const BIND: u32 = 2;
    pub const ECHO: u32 = 3;
    pub const FORCE_DISCONNECT: u32 = 4;
    pub const KEEP_ALIVE: u32 = 5;
    pub const ENCRYPT: u32 = 6;
    pub const REQUEST_DISCONNECT: u32 = 7;
}

/// AuthenticationServer (v1: 0x0DECFC01, v2: 0xC02F8216).
pub mod authentication {
    pub const LOGON: u32 = 1;
    /// v2 only: VerifyAuthToken.
    pub const VERIFY_AUTH_TOKEN: u32 = 2;
    /// v2 only: GenerateAuthToken.
    pub const GENERATE_AUTH_TOKEN: u32 = 3;
    /// v1: GenerateSSOToken.
    pub const GENERATE_TOKEN: u32 = 5;
    /// v1: VerifyWebCredentials.
    pub const VERIFY_CREDENTIALS: u32 = 7;
    pub const GENERATE_WEB_CREDENTIALS: u32 = 8;
    /// v1: SelectGameAccount (method 6, deprecated) — the 1.13.2 client
    /// never dispatches it (game-account selection is local; the realm
    /// join carries the account). Kept for proto accuracy.
    pub const SELECT_GAME_ACCOUNT: u32 = 6;
    pub const LOGON_UPDATE: u32 = 10;
}

/// AuthenticationListener (v1: 0x71240E35, v2: 0x9DA8116B) — server pushes.
/// Canonical v1 ids from protobuf-decompiler 1.13.2.31650
/// authentication_service.proto AuthenticationListener: OnServerStateChange=4,
/// OnLogonComplete=5, OnMemModuleLoad=6, OnLogonUpdate=10,
/// OnVersionInfoUpdated=11, OnLogonQueueUpdate=12, OnLogonQueueEnd=13,
/// OnGameAccountSelected=14.
pub mod authentication_listener {
    pub const ON_LOGON_COMPLETE: u32 = 5;
    pub const ON_LOGON_QUEUE_UPDATE: u32 = 12;
    pub const ON_LOGON_QUEUE_END: u32 = 13;
    /// v2 listener (0x9DA8116B) ids — distinct numbering from the v1
    /// listener (0x71240E35). Verified in the v2 client descriptors.
    pub const ON_LOGON_COMPLETE_V2: u32 = 1;
    pub const ON_LOGON_QUEUE_UPDATE_V2: u32 = 2;
    pub const ON_LOGON_QUEUE_END_V2: u32 = 3;
    pub const ON_EXTERNAL_CHALLENGE: u32 = 4;
}

/// AccountService (v1: 0x62DA0891, v2: 0x22DC2464).
pub mod account {
    pub const RESOLVE_ACCOUNT: u32 = 13;
    /// 1.13.2-1.14.3 only; returns NoData. Dropped in 1.14.4.
    pub const IS_IGR_ADDRESS: u32 = 15;
    pub const SUBSCRIBE: u32 = 25;
    pub const UNSUBSCRIBE: u32 = 26;
    pub const GET_ACCOUNT_STATE: u32 = 30;
    pub const GET_GAME_ACCOUNT_STATE: u32 = 31;
    pub const GET_LICENSES: u32 = 32;
    pub const GET_GAME_TIME_REMAINING_INFO: u32 = 33;
    pub const GET_GAME_SESSION_INFO: u32 = 34;
    pub const GET_CAIS_INFO: u32 = 35;
    pub const GET_AUTHORIZED_DATA: u32 = 37;
    pub const GET_SIGNED_ACCOUNT_STATE: u32 = 44;
    /// 1.14.4+ only (51829 descriptor); 1.13.2-1.14.3 do not have it.
    pub const GET_ACCOUNT_INFO_V1: u32 = 45;
    /// 1.14.4+ only; 1.13.2-1.14.3 do not have it.
    pub const GET_ACCOUNT_PLATFORM_RESTRICTIONS_V1: u32 = 46;
    /// v2 AccountService (0x22DC2464) method ids — distinct numbering
    /// from the v1 service. Verified in the v2 client descriptors.
    pub const GET_SIGNED_ACCOUNT_STATE_V2: u32 = 1;
    /// 1.60.1.70245+ only; absent from the 1.15.9.69722 descriptor.
    pub const GET_AUTHORIZED_DATA_V2: u32 = 99;
    pub const GET_ACCOUNT_INFO: u32 = 101;
    pub const GET_OPT_INS_V2: u32 = 103;
    pub const GET_RESTRICTION_V2: u32 = 104;
    pub const GET_SECURITY_STATUS_V2: u32 = 105;
    pub const GET_CAIS_V2: u32 = 106;
    pub const GET_PARENTAL_CONTROL_V2: u32 = 107;
    pub const GET_GAME_ACCOUNT_LINKS_V2: u32 = 108;
    pub const GET_GAME_ACCOUNT_INFO: u32 = 201;
    pub const GET_GAME_ACCOUNT_RESTRICTION: u32 = 203;
}

/// Resources (v1: 0xECBE75BA) — title icons. GetTitleIcons is 1.14.4+
/// only; 1.13.2/1.14.3 carry GetContentHandle (1) alone.
pub mod resources {
    pub const GET_CONTENT_HANDLE: u32 = 1;
    pub const GET_TITLE_ICONS: u32 = 2;
}

/// SessionService (v2: 0x7B37D770) — desktop app only.
pub mod session {
    pub const CREATE_SESSION: u32 = 1;
    pub const RESTORE_SESSION: u32 = 2;
    pub const DESTROY_SESSION: u32 = 3;
    pub const GET_SIGNED_SESSION_STATE: u32 = 4;
    pub const GET_SESSION_STATE: u32 = 5;
    pub const MARK_SESSION_ALIVE: u32 = 6;
}

/// SessionListener (v2: 0xBCA72135) — desktop push frames (S→C).
/// Method ids verified in the bna 2.50.6 session_listener.proto; there
/// is no method 3.
pub mod session_listener {
    pub const ON_SESSION_CREATED: u32 = 1;
    pub const ON_SESSION_DESTROYED: u32 = 2;
    pub const ON_SESSION_GAME_TIME_WARNING: u32 = 4;
    pub const ON_SESSION_QUEUE_UPDATED: u32 = 5;
    pub const ON_SESSION_QUEUE_END: u32 = 6;
}

/// GameUtilities (v1: 0x3FC1274D, v2: 0x5DBB51C2) — bidir.
pub mod game_utilities {
    pub const PROCESS_CLIENT_REQUEST: u32 = 1;
    /// v2 GameUtilities (0x5DBB51C2): realm commands travel on
    /// ProcessTask instead of ProcessClientRequest.
    pub const PROCESS_TASK: u32 = 1;
    pub const GET_PLAYER_VARIABLES: u32 = 3;
    pub const GET_ACHIEVEMENTS_FILE: u32 = 9;
    /// v1 only, 1.14.0+ (40618 descriptor).
    pub const GET_ALL_VALUES_FOR_ATTRIBUTE: u32 = 10;
    /// v1 only, 1.14.0+ (40618 descriptor).
    pub const REGISTER_UTILITIES: u32 = 11;
    /// v1 only, 1.14.0+ (40618 descriptor); returns NO_RESPONSE.
    pub const UNREGISTER_UTILITIES: u32 = 12;
    /// v2 GameUtilities (0x5DBB51C2) has exactly ProcessTask (1) and
    /// GetAllValuesForAttribute (2) — verified in the 1.15.9.69722
    /// game_utilities_service.proto.
    pub const GET_ALL_VALUES_FOR_ATTRIBUTE_V2: u32 = 2;
}

/// WhisperService v2 (0xFEE1AA14) — v2 game client and desktop (G4-G6).
pub mod whisper {
    pub const SUBSCRIBE: u32 = 1;
    pub const UNSUBSCRIBE: u32 = 2;
    pub const GET_WHISPER_HISTORY: u32 = 3;
    pub const SEND_WHISPER: u32 = 4;
    pub const ADVANCE_VIEW_TIME: u32 = 5;
    pub const ADVANCE_CLEAR_TIME: u32 = 6;
    pub const SET_TYPING_INDICATOR: u32 = 7;
}

/// WhisperListener v2 (0x62615E21) — server pushes (S→C), G4-G6.
pub mod whisper_listener {
    pub const ON_WHISPER: u32 = 1;
    pub const ON_WHISPER_ECHO: u32 = 2;
    pub const ON_WHISPER_UPDATED: u32 = 3;
    pub const ON_ADVANCE_VIEW_TIME: u32 = 4;
    pub const ON_ADVANCE_CLEAR_TIME: u32 = 5;
    pub const ON_TYPING_INDICATOR: u32 = 6;
}

/// SocialNetworkService v2 (0x4D9BC79B) — desktop app (G6).
pub mod social_network {
    pub const GET_FACEBOOK_AUTH_CODE: u32 = 1;
    pub const GET_FACEBOOK_BNET_FRIENDS: u32 = 2;
    pub const GET_FACEBOOK_SETTINGS: u32 = 3;
    pub const GET_FACEBOOK_ACCOUNT_LINK_STATUS: u32 = 4;
}

/// SocialNetworkListener v2 (0x4E04F430) — desktop push (S→C), G6.
pub mod social_network_listener {
    pub const ON_FACEBOOK_BNET_FRIEND_LIST_RECEIVED: u32 = 1;
}

/// RecentPlayersService v1 (0xDD1CE7C2) — desktop app (G6).
pub mod recent_players {
    pub const SUBSCRIBE: u32 = 1;
    pub const UNSUBSCRIBE: u32 = 2;
    pub const GET_STATE: u32 = 3;
    pub const ADD_RECENT_PLAYERS: u32 = 4;
    pub const CLEAR_RECENT_PLAYERS: u32 = 5;
}

/// RecentPlayersListener v1 (0xC20832AF) — desktop pushes (S→C), G6.
pub mod recent_players_listener {
    pub const ON_RECENT_PLAYERS_ADDED: u32 = 1;
    pub const ON_RECENT_PLAYERS_REMOVED: u32 = 2;
}

/// DiagService (0xB96F5297) — desktop app (G6).
pub mod diag {
    pub const GET_VAR: u32 = 1;
    pub const SET_VAR: u32 = 2;
    pub const QUERY: u32 = 3;
}

/// PublicationListener (0x9E8758D9) — desktop push (S→C), G6.
pub mod publication_listener {
    pub const ON_PUBLICATION_RECEIVED: u32 = 1;
}

/// VoiceService (0x4FBC6B97) — desktop app (G6).
pub mod voice {
    pub const CREATE_LOGIN_CREDENTIALS: u32 = 1;
    pub const CREATE_CHANNEL_STT_TOKEN: u32 = 2;
}

/// UserManagerService (0x3E19268A) — v1 game client (G0-G2).
pub mod user_manager {
    pub const SUBSCRIBE: u32 = 1;
    pub const ADD_RECENT_PLAYERS: u32 = 10;
    pub const CLEAR_RECENT_PLAYERS: u32 = 11;
    pub const BLOCK_PLAYER: u32 = 20;
    pub const UNBLOCK_PLAYER: u32 = 21;
    pub const BLOCK_PLAYER_FOR_SESSION: u32 = 40;
    pub const UNSUBSCRIBE: u32 = 51;
}

/// UserManagerNotify (0xBC872C22) — server pushes (S→C), G0-G2.
pub mod user_manager_notify {
    pub const ON_BLOCKED_PLAYER_ADDED: u32 = 1;
    pub const ON_BLOCKED_PLAYER_REMOVED: u32 = 2;
    pub const ON_RECENT_PLAYERS_ADDED: u32 = 11;
    pub const ON_RECENT_PLAYERS_REMOVED: u32 = 12;
}

/// ChannelService v2 (0x798D39D1) — desktop app (G6).
pub mod channel {
    pub const CREATE_CHANNEL: u32 = 2;
    pub const DISSOLVE_CHANNEL: u32 = 3;
    pub const GET_CHANNEL: u32 = 4;
    pub const GET_PUBLIC_CHANNEL_TYPES: u32 = 5;
    pub const FIND_CHANNEL: u32 = 6;
    pub const SUBSCRIBE: u32 = 10;
    pub const UNSUBSCRIBE: u32 = 11;
    pub const SET_ATTRIBUTE: u32 = 21;
    pub const SET_PRIVACY_LEVEL: u32 = 22;
    pub const SEND_MESSAGE: u32 = 23;
    pub const SET_TYPING_INDICATOR: u32 = 24;
    pub const JOIN: u32 = 30;
    pub const LEAVE: u32 = 31;
    pub const KICK: u32 = 32;
    pub const SET_MEMBER_ATTRIBUTE: u32 = 40;
    pub const ASSIGN_ROLE: u32 = 41;
    pub const UNASSIGN_ROLE: u32 = 42;
    pub const SEND_INVITATION: u32 = 50;
    pub const ACCEPT_INVITATION: u32 = 51;
    pub const DECLINE_INVITATION: u32 = 52;
    pub const REVOKE_INVITATION: u32 = 53;
    pub const SEND_SUGGESTION: u32 = 60;
    pub const GET_JOIN_VOICE_TOKEN: u32 = 70;
}

/// ChannelListener v2 (0x1AE52686) — desktop pushes (S→C), G6.
pub mod channel_listener {
    pub const ON_MEMBER_ADDED: u32 = 3;
    pub const ON_MEMBER_REMOVED: u32 = 4;
    pub const ON_MEMBER_ATTRIBUTE_CHANGED: u32 = 5;
    pub const ON_MEMBER_ROLE_CHANGED: u32 = 6;
    pub const ON_SEND_MESSAGE: u32 = 10;
    pub const ON_TYPING_INDICATOR: u32 = 11;
    pub const ON_ATTRIBUTE_CHANGED: u32 = 16;
    pub const ON_PRIVACY_LEVEL_CHANGED: u32 = 17;
    pub const ON_INVITATION_ADDED: u32 = 18;
    pub const ON_INVITATION_REMOVED: u32 = 19;
    pub const ON_SUGGESTION_ADDED: u32 = 20;
}

/// ChannelMembershipService v2 (0x7E525E99) — desktop app (G6).
pub mod channel_membership {
    pub const SUBSCRIBE: u32 = 1;
    pub const UNSUBSCRIBE: u32 = 2;
    pub const GET_STATE: u32 = 3;
}

/// ChannelMembershipListener v2 (0x018007BE) — desktop pushes (S→C), G6.
pub mod channel_membership_listener {
    pub const ON_CHANNEL_ADDED: u32 = 1;
    pub const ON_CHANNEL_REMOVED: u32 = 2;
    pub const ON_RECEIVED_INVITATION_ADDED: u32 = 3;
    pub const ON_RECEIVED_INVITATION_REMOVED: u32 = 4;
}

/// ClubMembershipService (0x94B94786) — all client generations (G0-G6).
pub mod club_membership {
    pub const SUBSCRIBE: u32 = 1;
    pub const UNSUBSCRIBE: u32 = 2;
    pub const GET_STATE: u32 = 3;
    pub const UPDATE_CLUB_SHARED_SETTINGS: u32 = 4;
    pub const GET_STREAM_MENTIONS: u32 = 5;
    pub const REMOVE_STREAM_MENTIONS: u32 = 6;
    pub const ADVANCE_STREAM_MENTION_VIEW_TIME: u32 = 7;
}

/// ClubMembershipListener (0x2B34597B) — server pushes (S→C), G0-G6.
pub mod club_membership_listener {
    pub const ON_CLUB_ADDED: u32 = 1;
    pub const ON_CLUB_REMOVED: u32 = 2;
    pub const ON_RECEIVED_INVITATION_ADDED: u32 = 3;
    pub const ON_RECEIVED_INVITATION_REMOVED: u32 = 4;
    pub const ON_SHARED_SETTINGS_CHANGED: u32 = 5;
    pub const ON_STREAM_MENTION_ADDED: u32 = 6;
    pub const ON_STREAM_MENTION_REMOVED: u32 = 7;
    pub const ON_STREAM_MENTION_ADVANCE_VIEW_TIME: u32 = 8;
}

/// ClubService v1 (0xE273DE0E) — binary-only service (bna + G1-G5
/// routing keys; PLAN §E7). Method ids verified from bna 2.50.6
/// registration code.
pub mod club {
    pub const SUBSCRIBE: u32 = 1;
    pub const UNSUBSCRIBE: u32 = 2;
    pub const CREATE: u32 = 3;
    pub const DESTROY: u32 = 4;
    pub const GET_DESCRIPTION: u32 = 5;
    pub const GET_CLUB_TYPE: u32 = 6;
    pub const UPDATE_CLUB_STATE: u32 = 7;
    pub const UPDATE_CLUB_SETTINGS: u32 = 8;
    pub const ADD_MEMBER: u32 = 0x1d;
    pub const JOIN: u32 = 0x1e;
    pub const LEAVE: u32 = 0x1f;
    pub const KICK: u32 = 0x20;
    pub const GET_MEMBER: u32 = 0x21;
    pub const GET_MEMBERS: u32 = 0x22;
    pub const UPDATE_MEMBER_STATE: u32 = 0x23;
    pub const UPDATE_SUBSCRIBER_STATE: u32 = 0x24;
    pub const ASSIGN_ROLE: u32 = 0x25;
    pub const UNASSIGN_ROLE: u32 = 0x26;
    pub const SEND_INVITATION: u32 = 0x32;
    pub const ACCEPT_INVITATION: u32 = 0x33;
    pub const DECLINE_INVITATION: u32 = 0x34;
    pub const REVOKE_INVITATION: u32 = 0x35;
    pub const GET_INVITATION: u32 = 0x36;
    pub const GET_INVITATIONS: u32 = 0x37;
    pub const SEND_SUGGESTION: u32 = 0x3c;
    pub const ACCEPT_SUGGESTION: u32 = 0x3d;
    pub const DECLINE_SUGGESTION: u32 = 0x3e;
    pub const GET_SUGGESTION: u32 = 0x3f;
    pub const GET_SUGGESTIONS: u32 = 0x40;
    pub const CREATE_TICKET: u32 = 0x46;
    pub const DESTROY_TICKET: u32 = 0x47;
    pub const REDEEM_TICKET: u32 = 0x48;
    pub const GET_TICKET: u32 = 0x49;
    pub const GET_TICKETS: u32 = 0x4a;
    pub const ADD_BAN: u32 = 0x50;
    pub const REMOVE_BAN: u32 = 0x51;
    pub const GET_BAN: u32 = 0x52;
    pub const GET_BANS: u32 = 0x53;
    pub const SUBSCRIBE_STREAM: u32 = 0x64;
    pub const UNSUBSCRIBE_STREAM: u32 = 0x65;
    pub const CREATE_STREAM: u32 = 0x66;
    pub const DESTROY_STREAM: u32 = 0x67;
    pub const GET_STREAM: u32 = 0x68;
    pub const GET_STREAMS: u32 = 0x69;
    pub const UPDATE_STREAM_STATE: u32 = 0x6a;
    pub const SET_STREAM_FOCUS: u32 = 0x6b;
    pub const GET_STREAM_VOICE_TOKEN: u32 = 0x6c;
    pub const KICK_FROM_STREAM_VOICE: u32 = 0x6d;
    pub const CREATE_MESSAGE: u32 = 0x96;
    pub const DESTROY_MESSAGE: u32 = 0x97;
    pub const EDIT_MESSAGE: u32 = 0x98;
    pub const SET_MESSAGE_PINNED: u32 = 0x99;
    pub const SET_TYPING_INDICATOR: u32 = 0x9a;
    pub const ADVANCE_STREAM_VIEW_TIME: u32 = 0x9b;
    pub const GET_STREAM_HISTORY: u32 = 0x9c;
    pub const GET_STREAM_MESSAGE: u32 = 0x9d;
}

/// ClubListener v1 (0x80909D73) — binary-only push service (S→C),
/// bna + G1-G5 routing keys; PLAN §E7.
pub mod club_listener {
    pub const ON_SUBSCRIBE: u32 = 1;
    pub const ON_UNSUBSCRIBE: u32 = 2;
    pub const ON_STATE_CHANGED: u32 = 3;
    pub const ON_SETTINGS_CHANGED: u32 = 4;
    pub const ON_MEMBER_ADDED: u32 = 0x1e;
    pub const ON_MEMBER_REMOVED: u32 = 0x1f;
    pub const ON_MEMBER_STATE_CHANGED: u32 = 0x20;
    pub const ON_SUBSCRIBER_STATE_CHANGED: u32 = 0x21;
    pub const ON_MEMBER_ROLE_CHANGED: u32 = 0x22;
    pub const ON_INVITATION_ADDED: u32 = 0x32;
    pub const ON_INVITATION_REMOVED: u32 = 0x33;
    pub const ON_SUGGESTION_ADDED: u32 = 0x46;
    pub const ON_SUGGESTION_REMOVED: u32 = 0x47;
    pub const ON_STREAM_ADDED: u32 = 0x64;
    pub const ON_STREAM_REMOVED: u32 = 0x65;
    pub const ON_STREAM_STATE_CHANGED: u32 = 0x66;
    pub const ON_STREAM_MESSAGE_ADDED: u32 = 0x96;
    pub const ON_STREAM_MESSAGE_UPDATED: u32 = 0x98;
    pub const ON_STREAM_TYPING_INDICATOR: u32 = 0x99;
    pub const ON_STREAM_UNREAD_INDICATOR: u32 = 0x9a;
    pub const ON_STREAM_ADVANCE_VIEW_TIME: u32 = 0x9b;
}

/// Legacy NotificationService v1 (0x0CBE3C43) — binary-only legacy
/// service; registered with plain method ids (no 0x40000000 routing flag).
/// bna and G1-G3 routing keys; PLAN §E7.
pub mod notification_v1 {
    pub const SEND_NOTIFICATION: u32 = 1;
    pub const SUBSCRIBE: u32 = 6;
    pub const UNSUBSCRIBE: u32 = 7;
    pub const PUBLISH: u32 = 8;
}

/// Legacy NotificationListener v1 (0xE1CB2EA8) — binary-only push.
/// OnNotificationReceived uses routing key 0x80000001 (not 0xC0000000).
/// bna and G1-G3 routing keys; PLAN §E7.
pub mod notification_listener_v1 {
    pub const ON_NOTIFICATION_RECEIVED: u32 = 1;
}

/// ReportService v1 (0x7CAF61C9) — v1 game client (G0-G2).
pub mod report_v1 {
    pub const SEND_REPORT: u32 = 1;
    pub const SUBMIT_REPORT: u32 = 2;
}

/// ReportService v2 legacy (0x3A4218FB) — v1 game client (G0-G3).
pub mod report_v2_legacy {
    pub const SUBMIT_REPORT: u32 = 1;
}

/// ReportService v3 (0xC341E463) — v2 game client and desktop (G4-G6).
pub mod report_v3 {
    pub const SUBMIT_REPORT: u32 = 1;
}

/// BlockListService (0x8E8F5FB0) — v2 game client and desktop (G3-G6).
/// PassExternalBlockList (7) exists in G4/G5 only.
pub mod block_list {
    pub const SUBSCRIBE: u32 = 1;
    pub const UNSUBSCRIBE: u32 = 2;
    pub const GET_STATE: u32 = 3;
    pub const BLOCK_PLAYER: u32 = 4;
    pub const UNBLOCK_PLAYER: u32 = 5;
    pub const BLOCK_PLAYER_FOR_SESSION: u32 = 6;
    pub const PASS_EXTERNAL_BLOCK_LIST: u32 = 7;
}

/// BlockListListener (0xB5DD8A75) — server pushes (S→C), G3-G6.
pub mod block_list_listener {
    pub const ON_BLOCKED_PLAYER_ADDED: u32 = 1;
    pub const ON_BLOCKED_PLAYER_REMOVED: u32 = 2;
}

/// NotificationService v2 (0xF8E1EB98) — v2 game client and desktop (G4-G6).
pub mod notification {
    pub const SEND_NOTIFICATION: u32 = 1;
}

/// NotificationListener v2 (0x2362BECD) — server push (S→C), G4-G6.
pub mod notification_listener {
    pub const ON_NOTIFICATION_RECEIVED: u32 = 1;
}

/// PresenceService v1 (0xFA0796FF) — v1 game client (G0-G3).
/// Ownership (5) and SubscribeNotification (7) exist in G0 only.
pub mod presence_v1 {
    pub const SUBSCRIBE: u32 = 1;
    pub const UNSUBSCRIBE: u32 = 2;
    pub const UPDATE: u32 = 3;
    pub const QUERY: u32 = 4;
    pub const OWNERSHIP: u32 = 5;
    pub const SUBSCRIBE_NOTIFICATION: u32 = 7;
    pub const BATCH_SUBSCRIBE: u32 = 8;
    pub const BATCH_UNSUBSCRIBE: u32 = 9;
}

/// PresenceListener v1 (0x890AB85F) — server pushes (S→C), G0-G3.
pub mod presence_listener_v1 {
    pub const ON_SUBSCRIBE: u32 = 1;
    pub const ON_STATE_CHANGED: u32 = 2;
}

/// PresenceService v2 (0x138D200C) — presence field updates/queries,
/// v2 game client and desktop (G4-G6). Method ids are non-contiguous
/// (presence_service.proto, 1.15.9.69722 .. 1.60.1.71619).
pub mod presence {
    pub const BATCH_SUBSCRIBE: u32 = 3;
    pub const BATCH_UNSUBSCRIBE: u32 = 4;
    pub const QUERY: u32 = 5;
    pub const UPDATE: u32 = 6;
}

/// PresenceListener v2 (0xF4729709) — server pushes (S→C), G4-G6.
pub mod presence_listener {
    pub const ON_PRESENCE_STATE_UPDATED: u32 = 1;
    pub const ON_SUBSCRIBE_FAILURE: u32 = 2;
}

/// FriendsService v1 (0xA3DDB1BD) — v1 game client (G0-G3).
/// Method ids have a gap at 7; verified in 1.13.2.31650 and
/// 1.14.0.40618 friends_service.proto.
pub mod friends_v1 {
    pub const SUBSCRIBE: u32 = 1;
    pub const SEND_INVITATION: u32 = 2;
    pub const ACCEPT_INVITATION: u32 = 3;
    pub const REVOKE_INVITATION: u32 = 4;
    pub const DECLINE_INVITATION: u32 = 5;
    pub const IGNORE_INVITATION: u32 = 6;
    pub const REMOVE_FRIEND: u32 = 8;
    pub const VIEW_FRIENDS: u32 = 9;
    pub const UPDATE_FRIEND_STATE: u32 = 10;
    pub const UNSUBSCRIBE: u32 = 11;
    pub const REVOKE_ALL_INVITATIONS: u32 = 12;
    pub const GET_FRIEND_LIST: u32 = 13;
    pub const CREATE_FRIENDSHIP: u32 = 14;
}

/// FriendsNotify v1 (0x6F259A13) — server pushes (S→C), G0-G3.
pub mod friends_notify_v1 {
    pub const ON_FRIEND_ADDED: u32 = 1;
    pub const ON_FRIEND_REMOVED: u32 = 2;
    pub const ON_RECEIVED_INVITATION_ADDED: u32 = 3;
    pub const ON_RECEIVED_INVITATION_REMOVED: u32 = 4;
    pub const ON_SENT_INVITATION_ADDED: u32 = 5;
    pub const ON_SENT_INVITATION_REMOVED: u32 = 6;
    pub const ON_UPDATE_FRIEND_STATE: u32 = 7;
}

/// FriendsService v2 (0x5869BE8C) — v2 game client and desktop (G4-G6).
/// Methods 15-18 (labels) exist only in 1.60.1.70245+ builds.
pub mod friends {
    pub const SUBSCRIBE: u32 = 1;
    pub const UNSUBSCRIBE: u32 = 2;
    pub const GET_SENT_INVITATIONS: u32 = 3;
    pub const GET_RECEIVED_INVITATIONS: u32 = 4;
    pub const GET_FRIENDS: u32 = 5;
    pub const IS_FRIEND: u32 = 6;
    pub const VIEW_FRIENDS: u32 = 7;
    pub const SEND_INVITATION: u32 = 8;
    pub const ACCEPT_INVITATION: u32 = 9;
    pub const REVOKE_INVITATION: u32 = 10;
    pub const REVOKE_ALL_INVITATIONS: u32 = 11;
    pub const IGNORE_INVITATION: u32 = 12;
    pub const REMOVE_FRIEND: u32 = 13;
    pub const UPDATE_FRIEND_STATE: u32 = 14;
    /// 1.60.1.70245+ only (labels).
    pub const GET_LABELS: u32 = 15;
    pub const CREATE_LABEL: u32 = 16;
    pub const RENAME_LABEL: u32 = 17;
    pub const REMOVE_LABEL: u32 = 18;
}

/// FriendsListener v2 (0xDBC01A89) — server pushes (S→C), G4-G6.
/// Methods 8-10 (labels) exist only in 1.60.1.70245+ builds.
pub mod friends_listener {
    pub const ON_FRIEND_ADDED: u32 = 1;
    pub const ON_FRIEND_REMOVED: u32 = 2;
    pub const ON_RECEIVED_INVITATION_ADDED: u32 = 3;
    pub const ON_RECEIVED_INVITATION_REMOVED: u32 = 4;
    pub const ON_SENT_INVITATION_ADDED: u32 = 5;
    pub const ON_SENT_INVITATION_REMOVED: u32 = 6;
    pub const ON_UPDATE_FRIEND_STATE: u32 = 7;
    pub const ON_LABEL_CREATED: u32 = 8;
    pub const ON_LABEL_UPDATED: u32 = 9;
    pub const ON_LABEL_REMOVED: u32 = 10;
}
