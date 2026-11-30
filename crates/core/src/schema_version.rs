use sqlx::PgPool;

const ATLAS_CHECKSUMS: &str = include_str!("../../../migrations/atlas.sum");

pub fn expected_schema_version() -> Option<&'static str> {
    ATLAS_CHECKSUMS
        .lines()
        .skip(1)
        .filter_map(|line| line.split('_').next())
        .filter(|version| !version.is_empty() && version.chars().all(|character| character.is_ascii_digit()))
        .max()
}

#[derive(Debug, thiserror::Error)]
pub enum SchemaVersionError {
    #[error("could not read the Atlas revision table: {0}")]
    Unreadable(#[from] sqlx::Error),
    #[error(
        "the database has no Atlas migrations applied yet. Run: atlas migrate apply --env production"
    )]
    NeverMigrated,
    #[error(
        "the database is at schema version {applied} but this build needs {expected}. \
         Run: atlas migrate apply --env production"
    )]
    Behind { applied: String, expected: String },
    #[error("the last Atlas migration ({version}) did not finish cleanly: {reason}")]
    Broken { version: String, reason: String },
}

pub async fn ensure_schema_is_current(pool: &PgPool) -> Result<(), SchemaVersionError> {
    let Some(expected) = expected_schema_version() else {
        return Ok(());
    };

    let table_exists: bool =
        sqlx::query_scalar("SELECT to_regclass('public.atlas_schema_revisions') IS NOT NULL")
            .fetch_one(pool)
            .await?;
    if !table_exists {
        return Err(SchemaVersionError::NeverMigrated);
    }

    let latest: Option<(String, i64, i64, Option<String>)> = sqlx::query_as(
        "SELECT version, applied, total, error
         FROM public.atlas_schema_revisions
         WHERE version NOT LIKE '.%'
         ORDER BY version DESC
         LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;

    let Some((applied_version, applied, total, error)) = latest else {
        return Err(SchemaVersionError::NeverMigrated);
    };
    if let Some(reason) = error.filter(|reason| !reason.is_empty()) {
        return Err(SchemaVersionError::Broken { version: applied_version, reason });
    }
    if applied < total {
        return Err(SchemaVersionError::Broken {
            version: applied_version,
            reason: format!("only {applied} of {total} statements ran"),
        });
    }
    if applied_version.as_str() < expected {
        return Err(SchemaVersionError::Behind { applied: applied_version, expected: expected.to_owned() });
    }
    if applied_version.as_str() > expected {
        tracing::warn!(applied = %applied_version, expected, "database schema is newer than this build");
    }
    Ok(())
}
