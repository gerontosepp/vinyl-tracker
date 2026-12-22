-- Passkeys (WebAuthn, #429): each user gets an immutable random WebAuthn user handle
-- (never derived from personal data) and can register multiple discoverable passkeys.
ALTER TABLE app_user
    ADD COLUMN webauthn_user_id UUID NOT NULL DEFAULT gen_random_uuid();
ALTER TABLE app_user
    ADD CONSTRAINT uk_app_user_webauthn_user_id UNIQUE (webauthn_user_id);

CREATE TABLE webauthn_credential (
    id            BIGSERIAL    PRIMARY KEY,
    user_id       BIGINT       NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    credential_id BYTEA        NOT NULL,
    passkey       JSONB        NOT NULL,
    name          VARCHAR(100) NOT NULL,
    created_at    TIMESTAMP    NOT NULL DEFAULT (NOW() AT TIME ZONE 'UTC'),
    last_used_at  TIMESTAMP,
    CONSTRAINT uk_webauthn_credential_credential_id UNIQUE (credential_id)
);

CREATE INDEX idx_webauthn_credential_user_id ON webauthn_credential (user_id);
