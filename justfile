set dotenv-load

default:
    @just --list

run:
    cargo run --release

check:
    cargo clippy --workspace --all-targets

schema-diff name:
    atlas migrate diff {{name}} --env local

migrate:
    atlas migrate apply --env local

migrate-production:
    atlas migrate apply --env production

status:
    atlas migrate status --env local

schema-inspect:
    atlas schema inspect --env local --url "env://src" --format '{{ "{{ sql . \"  \" }}" }}'

migrate-validate:
    atlas migrate validate --env local

migrate-hash:
    atlas migrate hash --env local

migrate-lint:
    atlas migrate lint --env ci

drift:
    atlas schema diff --env local --from "$DATABASE_URL" --to "file://schema" --exclude "atlas_schema_revisions"
