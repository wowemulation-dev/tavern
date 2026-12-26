// SPDX-License-Identifier: AGPL-3.0-only

//! `GameUtilities` realm-list handler, shared across BGS dialects.
//!
//! v1 clients send `Command_*_v1` attributes inside
//! `bgs::GameUtilities::ProcessClientRequest` (carrier `ClientRequest`);
//! v2 clients send the same command names inside
//! `bgs::GameUtilities::ProcessTask` (carrier `ProcessTaskRequest`). The
//! command set is identical across 1.13.2 / 1.14.0 / 1.15.9 / 1.60.1
//! (bgs-dialects.md §v2 realm flow; 1.14.0/40618 doc:
//! gameutilities-realmlist-flow.md). This module implements the full
//! pre-realm-join handoff:
//!
//! 1. `Command_RealmListTicketRequest_v1` — issues an opaque realm-list
//!    ticket. The client sends `Param_Identity` + `Param_ClientInfo`.
//! 2. `Command_RealmListRequest_v1` — returns the realm catalog as
//!    zlib-compressed `JSONRealmListUpdates:` JSON + character counts.
//! 3. `Command_LastCharPlayedRequest_v1` / `Command_CharacterListRequest_v1`
//!    — empty stubs (no characters yet).
//! 4. `Command_RealmJoinRequest_v1` — returns the world-server connection
//!    parameters: `Param_ServerAddresses` (zlib JSON), `Param_JoinSecret`
//!    (32 bytes), `Param_RealmJoinTicket`, `Param_BnetSessionKey`. Tavern
//!    stops at this handoff; the realm server is an external integration.
//! 5. `Command_FetchBleepProxiesRequest_v1` — empty stub (no proxies).
//!
//! The command logic is carrier-agnostic: it reads a command name and a
//! `Param_RealmAddress` value, and returns a list of named attribute
//! values. The v1 and v2 carriers serialize those values with their own
//! `Variant` numbering (v1: 2-10, v2: 1-6). Wire shapes cross-referenced
//! against protobuf-decompiler/output/1.13.2.31650/bgs/low/pb/client/
//! (game_utilities_service.proto, attribute_types.proto).

use std::sync::Arc;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use prost::Message as _;
use rand::RngCore;
use tavern_bgs::frame::serialize_frame;
use tavern_bgs::{
    Attribute, AttributeV2, ClientRequest, ClientResponse, Header, ProcessTaskRequest,
    ProcessTaskResponse, Variant, VariantV2, variant_v2,
};
use tracing::{info, warn};

use super::Dialect;
use prost::bytes::Bytes;

/// The single realm tavern advertises. Encoded as
/// `(region << 24) | (site << 16) | (realm << 8) | flags` — region 1
/// (US), site 1, realm 1, no flags. Must match `wowRealmAddress` in the
/// realm-list JSON.
const REALM_ID: u32 = 0x0101_0100;

/// A command attribute value, independent of the BGS dialect carrier.
#[derive(Clone)]
#[allow(dead_code)]
enum AttrValue {
    Uint(u64),
    Blob(Vec<u8>),
}

/// Build a response to `GameUtilities::ProcessClientRequest` (v1 carrier).
pub async fn handle_process_client_request(
    state: &Arc<super::BgsState>,
    session: &mut super::BgsSession,
    header: &Header,
    body: &[u8],
) -> anyhow::Result<Vec<Bytes>> {
    let sid = &session.id;
    let request = ClientRequest::decode(body)?;

    let (command_name, realm_address) = extract_command_v1(&request.attribute, sid);
    let attrs = handle_command(command_name.as_deref(), realm_address, session, state)?;

    let response = ClientResponse {
        attribute: attrs
            .into_iter()
            .map(|(name, value)| Attribute {
                name,
                value: to_variant(value),
            })
            .collect(),
    };
    build_response(header, &response)
}

