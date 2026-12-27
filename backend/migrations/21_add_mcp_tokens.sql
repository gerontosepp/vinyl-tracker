-- Personal MCP access tokens (#441): only the SHA-256 hash and a short display prefix are stored.
-- Tokens authenticate the embedded MCP endpoint (`/api/mcp`) and are revoked with the account or
-- on password reset.
CREATE TABLE mcp_token (
    id           BIGSERIAL    PRIMARY KEY,
    user_id      BIGINT       NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    name         VARCHAR(100) NOT NULL,
    token_hash   CHAR(64)     NOT NULL,
    token_prefix VARCHAR(16)  NOT NULL,
    created_at   TIMESTAMP    NOT NULL DEFAULT (NOW() AT TIME ZONE 'UTC'),
    last_used_at TIMESTAMP,
    CONSTRAINT uk_mcp_token_token_hash UNIQUE (token_hash)
);

CREATE INDEX idx_mcp_token_user_id ON mcp_token (user_id);
