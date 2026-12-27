use backend_rs::{
    config::Config,
    db::migrations::{MIGRATOR, run_migrations},
};
use sqlx::{PgPool, migrate::Migrator, postgres::PgPoolOptions};
use std::borrow::Cow;

/// Throwaway database that is dropped again when the test finishes.
struct TestDatabase {
    admin: PgPool,
    name: String,
    pool: PgPool,
}

impl TestDatabase {
    async fn create() -> Self {
        dotenvy::dotenv().ok();
        let config = Config::from_env();
        let admin = PgPoolOptions::new()
            .max_connections(1)
            .connect(&config.database_url)
            .await
            .expect("PostgreSQL must be accessible for integration tests");

        let name = format!("vt_mig_{:016x}", rand::random::<u64>());
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&admin)
            .await
            .expect("Test user must be allowed to create databases");

        let mut url = url::Url::parse(&config.database_url).unwrap();
        url.set_path(&name);
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(url.as_str())
            .await
            .unwrap();

        Self { admin, name, pool }
    }

    async fn drop(self) {
        self.pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP DATABASE {} WITH (FORCE)",
            self.name
        )))
        .execute(&self.admin)
        .await
        .unwrap();
    }

    /// Returns (version, execution_time) rows.
    async fn sqlx_history(&self) -> Vec<(i64, i64)> {
        sqlx::query_as("SELECT version, execution_time FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&self.pool)
            .await
            .unwrap()
    }

    async fn column_exists(&self, table: &str, column: &str) -> bool {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM information_schema.columns
                            WHERE table_name = $1 AND column_name = $2)",
        )
        .bind(table)
        .bind(column)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }
}

fn partial_migrator(max_version: i64) -> Migrator {
    Migrator {
        migrations: Cow::Owned(
            MIGRATOR
                .iter()
                .filter(|m| m.version <= max_version)
                .cloned()
                .collect(),
        ),
        ..Migrator::DEFAULT
    }
}

fn all_versions() -> Vec<i64> {
    MIGRATOR.iter().map(|m| m.version).collect()
}

fn executed(history: &[(i64, i64)]) -> Vec<i64> {
    history
        .iter()
        .filter(|(_, time)| *time > 0)
        .map(|(v, _)| *v)
        .collect()
}

#[tokio::test]
async fn test_fresh_database_applies_all_migrations_idempotently() {
    let db = TestDatabase::create().await;

    run_migrations(&db.pool)
        .await
        .expect("First run must succeed");
    let history = db.sqlx_history().await;
    assert_eq!(executed(&history), all_versions());
    assert!(db.column_exists("record_cache", "median_price").await);
    assert!(db.column_exists("manual_record_alias", "instance_id").await);
    assert!(db.column_exists("ai_connection", "base_url").await);
    assert!(db.column_exists("label_photo", "identify_provider").await);
    assert!(db.column_exists("app_user", "webauthn_user_id").await);
    assert!(db.column_exists("webauthn_credential", "passkey").await);
    assert!(db.column_exists("mcp_token", "token_hash").await);

    run_migrations(&db.pool)
        .await
        .expect("Second run must be a no-op");
    assert_eq!(db.sqlx_history().await, history);

    db.drop().await;
}

#[tokio::test]
async fn test_concurrent_runs_on_fresh_database_do_not_conflict() {
    let db = TestDatabase::create().await;

    let (a, b, c) = tokio::join!(
        run_migrations(&db.pool),
        run_migrations(&db.pool),
        run_migrations(&db.pool)
    );
    assert!(a.is_ok() && b.is_ok() && c.is_ok(), "{a:?} {b:?} {c:?}");
    assert_eq!(executed(&db.sqlx_history().await), all_versions());

    db.drop().await;
}

#[tokio::test]
async fn test_pending_migrations_run_on_existing_history() {
    let db = TestDatabase::create().await;
    partial_migrator(7).run(&db.pool).await.unwrap();

    run_migrations(&db.pool).await.unwrap();
    assert_eq!(executed(&db.sqlx_history().await), all_versions());
    assert!(db.column_exists("record_cache", "median_price").await);

    db.drop().await;
}

