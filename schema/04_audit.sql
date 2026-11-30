CREATE TABLE audit_log (
    id          BIGSERIAL PRIMARY KEY,
    guild_id    BIGINT NOT NULL,
    clan_id     BIGINT,
    actor_id    BIGINT NOT NULL,
    action      TEXT NOT NULL,
    target_id   BIGINT,
    details     JSONB NOT NULL DEFAULT '{}',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX audit_log_by_guild ON audit_log (guild_id, created_at DESC);
CREATE INDEX audit_log_by_clan ON audit_log (clan_id, created_at DESC);
