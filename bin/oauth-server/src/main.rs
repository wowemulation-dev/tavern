// SPDX-License-Identifier: AGPL-3.0-only

//! `oauth-server` binary entry point.
//!
//! Replaces `oauth.battle.net`. Bootstrapping (config, pool, router, bind) lands
//! in a later milestone.

fn main() {
    // Server bootstrap lands in a later milestone.
}

#[cfg(test)]
mod tests {
    #[test]
    fn smoke() {
        assert_eq!("oauth-server".len(), 12);
    }
}
