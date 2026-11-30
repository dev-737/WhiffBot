-- Create "audit_log" table
CREATE TABLE "audit_log" (
    "id" bigserial NOT NULL,
    "guild_id" bigint NOT NULL,
    "clan_id" bigint NULL,
    "actor_id" bigint NOT NULL,
    "action" text NOT NULL,
    "target_id" bigint NULL,
    "details" jsonb NOT NULL DEFAULT '{}',
    "created_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id")
);
-- Create index "audit_log_by_clan" to table: "audit_log"
CREATE INDEX "audit_log_by_clan" ON "audit_log" ("clan_id", "created_at" DESC);
-- Create index "audit_log_by_guild" to table: "audit_log"
CREATE INDEX "audit_log_by_guild" ON "audit_log" ("guild_id", "created_at" DESC);
-- Create "clans" table
CREATE TABLE "clans" (
    "id" bigserial NOT NULL,
    "guild_id" bigint NOT NULL,
    "name" text NOT NULL,
    "role_id" bigint NOT NULL,
    "description" text NULL,
    "primary_color" integer NULL,
    "secondary_color" integer NULL,
    "recruiting" boolean NOT NULL DEFAULT true,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "renamed_at" timestamptz NULL,
    PRIMARY KEY ("id")
);
-- Create index "clans_unique_name_per_guild" to table: "clans"
CREATE UNIQUE INDEX "clans_unique_name_per_guild" ON "clans" ("guild_id", (lower(name)));
-- Create index "clans_unique_role" to table: "clans"
CREATE UNIQUE INDEX "clans_unique_role" ON "clans" ("role_id");
-- Create "guild_settings" table
CREATE TABLE "guild_settings" (
    "guild_id" bigint NOT NULL,
    "creator_role_id" bigint NULL,
    "staff_role_id" bigint NULL,
    "log_channel_id" bigint NULL,
    "anchor_role_id" bigint NULL,
    "max_members" integer NOT NULL DEFAULT 25,
    "max_managers" integer NOT NULL DEFAULT 3,
    "max_clans" integer NOT NULL DEFAULT 100,
    "invite_ttl_minutes" integer NOT NULL DEFAULT 1440,
    "rejoin_cooldown_minutes" integer NOT NULL DEFAULT 1440,
    "rename_cooldown_minutes" integer NOT NULL DEFAULT 1440,
    "daily_invite_limit" integer NOT NULL DEFAULT 20,
    "blocked_words" text[] NOT NULL DEFAULT '{}',
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("guild_id"),
    CONSTRAINT "guild_settings_daily_invite_limit_check" CHECK (daily_invite_limit > 0),
    CONSTRAINT "guild_settings_invite_ttl_minutes_check" CHECK (invite_ttl_minutes > 0),
    CONSTRAINT "guild_settings_max_clans_check" CHECK ((max_clans >= 1) AND (max_clans <= 200)),
    CONSTRAINT "guild_settings_max_managers_check" CHECK ((max_managers >= 0) AND (max_managers <= 25)),
    CONSTRAINT "guild_settings_max_members_check" CHECK ((max_members >= 2) AND (max_members <= 500)),
    CONSTRAINT "guild_settings_rejoin_cooldown_minutes_check" CHECK (rejoin_cooldown_minutes >= 0),
    CONSTRAINT "guild_settings_rename_cooldown_minutes_check" CHECK (rename_cooldown_minutes >= 0)
);
-- Create "invite_opt_outs" table
CREATE TABLE "invite_opt_outs" (
    "guild_id" bigint NOT NULL,
    "user_id" bigint NOT NULL,
    PRIMARY KEY ("guild_id", "user_id")
);
-- Create "member_cooldowns" table
CREATE TABLE "member_cooldowns" (
    "guild_id" bigint NOT NULL,
    "user_id" bigint NOT NULL,
    "kind" text NOT NULL,
    "until" timestamptz NOT NULL,
    PRIMARY KEY ("guild_id", "user_id", "kind")
);
-- Create "clan_invites" table
CREATE TABLE "clan_invites" (
    "id" bigserial NOT NULL,
    "clan_id" bigint NOT NULL,
    "guild_id" bigint NOT NULL,
    "user_id" bigint NOT NULL,
    "invited_by" bigint NOT NULL,
    "status" text NOT NULL DEFAULT 'pending',
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "expires_at" timestamptz NOT NULL,
    PRIMARY KEY ("id"),
    CONSTRAINT "clan_invites_clan_id_fkey" FOREIGN KEY ("clan_id") REFERENCES "clans" ("id") ON UPDATE NO ACTION ON DELETE CASCADE,
    CONSTRAINT "clan_invites_status_check" CHECK (status = ANY (ARRAY['pending'::text, 'accepted'::text, 'declined'::text, 'revoked'::text, 'expired'::text]))
);
-- Create index "clan_invites_by_user" to table: "clan_invites"
CREATE INDEX "clan_invites_by_user" ON "clan_invites" ("guild_id", "user_id", "status");
-- Create index "clan_invites_one_pending" to table: "clan_invites"
CREATE UNIQUE INDEX "clan_invites_one_pending" ON "clan_invites" ("clan_id", "user_id") WHERE (status = 'pending'::text);
-- Create "clan_join_requests" table
CREATE TABLE "clan_join_requests" (
    "id" bigserial NOT NULL,
    "clan_id" bigint NOT NULL,
    "guild_id" bigint NOT NULL,
    "user_id" bigint NOT NULL,
    "status" text NOT NULL DEFAULT 'pending',
    "decided_by" bigint NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "clan_join_requests_clan_id_fkey" FOREIGN KEY ("clan_id") REFERENCES "clans" ("id") ON UPDATE NO ACTION ON DELETE CASCADE,
    CONSTRAINT "clan_join_requests_status_check" CHECK (status = ANY (ARRAY['pending'::text, 'approved'::text, 'denied'::text, 'withdrawn'::text]))
);
-- Create index "clan_join_requests_one_pending" to table: "clan_join_requests"
CREATE UNIQUE INDEX "clan_join_requests_one_pending" ON "clan_join_requests" ("clan_id", "user_id") WHERE (status = 'pending'::text);
-- Create "clan_members" table
CREATE TABLE "clan_members" (
    "guild_id" bigint NOT NULL,
    "user_id" bigint NOT NULL,
    "clan_id" bigint NOT NULL,
    "rank" text NOT NULL,
    "joined_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("guild_id", "user_id"),
    CONSTRAINT "clan_members_clan_id_fkey" FOREIGN KEY ("clan_id") REFERENCES "clans" ("id") ON UPDATE NO ACTION ON DELETE CASCADE,
    CONSTRAINT "clan_members_rank_check" CHECK (rank = ANY (ARRAY['leader'::text, 'manager'::text, 'member'::text]))
);
-- Create index "clan_members_by_clan" to table: "clan_members"
CREATE INDEX "clan_members_by_clan" ON "clan_members" ("clan_id");
-- Create index "clan_members_one_leader" to table: "clan_members"
CREATE UNIQUE INDEX "clan_members_one_leader" ON "clan_members" ("clan_id") WHERE (rank = 'leader'::text);
