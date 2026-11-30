mod common;

use serde_json::Value;
use uuid::Uuid;

struct AuditRow {
    entity_type: String,
    operation: String,
    old_values: Option<Value>,
    new_values: Option<Value>,
}

async fn audit_rows(pool: &sqlx::PgPool, entity_id: Uuid) -> Vec<AuditRow> {
    sqlx::query_as::<_, (String, String, Option<Value>, Option<Value>)>(
        "SELECT entity_type, operation, old_values, new_values
         FROM audit_log WHERE entity_id = $1 ORDER BY changed_at, id",
    )
    .bind(entity_id)
    .fetch_all(pool)
    .await
    .expect("audit_log")
    .into_iter()
    .map(
        |(entity_type, operation, old_values, new_values)| AuditRow {
            entity_type,
            operation,
            old_values,
            new_values,
        },
    )
    .collect()
}

#[tokio::test]
async fn changing_roles_writes_the_previous_and_new_set() {
    let (ctx, pool) = common::rbac_setup().await;
    let roles = vec!["manager".to_string()];

    laruche::db::user::update_roles(
        &pool,
        ctx.coowner_id,
        ctx.building_id,
        &roles,
        Some(ctx.manager_id),
    )
    .await
    .expect("update_roles");

    let rows = audit_rows(&pool, ctx.coowner_id).await;
    assert_eq!(rows.len(), 1, "one row per role change");
    assert_eq!(rows[0].entity_type, "user_account");
    assert_eq!(rows[0].operation, "ROLE_CHANGE");
    assert_eq!(
        rows[0].old_values.as_ref().expect("old")["roles"],
        serde_json::json!(["co_owner"])
    );
    assert_eq!(
        rows[0].new_values.as_ref().expect("new")["roles"],
        serde_json::json!(["manager"])
    );
}

#[tokio::test]
async fn setting_the_same_roles_writes_nothing() {
    let (ctx, pool) = common::rbac_setup().await;
    let roles = vec!["co_owner".to_string()];

    laruche::db::user::update_roles(
        &pool,
        ctx.coowner_id,
        ctx.building_id,
        &roles,
        Some(ctx.manager_id),
    )
    .await
    .expect("update_roles");

    assert!(
        audit_rows(&pool, ctx.coowner_id).await.is_empty(),
        "an unchanged role set must not produce evidence"
    );
}

#[tokio::test]
async fn changing_roles_of_a_foreign_membership_is_not_found() {
    let (ctx, pool) = common::rbac_setup().await;
    let stranger = Uuid::new_v4();

    let result = laruche::db::user::update_roles(
        &pool,
        stranger,
        ctx.building_id,
        &["manager".to_string()],
        Some(ctx.manager_id),
    )
    .await;

    assert!(
        result.is_err(),
        "a missing membership is an error, not a silent write"
    );
    assert!(audit_rows(&pool, stranger).await.is_empty());
}

#[tokio::test]
async fn anonymising_erases_the_address_and_never_writes_it_back() {
    let (ctx, pool) = common::rbac_setup().await;
    let anon_value = format!("ANONYMISE-{}", ctx.coowner_id);

    laruche::db::user::anonymize_user(
        &pool,
        ctx.coowner_id,
        ctx.building_id,
        &anon_value,
        Some(ctx.manager_id),
    )
    .await
    .expect("anonymize");

    let erased_tokens: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_token WHERE user_id = $1 AND email <> $2")
            .bind(ctx.coowner_id)
            .bind(&anon_value)
            .fetch_one(&pool)
            .await
            .expect("count tokens");
    assert_eq!(
        erased_tokens, 0,
        "the token purge must erase the address too"
    );

    let rows = audit_rows(&pool, ctx.coowner_id).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].operation, "ANONYMIZE");
    let payload = rows[0].new_values.as_ref().expect("new");
    assert_eq!(payload["erased"], true);

    let raw = payload.to_string();
    assert!(!raw.contains('@'), "no address may survive in the probe");
    assert!(
        !raw.contains(&ctx.coowner_email),
        "the erased address must not be written into the audit row"
    );
}

#[tokio::test]
async fn an_anonymised_account_cannot_be_reactivated() {
    let (ctx, pool) = common::rbac_setup().await;
    let anon_value = format!("ANONYMISE-{}", ctx.coowner_id);

    laruche::db::user::anonymize_user(
        &pool,
        ctx.coowner_id,
        ctx.building_id,
        &anon_value,
        Some(ctx.manager_id),
    )
    .await
    .expect("anonymize");

    let result = laruche::db::user::reactivate_user(
        &pool,
        ctx.coowner_id,
        ctx.building_id,
        Some(ctx.manager_id),
    )
    .await;

    assert!(
        result.is_err(),
        "an erased account may not get its access back"
    );
    let operations: Vec<String> = audit_rows(&pool, ctx.coowner_id)
        .await
        .into_iter()
        .map(|r| r.operation)
        .collect();
    assert!(
        !operations.contains(&"REACTIVATE".to_string()),
        "no false reactivation may be recorded"
    );
}

#[tokio::test]
async fn archiving_and_reactivating_a_live_account_is_journalled() {
    let (ctx, pool) = common::rbac_setup().await;
    let today = chrono::Utc::now().naive_utc().date();

    laruche::db::user::archive_user(
        &pool,
        ctx.coowner_id,
        ctx.building_id,
        today,
        Some(ctx.manager_id),
    )
    .await
    .expect("archive");
    let reactivated = laruche::db::user::reactivate_user(
        &pool,
        ctx.coowner_id,
        ctx.building_id,
        Some(ctx.manager_id),
    )
    .await
    .expect("reactivate");
    assert!(reactivated);

    let operations: Vec<String> = audit_rows(&pool, ctx.coowner_id)
        .await
        .into_iter()
        .map(|r| r.operation)
        .collect();
    assert_eq!(operations, vec!["DEACTIVATE", "REACTIVATE"]);
}
