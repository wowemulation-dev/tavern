-- v2 auth tokens: bridge a pending v2 BGS logon (minted at LogonRequestV2)
-- to the account that completed the out-of-band web login. The account
-- server binds token -> account_id when the web login completes; the BGS
-- server consumes the token at VerifyAuthToken.

CREATE TABLE v2_auth_tokens (
    token         TEXT        PRIMARY KEY,
    account_id    BIGINT      NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at    TIMESTAMPTZ NOT NULL,
    used          BOOLEAN     NOT NULL DEFAULT FALSE
);
