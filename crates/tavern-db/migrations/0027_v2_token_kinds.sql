-- v2 auth token kinds (PLAN.md A1). Two roles the single-use
-- v2_auth_tokens table conflated:
--
--   challenge — bridges one pending v2 BGS logon. Minted session-bound
--     and account-unassigned at LogonRequestV2, bound to the account by
--     the web login, consumed single-use at VerifyAuthToken.
--   cached    — long-lived, revocable, account-bound token issued by
--     GenerateAuthToken after a successful logon. The client stores it
--     and presents it in LogonOptions.auth_token at the next logon.
--
-- account_id becomes nullable: a challenge token exists before the web
-- login names its account; bind() fills it in.

ALTER TABLE v2_auth_tokens
    ADD COLUMN kind       TEXT        NOT NULL DEFAULT 'challenge'
        CONSTRAINT v2_auth_tokens_kind_check CHECK (kind IN ('challenge', 'cached')),
    ADD COLUMN session_id TEXT,
    ADD COLUMN revoked_at TIMESTAMPTZ;

ALTER TABLE v2_auth_tokens
    ALTER COLUMN account_id DROP NOT NULL;

-- Cached tokens are looked up by token only; challenge consumption is
-- single-row by primary key. No extra index needed at tavern's scale.