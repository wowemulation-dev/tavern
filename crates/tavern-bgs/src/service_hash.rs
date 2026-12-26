// SPDX-License-Identifier: AGPL-3.0-only

//! FNV-1a 32-bit service hashing for BGS service routing.
//!
//! Contains pre-computed hashes for BGS v1 (WoW Classic 1.13.0–1.15.8,
//! 2.5.3, 3.4.3, 4.4.2, 5.5.3 game clients) and BGS v2 (1.15.9+, 1.60.1.x,
//! 2.5.6+, 5.5.4+ game clients and the bna 2.50.6 desktop app). Service hashes are
//! computed over the `descriptor_name` field in the proto service
//! definition, which can differ from the service block name.

/// Compute the FNV-1a 32-bit hash of a service descriptor name.
///
/// The hash matches the reference implementation used by the Battle.net
/// desktop app (FNV-1a, 32-bit, with FNV offset basis 0x811C9DC5 and
/// FNV prime 0x01000193).
pub fn fnv1a_32(data: &str) -> u32 {
    let mut hash: u32 = 0x811c9dc5;
    for byte in data.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    hash
}

// ---- BGS v1 (WoW Classic 1.13.2 game client) ----

/// `bnet.protocol.connection.ConnectionService` — same in v1 and v2.
pub const CONNECTION_SERVICE_V1: u32 = 0x65446991;

/// `bnet.protocol.authentication.AuthenticationServer` (not AuthenticationService).
/// The 1.13.2 game client dispatches to the "Server" descriptor name.
pub const AUTHENTICATION_SERVER_V1: u32 = 0x0DECFC01;

/// `bnet.protocol.authentication.AuthenticationClient` (not AuthenticationListener).
/// Server-to-client push service for OnLogonComplete.
pub const AUTHENTICATION_CLIENT_V1: u32 = 0x71240E35;

/// `bnet.protocol.game_utilities.GameUtilities` (not GameUtilitiesService).
pub const GAME_UTILITIES_V1: u32 = 0x3FC1274D;

/// `bnet.protocol.account.AccountService` — same in v1 and v2.
pub const ACCOUNT_SERVICE_V1: u32 = 0x62DA0891;

/// `bnet.protocol.account.AccountNotify` (not AccountListener).
pub const ACCOUNT_NOTIFY_V1: u32 = 0x54DFDA17;

/// `bnet.protocol.challenge.ChallengeNotify`.
pub const CHALLENGE_NOTIFY_V1: u32 = 0xBBDA171F;

/// `bnet.protocol.user_manager.UserManagerService`.
pub const USER_MANAGER_SERVICE_V1: u32 = 0x3E19268A;

/// `bnet.protocol.user_manager.UserManagerNotify`.
pub const USER_MANAGER_NOTIFY_V1: u32 = 0xBC872C22;

/// `bnet.protocol.friends.FriendsService`.
pub const FRIENDS_SERVICE_V1: u32 = 0xA3DDB1BD;

/// `bnet.protocol.friends.FriendsNotify`.
pub const FRIENDS_NOTIFY_V1: u32 = 0x6F259A13;

/// `bnet.protocol.presence.PresenceService`.
pub const PRESENCE_SERVICE_V1: u32 = 0xFA0796FF;

/// `bnet.protocol.presence.v1.PresenceListener`.
pub const PRESENCE_LISTENER_V1: u32 = 0x890AB85F;

/// `bnet.protocol.report.ReportService`.
pub const REPORT_SERVICE_V1: u32 = 0x7CAF61C9;

/// `bnet.protocol.report.v2.ReportService` — the v1-era report.v2 service
/// (report.v3 replaced it in the v2 game clients; absent from v2 builds).
pub const REPORT_SERVICE_V2_LEGACY: u32 = 0x3A4218FB;

/// `bnet.protocol.resources.Resources`.
pub const RESOURCES_V1: u32 = 0xECBE75BA;

