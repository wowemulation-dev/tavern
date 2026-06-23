// SPDX-License-Identifier: AGPL-3.0-only

//! Database pool, migrations, and repositories.
//!
//! Backed by PostgreSQL via `sqlx`. The pool, migration runner, and typed
//! repositories are implemented in later milestones.

#[cfg(test)]
mod tests {
    #[test]
    fn smoke() {
        assert_eq!("tavern-db".len(), 9);
    }
}
