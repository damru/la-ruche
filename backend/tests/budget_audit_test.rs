mod common;

use axum::http::StatusCode;
use laruche::domain::Role;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(sqlx::FromRow)]
struct AuditRow {
    entity_type: String,
    operation: String,
    old_values: Option<Value>,
    new_values: Option<Value>,
}

async fn audit_rows(pool: &sqlx::PgPool, entity_id: Uuid) -> Vec<AuditRow> {
    sqlx::query_as::<_, AuditRow>(
        "SELECT entity_type, operation, old_values, new_values
         FROM audit_log WHERE entity_id = $1 ORDER BY changed_at, id",
    )
    .bind(entity_id)
    .fetch_all(pool)
    .await
    .expect("audit_log")
}

struct Fixture {
    building_id: Uuid,
    manager_id: Uuid,
    budget_id: Uuid,
    fiscal_year: i32,
    meeting_id: Uuid,
    key_id_1: Uuid,
    #[allow(dead_code)]
    key_id_2: Uuid,
}

/// Creates a building, a manager, a closed AG, and a budget in the requested
/// status holding two active lines.
async fn setup_budget(pool: &sqlx::PgPool, status: &str) -> Fixture {
    let building_id = Uuid::new_v4();
    let manager_id = Uuid::new_v4();
    let budget_id = Uuid::new_v4();
    let meeting_id = Uuid::new_v4();
    let key_id_1 = Uuid::new_v4();
    let key_id_2 = Uuid::new_v4();
    let fiscal_year = 2025;

    sqlx::query(
        "INSERT INTO building (id, name, address_line1, postal_code, city, shares_total)
         VALUES ($1, 'TestBuilding', '1 rue Test', '75001', 'Paris', 1000)",
    )
    .bind(building_id)
    .execute(pool)
    .await
    .expect("building");

    let password_hash =
        laruche::auth::password::hash_password("TestPass123!", &common::test_config().await.auth)
            .expect("hash");
    sqlx::query(
        "INSERT INTO user_account (id, email, last_name, first_name, password_hash)
         VALUES ($1, $2, 'Test', 'Manager', $3)",
    )
    .bind(manager_id)
    .bind(format!("mgr-{}@test.local", Uuid::new_v4()))
    .bind(&password_hash)
    .execute(pool)
    .await
    .expect("user");

    sqlx::query(
        "INSERT INTO user_building (user_id, building_id, roles)
         VALUES ($1, $2, ARRAY[$3]::user_role[])",
    )
    .bind(manager_id)
    .bind(building_id)
    .bind(Role::Manager.to_string())
    .execute(pool)
    .await
    .expect("user_building");

    sqlx::query(
        "INSERT INTO general_meeting (id, building_id, meeting_type, status, meeting_date, created_by)
         VALUES ($1, $2, 'annual', 'closed', NOW(), $3)",
    )
    .bind(meeting_id)
    .bind(building_id)
    .bind(manager_id)
    .execute(pool)
    .await
    .expect("meeting");

    // `approval_meeting_id` is only set once the budget is approved.
    let approval_meeting_id = if status == "approved" {
        Some(meeting_id)
    } else {
        None
    };
    sqlx::query(
        "INSERT INTO budget (id, building_id, fiscal_year, status, approval_meeting_id)
         VALUES ($1, $2, $3, $4::budget_status, $5)",
    )
    .bind(budget_id)
    .bind(building_id)
    .bind(fiscal_year)
    .bind(status)
    .bind(approval_meeting_id)
    .execute(pool)
    .await
    .expect("budget");

    for (key_id, name) in [(key_id_1, "Test Key 1"), (key_id_2, "Test Key 2")] {
        sqlx::query(
            "INSERT INTO allocation_key (id, building_id, name, key_type)
             VALUES ($1, $2, $3, 'special')",
        )
        .bind(key_id)
        .bind(building_id)
        .bind(name)
        .execute(pool)
        .await
        .expect("allocation_key");
    }

    // Two lines of the same kind: the case that used to break the line copy.
    for (key_id, label, amount) in [(key_id_1, "Charge 1", 50000), (key_id_2, "Charge 2", 30000)] {
        sqlx::query(
            "INSERT INTO budget_line (budget_id, label, key_id, budgeted_amount, account_code)
             VALUES ($1, $2, $3, $4, '602')",
        )
        .bind(budget_id)
        .bind(label)
        .bind(key_id)
        .bind(sqlx::types::Decimal::from(amount))
        .execute(pool)
        .await
        .expect("budget_line");
    }

    Fixture {
        building_id,
        manager_id,
        budget_id,
        fiscal_year,
        meeting_id,
        key_id_1,
        key_id_2,
    }
}

