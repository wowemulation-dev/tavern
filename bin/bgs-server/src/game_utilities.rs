// SPDX-License-Identifier: AGPL-3.0-only

//! `GameUtilities::ProcessClientRequest` handler for realm list flow.
//!
//! The WoW Classic 1.13.2 client sends `Command_*_v1` attributes inside
//! `ClientRequest` messages to negotiate realm-list access. This module
//! handles the first two commands needed for the client to display the
//! realm screen:
//!
//! 1. `Command_RealmListTicketRequest_v1` — issues an opaque realm-list
//!    ticket. The client sends `Param_Identity` + `Param_ClientInfo`.
//! 2. `Command_RealmListRequest_v1` — returns the realm catalog as
//!    zlib-compressed JSON.
//!
//! The carrier protos (`ClientRequest`, `ClientResponse`, `Attribute`,
//! `Variant`) are identical across BGS v1 and v2, so this handler is
//! version-agnostic.

use std::sync::Arc;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use prost::Message as _;
use tavern_bgs::frame::serialize_frame;
use tavern_bgs::{Attribute, ClientRequest, ClientResponse, Header, Variant};
use tracing::{info, warn};

use prost::bytes::Bytes;

/// Build a response to `GameUtilities::ProcessClientRequest`.
///
/// Parses the `ClientRequest` attributes, routes to the matching command
/// handler, and returns zero or more response frames.
pub async fn handle_process_client_request(
    _state: &Arc<super::BgsState>,
    session: &mut super::BgsSession,
    header: &Header,
    body: &[u8],
) -> anyhow::Result<Vec<Bytes>> {
    let sid = &session.id;
    let request = ClientRequest::decode(body)?;

    // Find the first `Command_*_v1` attribute.
    let command_attr = request
        .attribute
        .iter()
        .find(|a| a.name.starts_with("Command_"));

    let command_name = match command_attr {
        Some(a) => a.name.as_str(),
        None => {
            warn!(
                session_id = %sid,
                "ProcessClientRequest with no Command_* attribute"
            );
            return Ok(vec![build_empty_response(header)?]);
        }
    };

    info!(session_id = %sid, command_name, "ProcessClientRequest");

    match command_name {
        "Command_RealmListTicketRequest_v1" => {
            handle_realm_list_ticket_request(sid, header, &request)
        }
        "Command_RealmListRequest_v1" => {
            handle_realm_list_request(sid, header, &request)
        }
        "Command_LastCharPlayedRequest_v1" => {
            info!(session_id = %sid, "LastCharPlayed — returning empty");
            Ok(vec![build_empty_response(header)?])
        }
        "Command_RealmJoinRequest_v1" => {
            info!(session_id = %sid, "RealmJoin — returning stub");
            let response = ClientResponse {
                attribute: vec![
                    Attribute {
                        name: "Param_ServerAddresses".to_string(),
                        value: Variant {
                            blob_value: Some(b"{\"addresses\":[]}".to_vec()),
                            ..Default::default()
                        },
                    },
                    Attribute {
                        name: "Param_JoinSecret".to_string(),
                        value: Variant {
                            blob_value: Some(vec![0u8; 32]),
                            ..Default::default()
                        },
                    },
                ],
            };
            build_response(header, &response)
        }
        "Command_CharacterListRequest_v1" => {
            info!(session_id = %sid, "CharacterList — returning empty");
            Ok(vec![build_empty_response(header)?])
        }
        _ => {
            info!(
                session_id = %sid,
                command_name, "unknown command — returning empty"
            );
            Ok(vec![build_empty_response(header)?])
        }
    }
}

/// Handle `Command_RealmListTicketRequest_v1`.
///
/// Parses `Param_Identity` (JSON-encoded identity blob) and `Param_ClientInfo`
/// (JSON-encoded client info with `secret`). Returns `Param_RealmListTicket`
/// as an opaque string blob.
fn handle_realm_list_ticket_request(
    session_id: &str,
    header: &Header,
    request: &ClientRequest,
) -> anyhow::Result<Vec<Bytes>> {
    // Parse Param_Identity to extract game account info.
    let identity_blob = request
        .attribute
        .iter()
        .find(|a| a.name == "Param_Identity")
        .and_then(|a| a.value.blob_value.as_deref());

    let _client_info_blob = request
        .attribute
        .iter()
        .find(|a| a.name == "Param_ClientInfo")
        .and_then(|a| a.value.blob_value.as_deref());

    info!(
        session_id,
        identity = ?identity_blob.map(|b| String::from_utf8_lossy(b).to_string()),
        "RealmListTicketRequest"
    );

    // Return an opaque realm-list ticket. TrinityCore uses the literal
    // string "AuthRealmListTicket".
    let ticket = b"AuthRealmListTicket";

    let response = ClientResponse {
        attribute: vec![Attribute {
            name: "Param_RealmListTicket".to_string(),
            value: Variant {
                blob_value: Some(ticket.to_vec()),
                ..Default::default()
            },
        }],
    };

    build_response(header, &response)
}

