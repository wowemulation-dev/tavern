// SPDX-License-Identifier: AGPL-3.0-only

//! OAuth 2.0 / OpenID Connect provider.
//!
//! Exposes an `axum` router implementing the `oauth.battle.net` surface:
//! discovery, authorize, token, userinfo, JWKS, and revocation endpoints.
//! Implemented in later milestones.

#[cfg(test)]
mod tests {
    #[test]
    fn smoke() {
        assert_eq!("tavern-oauth".len(), 12);
    }
}
