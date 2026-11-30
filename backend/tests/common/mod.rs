// Shared helpers for La Ruche integration tests.
// Each integration test file imports this module with `mod common;`.
//
// Database: when `DATABASE_URL` is set (CI, docker-compose) the harness uses
// that PostgreSQL instance directly. Otherwise it boots a real ephemeral
// PostgreSQL (postgresql_embedded — binary cached after first download) so the
// suite stays runnable with zero external services on a developer machine.
// S3-compatible storage is always replaced by an in-process wiremock HTTP stub.
#![allow(dead_code)]

use std::sync::Arc;

use axum_test::TestServer;
use laruche::config::{AppConfig, AppSettings, AuthSettings, DbSettings, S3Settings};
use postgresql_embedded::PostgreSQL;
use serde_json::json;
use sqlx::PgPool;
use tokio::sync::OnceCell;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Process-wide test infrastructure, initialised once per test binary.
/// The embedded PostgreSQL server and the wiremock server are kept alive for
/// the whole process lifetime by holding them here.
struct Infra {
    cfg: AppConfig,
    // Kept alive for the whole process when we booted an embedded server;
    // `None` when an external `DATABASE_URL` (CI / docker) is used.
    _pg: Option<PostgreSQL>,
    _s3: MockServer,
}

static INFRA: OnceCell<Infra> = OnceCell::const_new();

async fn infra() -> &'static Infra {
    INFRA
        .get_or_init(|| async {
            // ── PostgreSQL ────────────────────────────────────────────
            // Prefer an externally provided database (CI, docker-compose);
            // fall back to an embedded server for local zero-setup runs.
            let (db_url, pg) = match std::env::var("DATABASE_URL") {
                Ok(url) if !url.is_empty() => (url, None),
                _ => {
                    let mut pg = PostgreSQL::default();
                    pg.setup().await.expect("embedded postgres setup");
                    pg.start().await.expect("embedded postgres start");
                    let db_name = "laruche_test";
                    pg.create_database(db_name)
                        .await
                        .expect("create test database");
                    let url = pg.settings().url(db_name);
                    (url, Some(pg))
                }
            };

            // Run migrations once against the test database.
            let pool = PgPool::connect(&db_url)
                .await
                .expect("connect for migrations");
            sqlx::migrate!("./migrations")
                .run(&pool)
                .await
                .expect("run migrations");
            pool.close().await;

            // ── HTTP mock standing in for S3-compatible storage ───────
            // A catch-all 200 covers the bucket/object operations performed
            // during tests (CreateBucket, CopyObject, DeleteObject, …).
            // Presigning is computed locally and makes no HTTP call.
            let s3 = MockServer::start().await;
            Mock::given(any())
                .respond_with(ResponseTemplate::new(200))
                .mount(&s3)
                .await;
            let s3_uri = s3.uri();

            let cfg = test_config_from(db_url, s3_uri);
            Infra {
                cfg,
                _pg: pg,
                _s3: s3,
            }
        })
        .await
}

/// Returns the shared test config (same one used by `test_db`/`test_server`),
/// for callers that need `cfg.auth` (e.g. to hash a password) without a pool.
pub async fn test_config() -> AppConfig {
    infra().await.cfg.clone()
}

/// Builds a fully programmatic test configuration — no config file or env vars.
fn test_config_from(db_url: String, s3_uri: String) -> AppConfig {
    AppConfig {
        app: AppSettings {
            host: "127.0.0.1".to_string(),
            port: 0,
            public_url: "http://localhost".to_string(),
            name: "La Ruche Test".to_string(),
            demo_mode: false,
        },
        db: DbSettings {
            url: db_url,
            max_connections: 5,
        },
        s3: S3Settings {
            endpoint_url: s3_uri.clone(),
            region: "us-east-1".to_string(),
            access_key_id: "test".to_string(),
            secret_access_key: "test".to_string(),
            bucket_prefix: "laruche".to_string(),
            staging_bucket: "laruche-staging".to_string(),
            presigned_ttl_secs: 900,
            public_url: Some(s3_uri),
            cleanup_enabled: false,
        },
        auth: AuthSettings {
            // 256-bit secret (min required by the jwt module).
            jwt_secret: "test-secret-test-secret-test-secret-0123456789ab".to_string(),
            access_token_ttl_secs: 3600,
            refresh_token_ttl_days: 7,
            invitation_ttl_days: 7,
            reset_token_ttl_secs: 3600,
            vendor_token_ttl_days: 30,
            // Minimal Argon2 cost — fast hashing for tests.
            argon2_memory_kb: 8,
            argon2_iterations: 1,
        },
    }
}

