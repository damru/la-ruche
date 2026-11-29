mod common;

use laruche::domain::journal::{self, Action, EntityType, Event};
use serde_json::json;

/// ADR-013 §3: a failing activity projection is contained in a savepoint, the
/// mutation survives and only the journal row is missing.
#[tokio::test]
async fn a_failing_activity_sink_keeps_the_mutation() {
    let (_cfg, pool) = common::test_db().await;
    let (building_id, author_id) = seed_people(&pool).await;

    let mut tx = pool.begin().await.expect("begin");
    sqlx::query("ALTER TABLE activity_log RENAME TO activity_log_hidden")
        .execute(&mut *tx)
        .await
        .expect("rename activity_log");

    let report_id = insert_report(&mut tx, building_id, author_id).await;

    journal::emit(
        &mut *tx,
        &Event::activity(
            "tests::journal_fault",
            building_id,
            None,
            EntityType::Report,
            report_id,
            Action::Created,
            Some(json!({ "fault": true })),
        ),
    )
    .await
    .expect("a lenient sink failure must not abort the emit");

    tx.commit().await.expect("commit");

    let reports: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM report WHERE id = $1")
        .bind(report_id)
        .fetch_one(&pool)
        .await
        .expect("count reports");
    assert_eq!(reports, 1, "the mutation survives a lenient sink failure");

    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM activity_log WHERE entity_id = $1")
        .bind(report_id)
        .fetch_one(&pool)
        .await
        .expect("count journal rows");
    assert_eq!(rows, 0, "the projection is the only thing lost");
}

/// ADR-009: a failing probative write aborts the mutation.
#[tokio::test]
async fn a_failing_audit_sink_aborts_the_mutation() {
    let (_cfg, pool) = common::test_db().await;
    let (building_id, author_id) = seed_people(&pool).await;

    let mut tx = pool.begin().await.expect("begin");
    sqlx::query("ALTER TABLE audit_log RENAME TO audit_log_hidden")
        .execute(&mut *tx)
        .await
        .expect("rename audit_log");

    let budget_id = uuid::Uuid::new_v4();
    journal::emit(
        &mut *tx,
        &Event::audit(
            "tests::journal_fault",
            building_id,
            Some(author_id),
            EntityType::Budget,
            budget_id,
            Action::Create,
            None,
            Some(json!({ "status": "draft", "fiscal_year": 2026 })),
        ),
    )
    .await
    .expect_err("a strict sink failure must surface");

    tx.rollback().await.expect("rollback");

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit_log WHERE entity_id = $1")
        .bind(budget_id)
        .fetch_one(&pool)
        .await
        .expect("count audit rows");
    assert_eq!(count, 0, "no probative row may survive the rollback");

    let table: Option<String> = sqlx::query_scalar("SELECT to_regclass('public.audit_log')::text")
        .fetch_one(&pool)
        .await
        .expect("regclass");
    assert!(table.is_some(), "the rename must be rolled back");
}

async fn seed_people(pool: &sqlx::PgPool) -> (uuid::Uuid, uuid::Uuid) {
    let building_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO building (id, name, address_line1, postal_code, city, shares_total) \
         VALUES ($1, 'Journal Fault Test', '1 rue du Test', '75001', 'Paris', 1000) RETURNING id",
    )
    .bind(uuid::Uuid::new_v4())
    .fetch_one(pool)
    .await
    .expect("building");

    let author_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO user_account (email, last_name, first_name, password_hash) \
         VALUES ('journal-fault@test.local', 'Fault', 'Journal', 'x') RETURNING id",
    )
    .fetch_one(pool)
    .await
    .expect("author");

    (building_id, author_id)
}

async fn insert_report(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    building_id: uuid::Uuid,
    author_id: uuid::Uuid,
) -> uuid::Uuid {
    let id = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO report (id, building_id, author_id, title, is_anonymous) \
         VALUES ($1, $2, $3, 'Fault', FALSE)",
    )
    .bind(id)
    .bind(building_id)
    .bind(author_id)
    .execute(&mut **tx)
    .await
    .expect("report");
    id
}