/// `bnet.protocol.club.v1.ClubMembershipService`.
pub const CLUB_MEMBERSHIP_SERVICE_V1: u32 = 0x94B94786;
/// `bnet.protocol.club.v1.ClubMembershipListener`.
pub const CLUB_MEMBERSHIP_LISTENER_V1: u32 = 0x2B34597B;

// Binary-only service declarations: service-only .proto files are not
// embedded in descriptor trees; hashes verified from bna 2.50.6/2.54.2
// registration code and 1.14.0+ client routing keys (PLAN §E7).
//
// G0 (1.13.2) is different: its social wrappers use FNV-1a of the
// package-qualified 1.13.2 names (`bgs.protocol.*`, e.g. ClubService
// 0xCBEDD5C7) over the world/game connection opcode 0x36f4, not the
// descriptor_name (`bnet.protocol.*`) hashes of the BGS logon connection.
// Tavern stops at the realm-join handoff, so those hashes are not part of
// its BGS service dispatch.

/// `bnet.protocol.club.v1.ClubService` — full club CRUD/stream service.
pub const CLUB_SERVICE_V1: u32 = 0xE273DE0E;
/// `bnet.protocol.club.v1.ClubListener` — club listener push service.
pub const CLUB_LISTENER_V1: u32 = 0x80909D73;
/// `bnet.protocol.notification.NotificationService` — legacy v1 service.
pub const NOTIFICATION_SERVICE_V1_LEGACY: u32 = 0x0CBE3C43;
/// `bnet.protocol.notification.NotificationListener` — legacy v1 push.
pub const NOTIFICATION_LISTENER_V1_LEGACY: u32 = 0xE1CB2EA8;

// Shared aliases (identical descriptors in v1 and v2).

pub const CONNECTION_SERVICE: u32 = 0x65446991;
pub const ACCOUNT_SERVICE: u32 = 0x62DA0891;

// ---- BGS v2 (v2 game client: 1.15.9+, 1.60.1.x, 2.5.6+, 5.5.4+; desktop app) ----

/// `bnet.protocol.authentication.v2.client.AuthenticationService`
pub const AUTHENTICATION_SERVICE_V2: u32 = 0xC02F8216;
/// `bnet.protocol.authentication.v2.client.AuthenticationListener`
pub const AUTHENTICATION_LISTENER_V2: u32 = 0x9DA8116B;
/// `bnet.protocol.session.v2.client.SessionService`
pub const SESSION_SERVICE_V2: u32 = 0x7B37D770;
/// `bnet.protocol.session.v2.client.SessionListener` — desktop pushes.
pub const SESSION_LISTENER_V2: u32 = 0xBCA72135;
/// `bnet.protocol.account.v2.client.AccountService`
pub const ACCOUNT_SERVICE_V2: u32 = 0x22DC2464;
/// `bnet.protocol.game_utilities.v2.client.GameUtilities`
pub const GAME_UTILITIES_V2: u32 = 0x5DBB51C2;

// v2 social services (bgs-dialects.md §social). Service and listener hashes
// are all dispatched by bgs-server (handlers or push senders).

/// `bnet.protocol.friends.v2.client.FriendsService`
pub const FRIENDS_SERVICE_V2: u32 = 0x5869BE8C;
/// `bnet.protocol.friends.v2.client.FriendsListener`
pub const FRIENDS_LISTENER_V2: u32 = 0xDBC01A89;
/// `bnet.protocol.presence.v2.client.PresenceService`
pub const PRESENCE_SERVICE_V2: u32 = 0x138D200C;
/// `bnet.protocol.presence.v2.client.PresenceListener`
pub const PRESENCE_LISTENER_V2: u32 = 0xF4729709;
/// `bnet.protocol.whisper.v2.client.WhisperService`
pub const WHISPER_SERVICE_V2: u32 = 0xFEE1AA14;
/// `bnet.protocol.whisper.v2.client.WhisperListener`
pub const WHISPER_LISTENER_V2: u32 = 0x62615E21;
/// `bnet.protocol.notification.v2.client.NotificationService`
pub const NOTIFICATION_SERVICE_V2: u32 = 0xF8E1EB98;
/// `bnet.protocol.block_list.v1.client.BlockListService`
pub const BLOCK_LIST_SERVICE_V2: u32 = 0x8E8F5FB0;
/// `bnet.protocol.block_list.v1.client.BlockListListener`
pub const BLOCK_LIST_LISTENER_V2: u32 = 0xB5DD8A75;
/// `bnet.protocol.report.v3.client.ReportService`
pub const REPORT_SERVICE_V2: u32 = 0xC341E463;