/// Returns the shared test config and a fresh pool to the test database.
/// Both `test_db()` and `test_server()` target the same database, so data
/// seeded via the returned pool is visible to the running application.
pub async fn test_db() -> (AppConfig, PgPool) {
    let infra = infra().await;
    let pool = PgPool::connect(&infra.cfg.db.url)
        .await
        .expect("connect to test database");
    (infra.cfg.clone(), pool)
}

/// Creates a test server with the full application stack, wired to the
/// embedded PostgreSQL database and the wiremock S3 stub. Cookie persistence
/// is enabled so authenticated flows (login/bootstrap) carry over between
/// requests on the same server instance.
pub async fn test_server() -> TestServer {
    let (cfg, pool) = test_db().await;
    server_for(cfg, pool).await
}

/// Like [`test_server`], but wired to a brand-new, freshly-migrated database
/// dedicated to the caller. Use this for flows that require a pristine instance
/// (e.g. first-run onboarding, which asserts an empty `user_account` and relies
/// on the bootstrap first-run guard): the shared test database is polluted by
/// every other integration binary, so order-independent isolation is mandatory.
pub async fn isolated_test_server() -> TestServer {
    let infra = infra().await;

    // Carve out a uniquely-named database on the same PostgreSQL server.
    // The name is a server-generated UUID identifier — no user input — so the
    // `AssertSqlSafe` wrapper required by sqlx 0.9 carries no injection risk.
    let db_name = format!("laruche_test_{}", uuid::Uuid::new_v4().simple());
    let admin = PgPool::connect(&infra.cfg.db.url)
        .await
        .expect("connect to create isolated database");
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE DATABASE \"{db_name}\""
    )))
    .execute(&admin)
    .await
    .expect("create isolated database");
    admin.close().await;

    // Point a config clone at the new database and migrate it.
    let mut url = url::Url::parse(&infra.cfg.db.url).expect("parse test database url");
    url.set_path(&format!("/{db_name}"));
    let db_url = url.to_string();

    let pool = PgPool::connect(&db_url)
        .await
        .expect("connect to isolated database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("run migrations on isolated database");

    let mut cfg = infra.cfg.clone();
    cfg.db.url = db_url;
    server_for(cfg, pool).await
}

/// Like [`isolated_test_server`], but also returns a second pool connected to
/// the same isolated database, for tests that need to assert on rows written
/// as a side effect of an API call (e.g. the audit trail) without an HTTP
/// surface to read them back through.
pub async fn isolated_test_server_with_pool() -> (TestServer, PgPool) {
    let infra = infra().await;

    let db_name = format!("laruche_test_{}", uuid::Uuid::new_v4().simple());
    let admin = PgPool::connect(&infra.cfg.db.url)
        .await
        .expect("connect to create isolated database");
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE DATABASE \"{db_name}\""
    )))
    .execute(&admin)
    .await
    .expect("create isolated database");
    admin.close().await;

    let mut url = url::Url::parse(&infra.cfg.db.url).expect("parse test database url");
    url.set_path(&format!("/{db_name}"));
    let db_url = url.to_string();

    let pool = PgPool::connect(&db_url)
        .await
        .expect("connect to isolated database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("run migrations on isolated database");

    let audit_pool = pool.clone();

    let mut cfg = infra.cfg.clone();
    cfg.db.url = db_url;
    let server = server_for(cfg, pool).await;
    (server, audit_pool)
}

/// Like [`test_server`], but reuses an already-obtained pool (e.g. from
/// `test_db`) that the caller seeded, instead of opening a new connection.
pub async fn test_server_with_pool(cfg: AppConfig, pool: PgPool) -> TestServer {
    server_for(cfg, pool).await
}

/// Assembles the application stack into a cookie-persisting `TestServer`.
async fn server_for(cfg: AppConfig, pool: PgPool) -> TestServer {
    let storage = laruche::storage::client::StorageClient::new(&cfg.s3)
        .await
        .expect("storage");

    let state = Arc::new(laruche::db::AppState { pool, storage, cfg });
    let webauthn = laruche::auth::passkey::build_webauthn(&state.cfg.app).expect("webauthn");
    let app = laruche::api::router(state, webauthn);

    let mut server = TestServer::new(app);
    server.save_cookies();
    server
}

