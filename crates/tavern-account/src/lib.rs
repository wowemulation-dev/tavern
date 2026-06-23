// SPDX-License-Identifier: AGPL-3.0-only

//! Account management service.
//!
//! Exposes an `axum` router implementing the `account.battle.net` surface:
//! SRP login, account registration, the management API, and server-rendered
//! UI. Implemented in later milestones.

#[cfg(test)]
mod tests {
    #[test]
    fn smoke() {
        assert_eq!("tavern-account".len(), 14);
    }
}