// Desktop-only (bna) v2 services — present in the desktop app, not in any
// game client (all 12 verified against bna 2.50.6.16125 and 2.54.2.18141).

/// `bnet.protocol.channel.v2.ChannelService`
pub const CHANNEL_SERVICE_V2: u32 = 0x798D39D1;
/// `bnet.protocol.channel.v2.ChannelListener`
pub const CHANNEL_LISTENER_V2: u32 = 0x1AE52686;
/// `bnet.protocol.channel.v2.membership.ChannelMembershipService`
pub const CHANNEL_MEMBERSHIP_SERVICE_V2: u32 = 0x7E525E99;
/// `bnet.protocol.channel.v2.membership.ChannelMembershipListener`
pub const CHANNEL_MEMBERSHIP_LISTENER_V2: u32 = 0x018007BE;
/// `bnet.protocol.sns.v2.client.SocialNetworkService`
pub const SOCIAL_NETWORK_SERVICE_V2: u32 = 0x4D9BC79B;
/// `bnet.protocol.sns.v2.client.SocialNetworkListener`
pub const SOCIAL_NETWORK_LISTENER_V2: u32 = 0x4E04F430;
/// `bnet.protocol.voice.v3.client.VoiceService`
pub const VOICE_SERVICE_V2: u32 = 0x4FBC6B97;
/// `bnet.protocol.recent_players.v1.client.RecentPlayersService`
pub const RECENT_PLAYERS_SERVICE_V2: u32 = 0xDD1CE7C2;
/// `bnet.protocol.recent_players.v1.client.RecentPlayersListener`
pub const RECENT_PLAYERS_LISTENER_V2: u32 = 0xC20832AF;
/// `bnet.protocol.diag.DiagService`
pub const DIAG_SERVICE_V2: u32 = 0xB96F5297;
/// `bnet.protocol.publication.v2.client.PublicationListener`
pub const PUBLICATION_LISTENER_V2: u32 = 0x9E8758D9;
/// `bnet.protocol.notification.v2.client.NotificationListener`
pub const NOTIFICATION_LISTENER_V2: u32 = 0x2362BECD;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_service_hash_matches_spec() {
        assert_eq!(
            fnv1a_32("bnet.protocol.connection.ConnectionService"),
            0x65446991
        );
    }

    #[test]
    fn authentication_server_v1_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.authentication.AuthenticationServer"),
            0x0DECFC01
        );
    }

    #[test]
    fn authentication_client_v1_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.authentication.AuthenticationClient"),
            0x71240E35
        );
    }

    #[test]
    fn game_utilities_v1_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.game_utilities.GameUtilities"),
            0x3FC1274D
        );
    }

    #[test]
    fn account_notify_v1_hash() {
        assert_eq!(fnv1a_32("bnet.protocol.account.AccountNotify"), 0x54DFDA17);
    }

    #[test]
    fn challenge_notify_v1_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.challenge.ChallengeNotify"),
            0xBBDA171F
        );
    }

    #[test]
    fn user_manager_notify_v1_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.user_manager.UserManagerNotify"),
            0xBC872C22
        );
    }

    #[test]
    fn friends_service_v1_hash() {
        assert_eq!(fnv1a_32("bnet.protocol.friends.FriendsService"), 0xA3DDB1BD);
    }

    #[test]
    fn friends_notify_v1_hash() {
        assert_eq!(fnv1a_32("bnet.protocol.friends.FriendsNotify"), 0x6F259A13);
    }

    #[test]
    fn presence_service_v1_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.presence.PresenceService"),
            0xFA0796FF
        );
    }

    #[test]
    fn presence_listener_v1_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.presence.v1.PresenceListener"),
            0x890AB85F
        );
    }

    #[test]
    fn report_service_v1_hash() {
        assert_eq!(fnv1a_32("bnet.protocol.report.ReportService"), 0x7CAF61C9);
    }

    #[test]
    fn resources_v1_hash() {
        assert_eq!(fnv1a_32("bnet.protocol.resources.Resources"), 0xECBE75BA);
    }

    #[test]
    fn club_membership_service_v1_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.club.v1.ClubMembershipService"),
            0x94B94786
        );
    }

    #[test]
    fn club_membership_listener_v1_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.club.v1.ClubMembershipListener"),
            0x2B34597B
        );
    }

    #[test]
    fn binary_only_service_hashes() {
        assert_eq!(
            fnv1a_32("bnet.protocol.club.v1.ClubService"),
            CLUB_SERVICE_V1
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.club.v1.ClubListener"),
            CLUB_LISTENER_V1
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.notification.NotificationService"),
            NOTIFICATION_SERVICE_V1_LEGACY
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.notification.NotificationListener"),
            NOTIFICATION_LISTENER_V1_LEGACY
        );
    }

    /// G0 (1.13.2) social wrappers compute package-qualified hashes
    /// (`bgs.protocol.*`) and send them on the world/game connection, not
    /// on the BGS logon connection (PLAN §E7 G0 audit). Pin both the
    /// 1.13.2 binary immediates and their difference from the
    /// descriptor_name hashes Tavern dispatches.
    #[test]
    fn g0_world_connection_social_hashes() {
        let cases = [
            (
                "bgs.protocol.club.v1.ClubService",
                0xCBEDD5C7,
                CLUB_SERVICE_V1,
            ),
            (
                "bgs.protocol.club.v1.ClubListener",
                0x40BE3344,
                CLUB_LISTENER_V1,
            ),
            (
                "bgs.protocol.notification.v1.NotificationService",
                0x53C8C253,
                NOTIFICATION_SERVICE_V1_LEGACY,
            ),
            (
                "bgs.protocol.notification.v1.NotificationListener",
                0xC1490E58,
                NOTIFICATION_LISTENER_V1_LEGACY,
            ),
            (
                "bgs.protocol.friends.v1.FriendsService",
                0xABDFED63,
                FRIENDS_SERVICE_V1,
            ),
            (
                "bgs.protocol.friends.v1.FriendsListener",
                0xA6717548,
                FRIENDS_NOTIFY_V1,
            ),
            (
                "bgs.protocol.presence.v1.PresenceService",
                0xD8F94B3B,
                PRESENCE_SERVICE_V1,
            ),
            (
                "bgs.protocol.presence.v1.PresenceListener",
                0xE8836F50,
                PRESENCE_LISTENER_V1,
            ),
            (
                "bgs.protocol.user_manager.v1.UserManagerService",
                0x8EE5694E,
                USER_MANAGER_SERVICE_V1,
            ),
            (
                "bgs.protocol.user_manager.v1.UserManagerListener",
                0xB3426BB3,
                USER_MANAGER_NOTIFY_V1,
            ),
            (
                "bgs.protocol.club.v1.membership.ClubMembershipService",
                0xC1A60DF9,
                CLUB_MEMBERSHIP_SERVICE_V1,
            ),
            (
                "bgs.protocol.club.v1.membership.ClubMembershipListener",
                0x0615039E,
                CLUB_MEMBERSHIP_LISTENER_V1,
            ),
            (
                "bgs.protocol.report.v1.ReportService",
                0x724F5F47,
                REPORT_SERVICE_V1,
            ),
            (
                "bgs.protocol.report.v2.ReportService",
                0xA2480772,
                REPORT_SERVICE_V2_LEGACY,
            ),
            (
                "bgs.protocol.resources.v1.ResourcesService",
                0x4B104C53,
                RESOURCES_V1,
            ),
        ];
        for (name, g0_hash, bgs_hash) in cases {
            assert_eq!(fnv1a_32(name), g0_hash, "{name}");
            assert_ne!(g0_hash, bgs_hash, "{name} must not alias the BGS hash");
        }
    }

    #[test]
    fn known_fnv1a_vectors() {
        assert_eq!(fnv1a_32(""), 0x811c9dc5);
        assert_eq!(fnv1a_32("a"), 0xe40c292c);
        assert_eq!(fnv1a_32("foobar"), 0xbf9cf968);
    }

    #[test]
    fn account_service_v2_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.account.v2.client.AccountService"),
            0x22DC2464
        );
    }

    #[test]
    fn game_utilities_v2_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.game_utilities.v2.client.GameUtilities"),
            0x5DBB51C2
        );
    }

    #[test]
    fn session_listener_v2_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.session.v2.client.SessionListener"),
            0xBCA72135
        );
    }

    #[test]
    fn session_service_v2_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.session.v2.client.SessionService"),
            0x7B37D770
        );
    }

    #[test]
    fn authentication_listener_v2_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.authentication.v2.client.AuthenticationListener"),
            0x9DA8116B
        );
    }

    #[test]
    fn social_service_v2_hashes() {
        // Descriptor names and hashes from bgs-dialects.md §social.
        assert_eq!(
            fnv1a_32("bnet.protocol.friends.v2.client.FriendsService"),
            FRIENDS_SERVICE_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.friends.v2.client.FriendsListener"),
            FRIENDS_LISTENER_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.presence.v2.client.PresenceService"),
            PRESENCE_SERVICE_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.presence.v2.client.PresenceListener"),
            PRESENCE_LISTENER_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.whisper.v2.client.WhisperService"),
            WHISPER_SERVICE_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.whisper.v2.client.WhisperListener"),
            WHISPER_LISTENER_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.notification.v2.client.NotificationService"),
            NOTIFICATION_SERVICE_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.block_list.v1.client.BlockListService"),
            BLOCK_LIST_SERVICE_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.block_list.v1.client.BlockListListener"),
            BLOCK_LIST_LISTENER_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.report.v3.client.ReportService"),
            REPORT_SERVICE_V2
        );
    }

    #[test]
    fn report_service_v2_legacy_hash() {
        assert_eq!(
            fnv1a_32("bnet.protocol.report.v2.ReportService"),
            REPORT_SERVICE_V2_LEGACY
        );
    }

    #[test]
    fn desktop_only_service_v2_hashes() {
        // Present only in the bna desktop app (G6); verified against the
        // 2.50.6.16125 and 2.54.2.18141 descriptors.
        assert_eq!(
            fnv1a_32("bnet.protocol.channel.v2.ChannelService"),
            CHANNEL_SERVICE_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.channel.v2.ChannelListener"),
            CHANNEL_LISTENER_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.channel.v2.membership.ChannelMembershipService"),
            CHANNEL_MEMBERSHIP_SERVICE_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.channel.v2.membership.ChannelMembershipListener"),
            CHANNEL_MEMBERSHIP_LISTENER_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.sns.v2.client.SocialNetworkService"),
            SOCIAL_NETWORK_SERVICE_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.sns.v2.client.SocialNetworkListener"),
            SOCIAL_NETWORK_LISTENER_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.voice.v3.client.VoiceService"),
            VOICE_SERVICE_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.recent_players.v1.client.RecentPlayersService"),
            RECENT_PLAYERS_SERVICE_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.recent_players.v1.client.RecentPlayersListener"),
            RECENT_PLAYERS_LISTENER_V2
        );
        assert_eq!(fnv1a_32("bnet.protocol.diag.DiagService"), DIAG_SERVICE_V2);
        assert_eq!(
            fnv1a_32("bnet.protocol.publication.v2.client.PublicationListener"),
            PUBLICATION_LISTENER_V2
        );
        assert_eq!(
            fnv1a_32("bnet.protocol.notification.v2.client.NotificationListener"),
            NOTIFICATION_LISTENER_V2
        );
    }
}
