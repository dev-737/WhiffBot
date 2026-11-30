CREATE TABLE moderation_settings (
    guild_id        BIGINT PRIMARY KEY,
    log_channel_id  BIGINT,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE mod_cases (
    id            BIGSERIAL PRIMARY KEY,
    guild_id      BIGINT NOT NULL,
    case_number   INT NOT NULL,
    user_id       BIGINT NOT NULL,
    moderator_id  BIGINT NOT NULL,
    kind          TEXT NOT NULL CHECK (kind IN ('warn', 'mute', 'unmute', 'ban', 'unban')),
    reason        TEXT NOT NULL,
    expires_at    TIMESTAMPTZ,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT mod_cases_unique_number UNIQUE (guild_id, case_number)
);
CREATE INDEX mod_cases_by_user ON mod_cases (guild_id, user_id, created_at DESC);