fn token_for(user_id: Uuid, building_id: Uuid, cfg: &laruche::config::AppConfig) -> String {
    laruche::auth::jwt::generate_access_token(
        user_id,
        building_id,
        vec![Role::Manager],
        &cfg.auth.jwt_secret,
        cfg.auth.access_token_ttl_secs,
    )
    .expect("token")
}

#[tokio::test]
async fn approving_a_budget_writes_the_approved_transition_to_audit_log() {
    let (cfg, pool) = common::test_db().await;
    let f = setup_budget(&pool, "draft").await;
    let token = token_for(f.manager_id, f.building_id, &cfg);
    let server = common::test_server_with_pool(cfg, pool.clone()).await;

    let resp = server
        .post(&format!("/api/v1/budgets/{}/approve", f.budget_id))
        .add_header("Authorization", format!("Bearer {token}"))
        .json(&json!({ "approval_meeting_id": f.meeting_id }))
        .await;
    assert_eq!(resp.status_code(), StatusCode::OK);

    let rows = audit_rows(&pool, f.budget_id).await;
    assert_eq!(rows.len(), 1, "approval writes exactly one audit row");
    assert_eq!(rows[0].entity_type, "budget");
    assert_eq!(rows[0].operation, "UPDATE");
    let old = rows[0].old_values.as_ref().expect("old_values");
    assert_eq!(old["status"], "draft");
    let new = rows[0].new_values.as_ref().expect("new_values");
    assert_eq!(new["status"], "approved");
    assert_eq!(
        new["approval_meeting_id"].as_str().unwrap(),
        f.meeting_id.to_string()
    );
}

#[tokio::test]
async fn approving_a_rectificatif_writes_create_close_and_line_dating_to_audit_log() {
    let (cfg, pool) = common::test_db().await;
    let f = setup_budget(&pool, "approved").await;
    let token = token_for(f.manager_id, f.building_id, &cfg);
    let server = common::test_server_with_pool(cfg, pool.clone()).await;
    let auth = format!("Bearer {token}");

    let rect: Value = server
        .post(&format!("/api/v1/budgets/{}/rectificatif", f.budget_id))
        .add_header("Authorization", &auth)
        .await
        .json();
    let rect_id: Uuid = rect["id"].as_str().unwrap().parse().unwrap();

    let created = audit_rows(&pool, rect_id).await;
    assert_eq!(created.len(), 1);
    assert_eq!(created[0].entity_type, "budget");
    assert_eq!(created[0].operation, "CREATE");
    assert!(created[0].old_values.is_none());
    let new = created[0].new_values.as_ref().expect("new_values");
    assert_eq!(new["status"], "draft");
    assert_eq!(
        new["parent_budget_id"].as_str().unwrap(),
        f.budget_id.to_string()
    );
    assert_eq!(new["fiscal_year"].as_i64().unwrap(), f.fiscal_year as i64);
    assert_eq!(new["rectificatif_version"].as_i64().unwrap(), 1);

    let approved = server
        .post(&format!("/api/v1/budgets/{rect_id}/approve"))
        .add_header("Authorization", &auth)
        .json(&json!({ "approval_meeting_id": f.meeting_id }))
        .await;
    assert_eq!(approved.status_code(), StatusCode::OK);

    // The amended (parent) budget is closed.
    let close = audit_rows(&pool, f.budget_id).await;
    assert_eq!(close.len(), 1);
    assert_eq!(close[0].entity_type, "budget");
    assert_eq!(close[0].operation, "UPDATE");
    assert_eq!(close[0].old_values.as_ref().unwrap()["status"], "approved");
    assert_eq!(close[0].new_values.as_ref().unwrap()["status"], "closed");

    // The amended budget's active lines are dated out, one audit row each.
    let line_ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM budget_line WHERE budget_id = $1 ORDER BY label")
            .bind(f.budget_id)
            .fetch_all(&pool)
            .await
            .expect("lines");
    assert_eq!(line_ids.len(), 2);
    for line_id in line_ids {
        let rows = audit_rows(&pool, line_id).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].entity_type, "budget_line");
        assert_eq!(rows[0].operation, "UPDATE");
        assert!(rows[0].old_values.as_ref().unwrap()["valid_to"].is_null());
        assert_eq!(
            rows[0].new_values.as_ref().unwrap()["valid_to"],
            "CURRENT_DATE"
        );
    }

    // The rectificatif itself is now approved, on top of its CREATE.
    let target = audit_rows(&pool, rect_id).await;
    assert_eq!(target.len(), 2, "CREATE then the approval UPDATE");
    let approval = target
        .iter()
        .find(|r| r.operation == "UPDATE")
        .expect("approval update");
    assert_eq!(approval.entity_type, "budget");
    assert_eq!(approval.new_values.as_ref().unwrap()["status"], "approved");
}