/// Build a response to `GameUtilities::ProcessTask` (v2 carrier).
pub async fn handle_process_task(
    state: &Arc<super::BgsState>,
    session: &mut super::BgsSession,
    header: &Header,
    body: &[u8],
) -> anyhow::Result<Vec<Bytes>> {
    let sid = &session.id;
    let request = ProcessTaskRequest::decode(body)?;

    let (command_name, realm_address) =
        extract_command_v2(&request.attribute, &request.payload, sid);
    let attrs = handle_command(command_name.as_deref(), realm_address, session, state)?;

    let response = ProcessTaskResponse {
        result: attrs
            .into_iter()
            .map(|(name, value)| AttributeV2 {
                name: Some(name),
                value: Some(to_variant_v2(value)),
            })
            .collect(),
    };
    build_response_v2(header, &response)
}

/// Find the first `Command_*_v1` attribute in a v1 `ClientRequest` and
/// the `Param_RealmAddress` value (if present).
fn extract_command_v1(attributes: &[Attribute], sid: &str) -> (Option<String>, Option<u64>) {
    let command = attributes
        .iter()
        .find(|a| a.name.starts_with("Command_"))
        .map(|a| a.name.clone());
    let realm_address = attributes
        .iter()
        .find(|a| a.name == "Param_RealmAddress")
        .and_then(|a| a.value.uint_value);
    log_command(command.as_deref(), sid);
    (command, realm_address)
}

/// Find the first `Command_*_v1` attribute in a v2 `ProcessTaskRequest`
/// and the `Param_RealmAddress` value (if present). The 1.15.9 descriptor
/// carries two attribute lists (`attribute` = 1, `payload` = 2); whether
/// realm commands arrive in one or the other is capture-unverified, so
/// both are searched (`attribute` first).
fn extract_command_v2(
    attributes: &[AttributeV2],
    payload: &[AttributeV2],
    sid: &str,
) -> (Option<String>, Option<u64>) {
    let mut all = attributes.iter().chain(payload.iter());
    let command = all
        .clone()
        .find(|a| a.name.as_deref().is_some_and(|n| n.starts_with("Command_")))
        .and_then(|a| a.name.clone());
    let realm_address = all
        .find(|a| a.name.as_deref() == Some("Param_RealmAddress"))
        .and_then(|a| a.value.as_ref())
        .and_then(|v| match v.r#type.as_ref() {
            Some(variant_v2::Type::UintValue(n)) => Some(*n),
            _ => None,
        });
    log_command(command.as_deref(), sid);
    (command, realm_address)
}

fn log_command(command: Option<&str>, sid: &str) {
    match command {
        Some(name) => info!(session_id = %sid, command_name = name, "ProcessTask/ClientRequest"),
        None => warn!(session_id = %sid, "no Command_* attribute"),
    }
}

/// Route a command name to its response attributes. Carrier-agnostic.
fn handle_command(
    command_name: Option<&str>,
    realm_address: Option<u64>,
    session: &super::BgsSession,
    state: &Arc<super::BgsState>,
) -> anyhow::Result<Vec<(String, AttrValue)>> {
    match command_name {
        Some("Command_RealmListTicketRequest_v1") => {
            info!(session_id = %session.id, "RealmListTicketRequest");
            Ok(vec![(
                "Param_RealmListTicket".to_string(),
                AttrValue::Blob(b"AuthRealmListTicket".to_vec()),
            )])
        }
        Some("Command_RealmListRequest_v1") => handle_realm_list(session),
        Some("Command_RealmJoinRequest_v1") => handle_realm_join(state, session, realm_address),
        Some("Command_LastCharPlayedRequest_v1") => {
            info!(session_id = %session.id, "LastCharPlayed — returning empty");
            Ok(vec![])
        }
        Some("Command_CharacterListRequest_v1") => {
            info!(session_id = %session.id, "CharacterList — returning empty");
            Ok(vec![])
        }
        Some("Command_FetchBleepProxiesRequest_v1") => {
            info!(session_id = %session.id, "FetchBleepProxies — returning empty");
            Ok(vec![])
        }
        Some(name) => {
            info!(session_id = %session.id, command_name = name, "unknown command — returning empty");
            Ok(vec![])
        }
        None => Ok(vec![]),
    }
}

