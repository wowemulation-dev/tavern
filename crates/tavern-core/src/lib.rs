// SPDX-License-Identifier: AGPL-3.0-only

//! Core domain types, errors, configuration, and crypto helpers.
//!
//! This crate is pure: no I/O, no async runtime, no database. It is the shared
//! foundation imported by `tavern-db`, `tavern-oauth`, and `tavern-account`.
//! Functionality lands in later milestones.

#[cfg(test)]
mod tests {
    #[test]
    fn smoke() {
        assert_eq!("tavern-core".len(), 11);
    }
}
