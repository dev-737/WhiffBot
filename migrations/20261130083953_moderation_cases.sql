-- Create "mod_cases" table
CREATE TABLE "mod_cases" (
    "id" bigserial NOT NULL,
    "guild_id" bigint NOT NULL,
    "case_number" integer NOT NULL,
    "user_id" bigint NOT NULL,
    "moderator_id" bigint NOT NULL,
    "kind" text NOT NULL,
    "reason" text NOT NULL,
    "expires_at" timestamptz NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "mod_cases_unique_number" UNIQUE ("guild_id", "case_number"),
    CONSTRAINT "mod_cases_kind_check" CHECK (kind = ANY (ARRAY['warn'::text, 'mute'::text, 'unmute'::text, 'ban'::text, 'unban'::text]))
);
-- Create index "mod_cases_by_user" to table: "mod_cases"
CREATE INDEX "mod_cases_by_user" ON "mod_cases" ("guild_id", "user_id", "created_at" DESC);
-- Create "moderation_settings" table
CREATE TABLE "moderation_settings" (
    "guild_id" bigint NOT NULL,
    "log_channel_id" bigint NULL,
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("guild_id")
);