/// Minimal valid bootstrap payload used across onboarding and assembly tests.
pub fn bootstrap_payload() -> serde_json::Value {
    json!({
        "email": "syndic@test.fr",
        "last_name": "Martin",
        "first_name": "Sophie",
        "password": "MotDePasse123!",
        "building_name": "Résidence Les Tests",
        "address_line1": "1 rue des Tests",
        "postal_code": "75001",
        "city": "Paris",
        "shares_total": 1000
    })
}

// ── RBAC test helpers ────────────────────────────────────────────────────────

/// Seeded users (one per role) sharing a dedicated building, with pre-built
/// Bearer JWTs. Used by per-domain RBAC matrix tests.
pub struct RbacCtx {
    pub building_id: uuid::Uuid,
    pub manager_id: uuid::Uuid,
    pub coowner_id: uuid::Uuid,
    pub coowner_email: String,
    pub manager_jwt: String,
    pub board_member_jwt: String,
    pub coowner_jwt: String,
    pub tenant_jwt: String,
}

/// Inserts a user with the given role in the building and returns its id.
pub async fn rbac_insert_user(
    pool: &sqlx::PgPool,
    cfg: &AppConfig,
    building_id: uuid::Uuid,
    role: laruche::domain::Role,
) -> uuid::Uuid {
    let user_id = uuid::Uuid::new_v4();
    let email = format!("rbac-{}-{}@test.local", role, uuid::Uuid::new_v4());
    let password_hash =
        laruche::auth::password::hash_password("MotDePasse123!", &cfg.auth).expect("hash");
    sqlx::query(
        "INSERT INTO user_account (id, email, last_name, first_name, password_hash) \
         VALUES ($1, $2, 'Rbac', 'User', $3)",
    )
    .bind(user_id)
    .bind(&email)
    .bind(&password_hash)
    .execute(pool)
    .await
    .expect("user");
    sqlx::query(
        "INSERT INTO user_building (user_id, building_id, roles) \
         VALUES ($1, $2, ARRAY[$3]::user_role[])",
    )
    .bind(user_id)
    .bind(building_id)
    .bind(role.to_string())
    .execute(pool)
    .await
    .expect("role");
    user_id
}

/// Reads the address a test user was created with, so a test can assert that
/// no journal row ever contains it.
pub async fn rbac_email(pool: &sqlx::PgPool, user_id: uuid::Uuid) -> String {
    sqlx::query_scalar::<_, Option<String>>("SELECT email FROM user_account WHERE id = $1")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .expect("email")
        .unwrap_or_default()
}

/// Creates a building plus one user per role (manager, board_member,
/// co_owner, tenant) and returns JWTs for each.
pub async fn rbac_setup() -> (RbacCtx, sqlx::PgPool) {
    let (cfg, pool) = test_db().await;

    let building_id = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO building (id, name, address_line1, postal_code, city, shares_total) \
         VALUES ($1, 'RbacTestBuilding', '1 rue Rbac', '75001', 'Paris', 1000)",
    )
    .bind(building_id)
    .execute(&pool)
    .await
    .expect("building");

    let manager_id =
        rbac_insert_user(&pool, &cfg, building_id, laruche::domain::Role::Manager).await;
    let board_member_id =
        rbac_insert_user(&pool, &cfg, building_id, laruche::domain::Role::BoardMember).await;
    let coowner_id =
        rbac_insert_user(&pool, &cfg, building_id, laruche::domain::Role::CoOwner).await;
    let tenant_id = rbac_insert_user(&pool, &cfg, building_id, laruche::domain::Role::Tenant).await;

    let jwt = |user_id: uuid::Uuid, role: laruche::domain::Role| {
        laruche::auth::jwt::generate_access_token(
            user_id,
            building_id,
            vec![role],
            &cfg.auth.jwt_secret,
            cfg.auth.access_token_ttl_secs,
        )
        .expect("token")
    };

    let coowner_email = rbac_email(&pool, coowner_id).await;
    let ctx = RbacCtx {
        building_id,
        manager_id,
        coowner_id,
        coowner_email,
        manager_jwt: jwt(manager_id, laruche::domain::Role::Manager),
        board_member_jwt: jwt(board_member_id, laruche::domain::Role::BoardMember),
        coowner_jwt: jwt(coowner_id, laruche::domain::Role::CoOwner),
        tenant_jwt: jwt(tenant_id, laruche::domain::Role::Tenant),
    };
    (ctx, pool)
}
