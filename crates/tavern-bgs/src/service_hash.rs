// SPDX-License-Identifier: AGPL-3.0-only

//! FNV-1a 32-bit service hashing for BGS service routing.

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

/// Known service hashes from the BGS protocol spec (pre-computed).
pub const CONNECTION_SERVICE: u32 = 0x65446991;
pub const AUTHENTICATION_SERVICE: u32 = 0x7F55071D;
pub const AUTHENTICATION_LISTENER: u32 = 0x55776BBA;
pub const GAME_UTILITIES_SERVICE: u32 = 0xA64D6CAC;
pub const ACCOUNT_SERVICE: u32 = 0x62DA0891;
pub const ACCOUNT_LISTENER: u32 = 0x98F9BD46;
pub const SESSION_SERVICE: u32 = 0x7E9859A3;
pub const SESSION_LISTENER: u32 = 0xBC27D188;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_service_hash_matches_spec() {
        // From the spec: ConnectionService hash = 0x65446991
        assert_eq!(
            fnv1a_32("bnet.protocol.connection.ConnectionService"),
            0x65446991
        );
    }

    #[test]
    fn known_fnv1a_vectors() {
        assert_eq!(fnv1a_32(""), 0x811c9dc5);
        assert_eq!(fnv1a_32("a"), 0xe40c292c);
        assert_eq!(fnv1a_32("foobar"), 0xbf9cf968);
    }
}