/// Handle `Command_RealmListRequest_v1`.
///
/// Returns `Param_RealmList` as zlib-compressed JSON containing the realm
/// catalog, plus `Param_CharacterCountList` (empty counts).
///
/// The JSON uses the canonical `JSON.RealmList` proto field names
/// (`wowRealmAddress`, `cfgTimezonesID`, `version.versionBuild`, `name`, …)
/// — the client deserializes with protoc-gen-json field-name matching
/// (realmlist-flow.md; reference RealmList.proto). The realm version is
/// served per client build from the verified tuple table in
/// `realm_version`; unknown builds warn and fall back (never a 1.13.2
/// tuple for a v2 client), so the realm never shows a version mismatch.
fn handle_realm_list(session: &super::BgsSession) -> anyhow::Result<Vec<(String, AttrValue)>> {
    info!(session_id = %session.id, "RealmListRequest");

    let (major, minor, revision, build) =
        realm_version(session.build, session.dialect.unwrap_or(Dialect::V1Game));

    let realm_list_json = serde_json::json!({
        "updates": [{
            "update": {
                "wowRealmAddress": REALM_ID,
                "cfgTimezonesID": 1,
                "populationState": 1,
                "cfgCategoriesID": 1,
                "version": {
                    "versionMajor": major,
                    "versionMinor": minor,
                    "versionRevision": revision,
                    "versionBuild": build,
                },
                "cfgRealmsID": 1,
                "flags": 0,
                "name": "Tavern Realm",
                "cfgConfigsID": 1,
                "cfgLanguagesID": 1,
            },
            "deleting": false,
        }]
    });
    let realm_blob = zlib_blob(&format!("JSONRealmListUpdates:{realm_list_json}"))?;

    // Character counts per realm — empty for now (no characters yet).
    let count_json = serde_json::json!({ "counts": [] });
    let count_blob = zlib_blob(&format!("JSONRealmCharacterCountList:{count_json}"))?;

    Ok(vec![
        ("Param_RealmList".to_string(), AttrValue::Blob(realm_blob)),
        (
            "Param_CharacterCountList".to_string(),
            AttrValue::Blob(count_blob),
        ),
    ])
}

