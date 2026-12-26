// SPDX-License-Identifier: AGPL-3.0-only

//! BGS WebSocket RPC transport — protobuf frame parsing and service routing.

pub mod frame;
pub mod method_id;
pub mod result_code;
pub mod service_hash;

// Generated protobuf code.
include!(concat!(env!("OUT_DIR"), "/bgs.protocol.rs"));

#[cfg(test)]
mod tests {
    use super::*;
    use prost::Message as _;

    /// The v2 Variant is a oneof (1.15.9 attribute_types.proto). The wire
    /// encoding must keep the descriptor field numbers: bool = 1,
    /// uint = 6, blob = 5.
    #[test]
    fn variant_v2_oneof_keeps_descriptor_field_numbers() {
        let cases: Vec<(variant_v2::Type, Vec<u8>)> = vec![
            (variant_v2::Type::BoolValue(true), vec![0x08, 0x01]),
            (variant_v2::Type::UintValue(1), vec![0x30, 0x01]),
            (
                variant_v2::Type::BlobValue(b"x".to_vec()),
                vec![0x2a, 0x01, 0x78],
            ),
        ];
        for (ty, expected) in cases {
            let v = VariantV2 {
                r#type: Some(ty.clone()),
            };
            let mut buf = Vec::new();
            v.encode(&mut buf).unwrap();
            assert_eq!(buf, expected);
            let decoded = VariantV2::decode(buf.as_slice()).unwrap();
            assert_eq!(decoded.r#type, Some(ty));
        }
    }

    /// GetSignedAccountStateResponse.token stays unset — no signed-state
    /// source is proven (PLAN §A4); the default encodes to an empty body.
    #[test]
    fn signed_account_state_default_is_empty() {
        let resp = GetSignedAccountStateResponse::default();
        let mut buf = Vec::new();
        resp.encode(&mut buf).unwrap();
        assert!(buf.is_empty());
    }
}