/// Handle `Command_RealmListRequest_v1`.
///
/// Returns `Param_RealmList` as zlib-compressed JSON containing the realm
/// catalog. The JSON is prefixed with the type name `JSONRealmListUpdates:`
/// per the realmlist flow spec.
fn handle_realm_list_request(
    session_id: &str,
    header: &Header,
    _request: &ClientRequest,
) -> anyhow::Result<Vec<Bytes>> {
    info!(session_id, "RealmListRequest");

    // Build the realm list JSON.
    // The realm address is an encoded u32: (region << 24) | (site << 16) | (realm << 8) | flags.
    // Region 1 = US, site 1, realm 1, no flags = 0x01010100.
    let realm_address: u32 = 0x0101_0100;

    let realm_list_json = serde_json::json!({
        "updates": [{
            "update": {
                "wowRealmAddress": realm_address,
                "realmName": {
                    "enUS": "Tavern Realm"
                },
                "cfgTimezonesID": 1,
                "populationState": 1,
                "version": {
                    "major": 1,
                    "minor": 13,
                    "patch": 2,
                    "build": 31650
                }
            }
        }]
    });

    let json_payload = format!("JSONRealmListUpdates:{}", realm_list_json);

    // Zlib-compress with 4-byte LE uncompressed-length prefix.
    let uncompressed = json_payload.as_bytes();
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    std::io::Write::write_all(&mut encoder, uncompressed)?;
    let compressed = encoder.finish()?;

    // 4-byte LE uncompressed length + compressed data.
    let len_prefix = (uncompressed.len() as u32).to_le_bytes();
    let mut blob = Vec::with_capacity(4 + compressed.len());
    blob.extend_from_slice(&len_prefix);
    blob.extend_from_slice(&compressed);

    // Build Param_CharacterCountList (empty stub).
    let count_json = serde_json::json!({"counts": []});
    let count_payload = format!("JSONRealmCharacterCountList:{}", count_json);
    let count_uncompressed = count_payload.as_bytes();
    let mut count_encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    std::io::Write::write_all(&mut count_encoder, count_uncompressed)?;
    let count_compressed = count_encoder.finish()?;
    let count_len_prefix = (count_uncompressed.len() as u32).to_le_bytes();
    let mut count_blob = Vec::with_capacity(4 + count_compressed.len());
    count_blob.extend_from_slice(&count_len_prefix);
    count_blob.extend_from_slice(&count_compressed);

    let response = ClientResponse {
        attribute: vec![
            Attribute {
                name: "Param_RealmList".to_string(),
                value: Variant {
                    blob_value: Some(blob),
                    ..Default::default()
                },
            },
            Attribute {
                name: "Param_CharacterCountList".to_string(),
                value: Variant {
                    blob_value: Some(count_blob),
                    ..Default::default()
                },
            },
        ],
    };

    build_response(header, &response)
}

/// Build a response frame for a `ClientResponse`.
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

/// Build an empty success response frame.
fn build_empty_response(header: &Header) -> anyhow::Result<Bytes> {
    let response = ClientResponse::default();
    let resp_header = Header {
        service_id: header.service_id,
        method_id: header.method_id,
        token: header.token,
        service_hash: header.service_hash,
        is_response: Some(true),
        status: Some(0),
        ..Default::default()
    };
    serialize_frame(&resp_header, Some(&response.encode_to_vec())).map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn realm_list_json_is_valid() {
        let json = serde_json::json!({
            "updates": [{
                "update": {
                    "wowRealmAddress": 0x0101_0100u32,
                    "realmName": { "enUS": "Tavern Realm" },
                    "cfgTimezonesID": 1,
                    "populationState": 1,
                    "version": {
                        "major": 1, "minor": 13, "patch": 2, "build": 31650
                    }
                }
            }]
        });
        let s = serde_json::to_string(&json).unwrap();
        assert!(s.contains("Tavern Realm"));
        assert!(s.contains("31650"));
    }

    #[test]
    fn zlib_round_trip() {
        let payload = "JSONRealmListUpdates:{\"test\":true}";
        let uncompressed = payload.as_bytes();
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        std::io::Write::write_all(&mut encoder, uncompressed).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut decoder = flate2::read::ZlibDecoder::new(&compressed[..]);
        let mut decompressed = String::new();
        std::io::Read::read_to_string(&mut decoder, &mut decompressed).unwrap();
        assert_eq!(decompressed, payload);
    }
}