/// Handle `Command_RealmJoinRequest_v1`.
///
/// The client sends `Param_RealmAddress` (uint) naming the realm it wants
/// to join. The server replies with the world-server connection parameters
/// (realmlist-flow.md §RealmJoin + the 1.13.2 realm-join walk-through):
///
/// - `Param_ServerAddresses` — zlib-compressed
///   `JSONRealmListServerIPAddresses:` JSON (proto
///   `JSON.RealmList.RealmListServerIPAddresses`): families → family +
///   addresses[] of {ip, port}, pointing at the configured realm listener.
/// - `Param_JoinSecret` — 32 random bytes; the `serverSecret` half of the
///   1.13.2 world-auth digest key material
///   (`SHA256(clientSecret ‖ serverSecret ‖ osAuthSeed)`).
/// - `Param_RealmJoinTicket` — opaque account handle the client echoes in
///   `CMSG_AUTH_SESSION.RealmJoinTicket`; the realm server resolves it.
/// - `Param_BnetSessionKey` — the BGS session key from the credential-verify
///   step (1.14.0 world auth TLS material).
///
/// The client reads named params, so unknown extras are ignored; the set
/// above covers both builds (1.14.0 never uses `JoinSecret`, per the
/// 1.14.0 param table).
fn handle_realm_join(
    state: &Arc<super::BgsState>,
    session: &super::BgsSession,
    realm_address: Option<u64>,
) -> anyhow::Result<Vec<(String, AttrValue)>> {
    let Some(realm_address) = realm_address else {
        warn!(
            session_id = %session.id,
            "RealmJoinRequest without Param_RealmAddress"
        );
        return Err(anyhow::anyhow!("missing Param_RealmAddress"));
    };

    if realm_address != u64::from(REALM_ID) {
        warn!(
            session_id = %session.id,
            realm_address, "RealmJoinRequest for unknown realm"
        );
        return Err(anyhow::anyhow!("unknown realm"));
    }

    let family = if state.realm_ip.contains(':') { 2 } else { 1 };
    let addresses_json = serde_json::json!({
        "families": [{
            "family": family,
            "addresses": [{ "ip": state.realm_ip, "port": state.realm_port }]
        }]
    });
    let addresses_blob = zlib_blob(&format!("JSONRealmListServerIPAddresses:{addresses_json}"))?;

    // JoinSecret: 32 random bytes (serverSecret). Random per join; the
    // realm server shares it with the client's digest computation.
    let mut join_secret = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut join_secret);

    // RealmJoinTicket: the account id as an opaque string. The realm
    // server looks the account up by this handle.
    let ticket = session
        ._account_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "unknown".to_string());

    let mut attrs = vec![
        (
            "Param_ServerAddresses".to_string(),
            AttrValue::Blob(addresses_blob),
        ),
        (
            "Param_JoinSecret".to_string(),
            AttrValue::Blob(join_secret.to_vec()),
        ),
        (
            "Param_RealmJoinTicket".to_string(),
            AttrValue::Blob(ticket.into_bytes()),
        ),
    ];

    if let Some(key) = &session.session_key {
        attrs.push((
            "Param_BnetSessionKey".to_string(),
            AttrValue::Blob(key.to_vec()),
        ));
    }

    info!(session_id = %session.id, realm_address, "RealmJoinRequest answered");
    Ok(attrs)
}

/// Convert a dialect-agnostic value to the v1 `Variant` (field numbers 2-10).
fn to_variant(value: AttrValue) -> Variant {
    match value {
        AttrValue::Uint(v) => Variant {
            uint_value: Some(v),
            ..Default::default()
        },
        AttrValue::Blob(b) => Variant {
            blob_value: Some(b),
            ..Default::default()
        },
    }
}

/// Convert a dialect-agnostic value to the v2 `Variant` (field numbers 1-6).
/// The v2 Variant is a oneof (1.15.9 descriptor), so exactly one field is
/// ever set — the generated API enforces that.
fn to_variant_v2(value: AttrValue) -> VariantV2 {
    match value {
        AttrValue::Uint(v) => VariantV2 {
            r#type: Some(variant_v2::Type::UintValue(v)),
        },
        AttrValue::Blob(b) => VariantV2 {
            r#type: Some(variant_v2::Type::BlobValue(b)),
        },
    }
}

