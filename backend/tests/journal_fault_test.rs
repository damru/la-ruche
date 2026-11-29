mod common;

use laruche::domain::journal::{self, Action, EntityType, Event};
use serde_json::json;

/// A failing sink must abort the mutation: the journal row and the entity it
/// documents live or die in the same transaction (ADR-013, EP-018-S08 §8).
#[tokio::test]
async fn a_failing_activity_sink_aborts_the_mutation() {
    let (_cfg, pool) = common::test_db().await;

    let building_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO building (id, name, address_line1, postal_code, city, shares_total) \
         VALUES ($1, 'Journal Fault Test', '1 rue du Test', '75001', 'Paris', 1000) RETURNING id",
    )
    .bind(uuid::Uuid::new_v4())
    .fetch_one(&pool)
    .await
    .expect("building");

    let author_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO user_account (email, last_name, first_name, password_hash) \
         VALUES ('journal-fault@test.local', 'Fault', 'Journal', 'x') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .expect("author");

    let mut tx = pool.begin().await.expect("begin");

    // Break the activity journal inside the transaction: emit must surface the
    // error instead of swallowing it.
    sqlx::query("ALTER TABLE activity_log RENAME TO activity_log_hidden")
        .execute(&mut *tx)
        .await
        .expect("rename activity_log");

    let report_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO report (id, building_id, author_id, title, is_anonymous) \
         VALUES ($1, $2, $3, 'Fault', FALSE) RETURNING id",
    )
    .bind(uuid::Uuid::new_v4())
    .bind(building_id)
    .bind(author_id)
    .fetch_one(&mut *tx)
    .await
    .expect("report");

    let emitted = journal::emit(
        &mut *tx,
        &Event::new(
            building_id,
            None,
            EntityType::Report,
            report_id,
            Action::Created,
            Some(json!({ "fault": true })),
            None,
            None,
            "tests::journal_fault",
        ),
    )
    .await;
    assert!(emitted.is_err(), "a broken sink must fail the emit");

    tx.rollback().await.expect("rollback");

    let reports: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM report WHERE id = $1")
        .bind(report_id)
        .fetch_one(&pool)
        .await
        .expect("count reports");
    assert_eq!(reports, 0, "the mutation must not survive a failed journal");

    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM activity_log WHERE entity_id = $1")
        .bind(report_id)
        .fetch_one(&pool)
        .await
        .expect("count journal rows");
    assert_eq!(rows, 0, "no journal row may survive the rollback");

    let table: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.activity_log')::text")
            .fetch_one(&pool)
            .await
            .expect("regclass");
    assert!(table.is_some(), "the rename must be rolled back");
}