#[tokio::test]
async fn test_ai_connection_migration_backfills_openrouter_settings() {
    let db = TestDatabase::create().await;
    partial_migrator(17).run(&db.pool).await.unwrap();

    let user_id: i64 = sqlx::query_scalar(
        "INSERT INTO app_user (username, password, openrouter_api_key, openrouter_model)
         VALUES ('legacy', 'hash', 'v2:encrypted-key', 'legacy/model') RETURNING id",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO app_user (username, password, openrouter_model)
         VALUES ('model-only', 'hash', 'only/model')",
    )
    .execute(&db.pool)
    .await
    .unwrap();

    run_migrations(&db.pool).await.unwrap();

    let (kind, base_url, model, key, is_default): (String, String, String, Option<String>, bool) =
        sqlx::query_as(
            "SELECT kind, base_url, model, api_key, is_default
             FROM ai_connection WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(kind, "openrouter");
    assert_eq!(base_url, "https://openrouter.ai/api/v1");
    assert_eq!(model, "legacy/model");
    assert_eq!(key.as_deref(), Some("v2:encrypted-key"));
    assert!(is_default);

    let model_only: (String, Option<String>, bool) = sqlx::query_as(
        "SELECT model, api_key, is_default FROM ai_connection WHERE name = 'OpenRouter'
         AND user_id <> $1",
    )
    .bind(user_id)
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(model_only.0, "only/model");
    assert!(model_only.1.is_none());

    db.drop().await;
}

#[tokio::test]
async fn test_passkey_migration_assigns_unique_user_handles() {
    let db = TestDatabase::create().await;
    partial_migrator(19).run(&db.pool).await.unwrap();

    sqlx::query("INSERT INTO app_user (username, password) VALUES ('legacy_a', 'hash')")
        .execute(&db.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO app_user (username, password) VALUES ('legacy_b', 'hash')")
        .execute(&db.pool)
        .await
        .unwrap();

    run_migrations(&db.pool).await.unwrap();

    let handles: Vec<sqlx::types::Uuid> =
        sqlx::query_scalar("SELECT webauthn_user_id FROM app_user ORDER BY id")
            .fetch_all(&db.pool)
            .await
            .unwrap();
    assert_eq!(handles.len(), 2);
    assert_ne!(handles[0], handles[1]);
    assert!(
        db.column_exists("webauthn_credential", "credential_id")
            .await
    );

    // Deleting a user cascades to their passkeys.
    let user_id: i64 = sqlx::query_scalar("SELECT id FROM app_user WHERE username = 'legacy_a'")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO webauthn_credential (user_id, credential_id, passkey, name)
         VALUES ($1, $2, '{}'::jsonb, 'Test')",
    )
    .bind(user_id)
    .bind(vec![1u8, 2, 3])
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM app_user WHERE id = $1")
        .bind(user_id)
        .execute(&db.pool)
        .await
        .unwrap();
    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM webauthn_credential")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(remaining, 0);

    db.drop().await;
}

#[tokio::test]
async fn test_mcp_token_migration_cascades_with_user() {
    let db = TestDatabase::create().await;
    run_migrations(&db.pool).await.unwrap();

    let user_id: i64 = sqlx::query_scalar(
        "INSERT INTO app_user (username, password) VALUES ('mcp_owner', 'hash') RETURNING id",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO mcp_token (user_id, name, token_hash, token_prefix)
         VALUES ($1, 'Claude Desktop', $2, 'vtm_abcd')",
    )
    .bind(user_id)
    .bind("a".repeat(64))
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM app_user WHERE id = $1")
        .bind(user_id)
        .execute(&db.pool)
        .await
        .unwrap();
    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mcp_token")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(remaining, 0);

    db.drop().await;
}

#[tokio::test]
async fn test_unique_genres_migration_removes_duplicates_and_empty_genres() {
    let db = TestDatabase::create().await;
    partial_migrator(15).run(&db.pool).await.unwrap();

    let record_id: i64 = sqlx::query_scalar(
        "INSERT INTO record_cache (discogs_id, title) VALUES (1, 'Posen') RETURNING id",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    for genre in [
        Some("Rock"),
        Some("Rock"),
        Some("Pop"),
        Some("Rock"),
        None,
        None,
    ] {
        sqlx::query("INSERT INTO record_genres (record_id, genre) VALUES ($1, $2)")
            .bind(record_id)
            .bind(genre)
            .execute(&db.pool)
            .await
            .unwrap();
    }

    run_migrations(&db.pool).await.unwrap();

    let mut genres: Vec<String> =
        sqlx::query_scalar("SELECT genre FROM record_genres WHERE record_id = $1")
            .bind(record_id)
            .fetch_all(&db.pool)
            .await
            .unwrap();
    genres.sort();
    assert_eq!(genres, ["Pop", "Rock"]);

    let duplicate = sqlx::query("INSERT INTO record_genres (record_id, genre) VALUES ($1, 'Pop')")
        .bind(record_id)
        .execute(&db.pool)
        .await;
    assert!(
        duplicate.is_err(),
        "the same genre must not be stored twice"
    );
    let without_genre =
        sqlx::query("INSERT INTO record_genres (record_id, genre) VALUES ($1, NULL)")
            .bind(record_id)
            .execute(&db.pool)
            .await;
    assert!(without_genre.is_err(), "a genre is required");

    db.drop().await;
}
