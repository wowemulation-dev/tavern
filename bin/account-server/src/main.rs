// SPDX-License-Identifier: AGPL-3.0-only

//! `account-server` binary entry point.
//!
//! Replaces `account.battle.net`. Bootstrapping lands in a later milestone.

fn main() {
    // Server bootstrap lands in a later milestone.
}

#[cfg(test)]
mod tests {
    #[test]
    fn smoke() {
        assert_eq!("account-server".len(), 14);
    }
}
