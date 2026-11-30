CREATE TABLE guild_settings (
    guild_id                  BIGINT PRIMARY KEY,
    creator_role_id           BIGINT,
    staff_role_id             BIGINT,
    log_channel_id            BIGINT,
    anchor_role_id            BIGINT,
    max_members               INT NOT NULL DEFAULT 25 CHECK (max_members BETWEEN 2 AND 500),
    max_managers              INT NOT NULL DEFAULT 3 CHECK (max_managers BETWEEN 0 AND 25),
    max_clans                 INT NOT NULL DEFAULT 100 CHECK (max_clans BETWEEN 1 AND 200),
    invite_ttl_minutes        INT NOT NULL DEFAULT 1440 CHECK (invite_ttl_minutes > 0),
    rejoin_cooldown_minutes   INT NOT NULL DEFAULT 1440 CHECK (rejoin_cooldown_minutes >= 0),
    rename_cooldown_minutes   INT NOT NULL DEFAULT 1440 CHECK (rename_cooldown_minutes >= 0),
    daily_invite_limit        INT NOT NULL DEFAULT 20 CHECK (daily_invite_limit > 0),
    blocked_words             TEXT[] NOT NULL DEFAULT '{}',
    updated_at                TIMESTAMPTZ NOT NULL DEFAULT now()
);
