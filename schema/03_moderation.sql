CREATE TABLE invite_opt_outs (
    guild_id  BIGINT NOT NULL,
    user_id   BIGINT NOT NULL,
    PRIMARY KEY (guild_id, user_id)
);

CREATE TABLE member_cooldowns (
    guild_id  BIGINT NOT NULL,
    user_id   BIGINT NOT NULL,
    kind      TEXT NOT NULL,
    until     TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (guild_id, user_id, kind)
);