#[tokio::test]
async fn line_update_and_delete_write_field_scoped_diffs_to_audit_log() {
    let (cfg, pool) = common::test_db().await;
    let f = setup_budget(&pool, "draft").await;
    let token = token_for(f.manager_id, f.building_id, &cfg);
    let server = common::test_server_with_pool(cfg, pool.clone()).await;
    let auth = format!("Bearer {token}");

    let (update_id, version): (Uuid, i32) = sqlx::query_as(
        "SELECT id, version FROM budget_line WHERE budget_id = $1 AND label = 'Charge 1'",
    )
    .bind(f.budget_id)
    .fetch_one(&pool)
    .await
    .expect("line");

    let (delete_id,): (Uuid,) =
        sqlx::query_as("SELECT id FROM budget_line WHERE budget_id = $1 AND label = 'Charge 2'")
            .bind(f.budget_id)
            .fetch_one(&pool)
            .await
            .expect("line");

    let updated = laruche::db::budget::update_line(
        &pool,
        update_id,
        f.budget_id,
        f.building_id,
        "Charge 1 modifiée",
        f.key_id_2,
        "12345.00".parse().expect("decimal"),
        None,
        version,
        f.manager_id,
    )
    .await;
    assert!(updated.is_ok(), "line update failed: {:?}", updated.err());

    let rows = audit_rows(&pool, update_id).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].entity_type, "budget_line");
    assert_eq!(rows[0].operation, "UPDATE");
    let old = rows[0].old_values.as_ref().unwrap();
    let new = rows[0].new_values.as_ref().unwrap();
    assert_eq!(old["label"], "Charge 1");
    assert_eq!(new["label"], "Charge 1 modifiée");
    assert_eq!(old["key_id"].as_str().unwrap(), f.key_id_1.to_string());
    assert_eq!(new["key_id"].as_str().unwrap(), f.key_id_2.to_string());
    assert_eq!(old["budgeted_amount"], "50000.00");
    assert_eq!(new["budgeted_amount"], "12345.00");
    assert_eq!(old["account_code"], "602");
    assert!(new["account_code"].is_null(), "the code is cleared");

    let deleted = server
        .delete(&format!(
            "/api/v1/budgets/{}/lines/{}",
            f.budget_id, delete_id
        ))
        .add_header("Authorization", &auth)
        .await;
    assert_eq!(deleted.status_code(), StatusCode::NO_CONTENT);

    let rows = audit_rows(&pool, delete_id).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].entity_type, "budget_line");
    assert_eq!(rows[0].operation, "DELETE");
    assert!(rows[0].new_values.is_none());
    let old = rows[0].old_values.as_ref().unwrap();
    assert_eq!(old["label"], "Charge 2");
    assert_eq!(old["key_id"].as_str().unwrap(), f.key_id_2.to_string());
    assert_eq!(old["budgeted_amount"], "30000.00");
    assert_eq!(old["account_code"], "602");
}

