CREATE TABLE clans (
    id               BIGSERIAL PRIMARY KEY,
    guild_id         BIGINT NOT NULL,
    name             TEXT NOT NULL,
    role_id          BIGINT NOT NULL,
    description      TEXT,
    primary_color    INT,
    secondary_color  INT,
    recruiting       BOOLEAN NOT NULL DEFAULT TRUE,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    renamed_at       TIMESTAMPTZ
);
CREATE UNIQUE INDEX clans_unique_name_per_guild ON clans (guild_id, lower(name));
CREATE UNIQUE INDEX clans_unique_role ON clans (role_id);

CREATE TABLE clan_members (
    guild_id   BIGINT NOT NULL,
    user_id    BIGINT NOT NULL,
    clan_id    BIGINT NOT NULL REFERENCES clans (id) ON DELETE CASCADE,
    rank       TEXT NOT NULL CHECK (rank IN ('leader', 'manager', 'member')),
    joined_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (guild_id, user_id)
);
CREATE INDEX clan_members_by_clan ON clan_members (clan_id);
CREATE UNIQUE INDEX clan_members_one_leader ON clan_members (clan_id) WHERE rank = 'leader';

CREATE TABLE clan_invites (
    id          BIGSERIAL PRIMARY KEY,
    clan_id     BIGINT NOT NULL REFERENCES clans (id) ON DELETE CASCADE,
    guild_id    BIGINT NOT NULL,
    user_id     BIGINT NOT NULL,
    invited_by  BIGINT NOT NULL,
    status      TEXT NOT NULL DEFAULT 'pending'
                CHECK (status IN ('pending', 'accepted', 'declined', 'revoked', 'expired')),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at  TIMESTAMPTZ NOT NULL
);
CREATE UNIQUE INDEX clan_invites_one_pending ON clan_invites (clan_id, user_id) WHERE status = 'pending';
CREATE INDEX clan_invites_by_user ON clan_invites (guild_id, user_id, status);

CREATE TABLE clan_join_requests (
    id          BIGSERIAL PRIMARY KEY,
    clan_id     BIGINT NOT NULL REFERENCES clans (id) ON DELETE CASCADE,
    guild_id    BIGINT NOT NULL,
    user_id     BIGINT NOT NULL,
    status      TEXT NOT NULL DEFAULT 'pending'
                CHECK (status IN ('pending', 'approved', 'denied', 'withdrawn')),
    decided_by  BIGINT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX clan_join_requests_one_pending ON clan_join_requests (clan_id, user_id) WHERE status = 'pending';
