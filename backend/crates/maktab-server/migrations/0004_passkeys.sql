-- Passkey (WebAuthn) untuk login tanpa kata sandi.
-- users.webauthn_id: identitas pengguna untuk authenticator (UUID acak, bukan id internal).
ALTER TABLE users ADD COLUMN webauthn_id UUID NOT NULL DEFAULT gen_random_uuid();
CREATE UNIQUE INDEX users_webauthn_id_key ON users(webauthn_id);

CREATE TABLE user_passkeys (
    id           BIGSERIAL PRIMARY KEY,
    user_id      BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    cred_id      BYTEA NOT NULL UNIQUE,
    passkey      JSONB NOT NULL,           -- webauthn_rs::Passkey (kunci publik & penghitung)
    name         TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_used_at TIMESTAMPTZ
);
CREATE INDEX user_passkeys_user_idx ON user_passkeys(user_id);