#[tokio::test]
async fn creating_a_budget_writes_the_create_row() {
    let (cfg, pool) = common::test_db().await;
    let f = setup_budget(&pool, "draft").await;
    let token = token_for(f.manager_id, f.building_id, &cfg);
    let server = common::test_server_with_pool(cfg, pool.clone()).await;

    let fiscal_year = f.fiscal_year + 1;
    let resp = server
        .post("/api/v1/budgets")
        .add_header("Authorization", format!("Bearer {token}"))
        .json(&json!({ "fiscal_year": fiscal_year }))
        .await;
    assert_eq!(resp.status_code(), StatusCode::CREATED);
    let created: Value = resp.json();
    let id: Uuid = created["id"].as_str().expect("id").parse().expect("uuid");

    let rows = audit_rows(&pool, id).await;
    assert_eq!(rows.len(), 1, "creation writes exactly one audit row");
    assert_eq!(rows[0].entity_type, "budget");
    assert_eq!(rows[0].operation, "CREATE");
    assert!(rows[0].old_values.is_none());
    let new = rows[0].new_values.as_ref().expect("new_values");
    assert_eq!(new["status"], "draft");
    assert_eq!(new["fiscal_year"], fiscal_year);
}

#[tokio::test]
async fn closing_a_budget_writes_the_closed_transition() {
    let (_cfg, pool) = common::test_db().await;
    let f = setup_budget(&pool, "approved").await;

    let closed = laruche::db::budget::close(&pool, f.budget_id, f.building_id, Some(f.manager_id))
        .await
        .expect("close");
    assert!(closed, "an approved budget can be closed");

    let rows = audit_rows(&pool, f.budget_id).await;
    assert_eq!(rows.len(), 1, "closing writes exactly one audit row");
    assert_eq!(rows[0].entity_type, "budget");
    assert_eq!(rows[0].operation, "UPDATE");
    let old = rows[0].old_values.as_ref().expect("old_values");
    assert_eq!(old["status"], "approved");
    let new = rows[0].new_values.as_ref().expect("new_values");
    assert_eq!(new["status"], "closed");

    let again = laruche::db::budget::close(&pool, f.budget_id, f.building_id, Some(f.manager_id))
        .await
        .expect("close again");
    assert!(!again, "an already closed budget is not closed twice");
    assert_eq!(audit_rows(&pool, f.budget_id).await.len(), 1);
}

#[tokio::test]
async fn line_creation_writes_the_create_row() {
    let (_cfg, pool) = common::test_db().await;
    let f = setup_budget(&pool, "draft").await;

    let line = laruche::db::budget::create_line(
        &pool,
        f.building_id,
        f.budget_id,
        "Charge nouvelle",
        f.key_id_1,
        "1000.00".parse().expect("decimal"),
        Some("602"),
        Some(f.manager_id),
    )
    .await
    .expect("create_line");

    let rows = audit_rows(&pool, line.id).await;
    assert_eq!(rows.len(), 1, "a new line writes exactly one audit row");
    assert_eq!(rows[0].entity_type, "budget_line");
    assert_eq!(rows[0].operation, "CREATE");
    assert!(rows[0].old_values.is_none());
    let new = rows[0].new_values.as_ref().expect("new_values");
    assert_eq!(new["label"], "Charge nouvelle");
    assert_eq!(new["budgeted_amount"], "1000.00");
    assert_eq!(new["budget_id"], f.budget_id.to_string());
}

#[tokio::test]
async fn raising_the_works_fund_rate_records_both_rates() {
    let (_cfg, pool) = common::test_db().await;
    let f = setup_budget(&pool, "draft").await;
    let fund = laruche::db::budget::get_or_create_works_fund(&pool, f.building_id, f.fiscal_year)
        .await
        .expect("works fund");

    let updated = laruche::db::budget::update_works_fund_rate(
        &pool,
        f.building_id,
        f.fiscal_year,
        "7.50".parse().expect("decimal"),
        Some(f.manager_id),
    )
    .await
    .expect("update_works_fund_rate")
    .expect("existing fund");

    let rows = audit_rows(&pool, updated.id).await;
    assert_eq!(rows.len(), 1, "a rate change writes exactly one audit row");
    assert_eq!(rows[0].entity_type, "works_fund");
    assert_eq!(rows[0].operation, "UPDATE");
    let old = rows[0].old_values.as_ref().expect("old_values");
    let new = rows[0].new_values.as_ref().expect("new_values");
    assert_eq!(
        old["contribution_rate_pct"],
        fund.contribution_rate_pct.to_string()
    );
    assert_eq!(new["contribution_rate_pct"], "7.50");
}