/// Version tuple for the advertised realm, per client build.
///
/// Exact tuples for verified builds: the build map
/// (`management/.../build-map/classic-build-map.csv`), the
/// protobuf-decompiler output directory names, and the version strings of
/// the four live installs in `~/.wine-prefixes/wow-classic/` (read
/// 2026-12-26: 1.15.9.71313, 2.5.6.71321, 5.5.4.71317, 1.60.1.71619).
/// Unknown builds log a warning and fall back: v1 keeps the 1.13.2 tuple
/// (the v1 wire dialect is identical across 1.13.0-1.15.8); v2 never
/// receives a 1.13.2 tuple — an unknown v2 build is assumed to be the
/// current Forever line (1.60.1).
fn realm_version(build: Option<i32>, dialect: Dialect) -> (u32, u32, u32, u32) {
    let Some(build) = build else {
        warn!("realm list without client build — serving the 1.13.2 tuple");
        return (1, 13, 2, 31650);
    };
    let b = build as u32;
    match build {
        // v1 game client line (1.13.0-1.15.8, 2.5.3, 3.4.3, 4.4.2, 5.5.3).
        31650 | 32600 => (1, 13, 2, b),
        33526 => (1, 13, 3, b),
        34835 => (1, 13, 4, b),
        36325 => (1, 13, 5, b),
        37497 => (1, 13, 6, b),
        39692 => (1, 13, 7, b),
        40618 => (1, 14, 0, b),
        41794 | 42032 => (1, 14, 1, b),
        42597 => (1, 14, 2, b),
        49821 => (1, 14, 3, b),
        51829 => (1, 14, 4, b),
        52186 => (1, 15, 0, b),
        53181 => (1, 15, 1, b),
        55140 => (1, 15, 2, b),
        55515 => (1, 15, 3, b),
        64272 => (1, 15, 8, b),
        42328 => (2, 5, 3, b),
        53788 => (3, 4, 3, b),
        60895 => (4, 4, 2, b),
        66290 => (5, 5, 3, b),
        // 71317: live `_classic_` install (MoP Classic), same source.
        70032 | 71317 => (5, 5, 4, b),
        // v2 game client line (1.15.9+, 1.60.1.x, 2.5.6+, 5.5.4+).
        // 71321: live `_anniversary_` install (BC Anniversary), read from
        // WowClassic.exe on 2026-12-26. v2 despite the 2.5.x number: its
        // descriptors carry the v2 service set (C02F8216, 9DA8116B,
        // 22DC2464, 5DBB51C2) and no v1 auth service (2026-12-26).
        71321 => (2, 5, 6, b),
        // 71313: live `_classic_era_` install (Classic Era), same source.
        69722 | 71313 => (1, 15, 9, b),
        // 71619 is the live `_forever_` install build (version string read
        // from Wow.exe on 2026-12-23; descriptors extracted 2026-12-26).
        70009 | 70170 | 70245 | 70707 | 71619 => (1, 60, 1, b),
        _ => {
            warn!(build, "unknown client build — deriving realm tuple");
            if dialect.is_v2() {
                (1, 60, 1, b)
            } else {
                (1, 13, 2, b)
            }
        }
    }
}

/// Compress a `"<TypeName>:<json>"` payload into the realm-list blob
/// format: 4-byte LE uncompressed length + deflate stream, matching the
/// TC Classic reference (`uint32(json.length() + 1)` prefix, NUL included
/// in the compressed payload).
fn zlib_blob(json_payload: &str) -> anyhow::Result<Vec<u8>> {
    let mut uncompressed = json_payload.as_bytes().to_vec();
    uncompressed.push(0);
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    std::io::Write::write_all(&mut encoder, &uncompressed)?;
    let compressed = encoder.finish()?;
    let mut blob = Vec::with_capacity(4 + compressed.len());
    blob.extend_from_slice(&(uncompressed.len() as u32).to_le_bytes());
    blob.extend_from_slice(&compressed);
    Ok(blob)
}

/// Build a response frame for a v1 `ClientResponse`.
fn build_response(header: &Header, response: &ClientResponse) -> anyhow::Result<Vec<Bytes>> {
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

/// Build a response frame for a v2 `ProcessTaskResponse`.
fn build_response_v2(
    header: &Header,
    response: &ProcessTaskResponse,
) -> anyhow::Result<Vec<Bytes>> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::ZlibDecoder;

    fn decompress_blob(blob: &[u8]) -> String {
        let len = u32::from_le_bytes(blob[..4].try_into().unwrap()) as usize;
        let mut decoder = ZlibDecoder::new(&blob[4..]);
        let mut decompressed = Vec::new();
        std::io::Read::read_to_end(&mut decoder, &mut decompressed).unwrap();
        assert_eq!(
            decompressed.len(),
            len,
            "prefix must match decompressed size"
        );
        // Trailing NUL included per TC reference.
        assert_eq!(decompressed.pop(), Some(0));
        String::from_utf8(decompressed).unwrap()
    }

    #[test]
    fn realm_list_json_is_valid() {
        let json = serde_json::json!({
            "updates": [{
                "update": {
                    "wowRealmAddress": REALM_ID,
                    "cfgTimezonesID": 1,
                    "populationState": 1,
                    "cfgCategoriesID": 1,
                    "version": {
                        "versionMajor": 1, "versionMinor": 13,
                        "versionRevision": 2, "versionBuild": 31650
                    },
                    "cfgRealmsID": 1,
                    "flags": 0,
                    "name": "Tavern Realm",
                    "cfgConfigsID": 1,
                    "cfgLanguagesID": 1,
                },
                "deleting": false,
            }]
        });
        let s = serde_json::to_string(&json).unwrap();
        assert!(s.contains("Tavern Realm"));
        assert!(s.contains("31650"));
        // Canonical proto field names (protoc-gen-json compatible).
        assert!(s.contains("wowRealmAddress"));
        assert!(s.contains("versionBuild"));
        assert!(!s.contains("realmName"));
        assert!(!s.contains("enUS"));
    }

    #[test]
    fn realm_version_maps_builds() {
        // Descriptor-verified tuples (build map + decompiler outputs).
        assert_eq!(
            realm_version(Some(31650), Dialect::V1Game),
            (1, 13, 2, 31650)
        );
        assert_eq!(
            realm_version(Some(40618), Dialect::V1Game),
            (1, 14, 0, 40618)
        );
        assert_eq!(
            realm_version(Some(51829), Dialect::V1Game),
            (1, 14, 4, 51829)
        );
        assert_eq!(
            realm_version(Some(64272), Dialect::V1Game),
            (1, 15, 8, 64272)
        );
        assert_eq!(
            realm_version(Some(42328), Dialect::V1Game),
            (2, 5, 3, 42328)
        );
        // Live installs read 2026-12-26: all four hit exact tuples.
        // 1.15.9, 2.5.6 and 5.5.4 are v2 builds; 2.5.6.71321's
        // descriptors carry the v2 service set (owner: 2026-12-26 check).
        assert_eq!(
            realm_version(Some(71313), Dialect::V2Game),
            (1, 15, 9, 71313)
        );
        assert_eq!(
            realm_version(Some(71321), Dialect::V2Game),
            (2, 5, 6, 71321)
        );
        assert_eq!(
            realm_version(Some(71317), Dialect::V2Game),
            (5, 5, 4, 71317)
        );
        assert_eq!(
            realm_version(Some(66290), Dialect::V1Game),
            (5, 5, 3, 66290)
        );
        assert_eq!(
            realm_version(Some(69722), Dialect::V2Game),
            (1, 15, 9, 69722)
        );
        assert_eq!(
            realm_version(Some(70245), Dialect::V2Game),
            (1, 60, 1, 70245)
        );
        // Live `_forever_` install build (Wow.exe version string, 2026-12-23).
        assert_eq!(
            realm_version(Some(71619), Dialect::V2Game),
            (1, 60, 1, 71619)
        );
        assert_eq!(
            realm_version(Some(70032), Dialect::V2Game),
            (5, 5, 4, 70032)
        );
        // Unknown builds warn and fall back; v2 never gets the 1.13.2 tuple.
        assert_eq!(
            realm_version(Some(12345), Dialect::V1Game),
            (1, 13, 2, 12345)
        );
        assert_eq!(
            realm_version(Some(12345), Dialect::V2Game),
            (1, 60, 1, 12345)
        );
        assert_eq!(realm_version(None, Dialect::V1Game), (1, 13, 2, 31650));
    }

    #[test]
    fn extract_command_v2_searches_both_lists() {
        // The 1.15.9 descriptor carries `attribute` = 1 and `payload` = 2;
        // realm commands may arrive in either, so both are searched.
        let command = AttributeV2 {
            name: Some("Command_RealmListRequest_v1".to_string()),
            value: None,
        };
        let address = AttributeV2 {
            name: Some("Param_RealmAddress".to_string()),
            value: Some(VariantV2 {
                r#type: Some(variant_v2::Type::UintValue(u64::from(REALM_ID))),
            }),
        };
        let (name, addr) = extract_command_v2(&[command], &[address], "test");
        assert_eq!(name.as_deref(), Some("Command_RealmListRequest_v1"));
        assert_eq!(addr, Some(u64::from(REALM_ID)));
    }

    #[test]
    fn zlib_round_trip() {
        let blob = zlib_blob("JSONRealmListUpdates:{\"test\":true}").unwrap();
        assert_eq!(
            decompress_blob(&blob),
            "JSONRealmListUpdates:{\"test\":true}"
        );
    }

    #[tokio::test]
    async fn realm_join_response_carries_all_params() {
        let mut session =
            super::super::BgsSession::new("test-session".to_string(), super::super::Transport::Tcp);
        session._account_id = Some(42);
        session.session_key = Some([7u8; 64]);

        let request = ClientRequest {
            attribute: vec![
                Attribute {
                    name: "Command_RealmJoinRequest_v1".to_string(),
                    value: Variant::default(),
                },
                Attribute {
                    name: "Param_RealmAddress".to_string(),
                    value: Variant {
                        uint_value: Some(u64::from(REALM_ID)),
                        ..Default::default()
                    },
                },
            ],
            ..Default::default()
        };
        let (command_name, realm_address) = extract_command_v1(&request.attribute, "test");
        assert_eq!(realm_address, Some(u64::from(REALM_ID)));
        assert_eq!(command_name.as_deref(), Some("Command_RealmJoinRequest_v1"));

        let state = make_test_state().await;
        let attrs =
            handle_command(command_name.as_deref(), realm_address, &session, &state).unwrap();

        let mut by_name = std::collections::HashMap::new();
        for (name, value) in &attrs {
            if let AttrValue::Blob(b) = value {
                by_name.insert(name.clone(), b.clone());
            }
        }

        // ServerAddresses decompresses to a valid JSONRealmListServerIPAddresses doc.
        let addresses = decompress_blob(&by_name["Param_ServerAddresses"]);
        assert!(addresses.starts_with("JSONRealmListServerIPAddresses:"));
        let json_text = addresses.trim_start_matches("JSONRealmListServerIPAddresses:");
        let json: serde_json::Value = serde_json::from_str(json_text).unwrap();
        assert_eq!(json["families"][0]["family"], 1);
        assert_eq!(json["families"][0]["addresses"][0]["ip"], "127.0.0.1");
        assert_eq!(json["families"][0]["addresses"][0]["port"], 8085);

        // JoinSecret is exactly 32 bytes.
        assert_eq!(by_name["Param_JoinSecret"].len(), 32);

        // RealmJoinTicket echoes the account id.
        assert_eq!(by_name["Param_RealmJoinTicket"], b"42");

        // BnetSessionKey is the session key.
        assert_eq!(by_name["Param_BnetSessionKey"], &[7u8; 64]);
    }

    #[tokio::test]
    async fn realm_join_rejects_unknown_realm() {
        let session =
            super::super::BgsSession::new("test-session".to_string(), super::super::Transport::Tcp);
        let state = make_test_state().await;
        let result = handle_command(
            Some("Command_RealmJoinRequest_v1"),
            Some(0xFFFF_FFFF),
            &session,
            &state,
        );
        assert!(result.is_err());
    }

    async fn make_test_state() -> Arc<super::super::BgsState> {
        Arc::new(super::super::BgsState {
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
}
