// Integration tests — EP-004-S11: arrears recovery.
// Debtor list (derived), formal notices (append-only, audited), déchéance du
// terme flag (J+30, derived), link to a debt_recovery proceeding.
// Requires a PostgreSQL test database (DATABASE_URL) + S3-compatible storage.
// Run with: cargo test --test arrears_test

mod common;

use axum::http::StatusCode;
use serde_json::{Value, json};
use uuid::Uuid;

struct Ctx {
    pool: sqlx::PgPool,
    building_id: Uuid,
    debtor_unit_id: Uuid,
    future_only_unit_id: Uuid,
    manager_jwt: String,
    board_jwt: String,
    coowner_jwt: String,
}

async fn setup() -> Ctx {
    let (cfg, pool) = common::test_db().await;

    let building_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO building (id, name, address_line1, postal_code, city, shares_total) \
         VALUES ($1, 'ArrearsTestBuilding', '1 rue AR', '75001', 'Paris', 1000)",
    )
    .bind(building_id)
    .execute(&pool)
    .await
    .expect("building");

    let manager_id = insert_user(&pool, &cfg, building_id, "manager").await;
    let board_id = insert_user(&pool, &cfg, building_id, "board_member").await;
    let coowner_id = insert_user(&pool, &cfg, building_id, "co_owner").await;

    let mk_jwt = |user_id: Uuid, role: &str| {
        let role = match role {
            "manager" => laruche::domain::Role::Manager,
            "board_member" => laruche::domain::Role::BoardMember,
            _ => laruche::domain::Role::CoOwner,
        };
        laruche::auth::jwt::generate_access_token(
            user_id,
            building_id,
            vec![role],
            &cfg.auth.jwt_secret,
            cfg.auth.access_token_ttl_secs,
        )
        .expect("token")
    };

    let debtor_unit_id = insert_unit(&pool, building_id, "A1").await;
    let clean_unit_id = insert_unit(&pool, building_id, "A2").await;
    let future_only_unit_id = insert_unit(&pool, building_id, "A3").await;

    let budget_id: Uuid = sqlx::query_scalar(
        "INSERT INTO budget (building_id, fiscal_year, status) \
         VALUES ($1, 2026, 'approved') RETURNING id",
    )
    .bind(building_id)
    .fetch_one(&pool)
    .await
    .expect("budget");

    // Debtor unit: one past unpaid levy (100) + one future unpaid levy (50).
    insert_levy(
        &pool,
        budget_id,
        debtor_unit_id,
        "2026-03-31",
        "100.00",
        false,
    )
    .await;
    insert_levy(
        &pool,
        budget_id,
        debtor_unit_id,
        "2099-03-31",
        "50.00",
        false,
    )
    .await;
    // Clean unit: past levy fully paid.
    insert_levy(
        &pool,
        budget_id,
        clean_unit_id,
        "2026-03-31",
        "100.00",
        true,
    )
    .await;
    // Future-only unit: nothing due yet.
    insert_levy(
        &pool,
        budget_id,
        future_only_unit_id,
        "2099-03-31",
        "50.00",
        false,
    )
    .await;

    Ctx {
        pool,
        building_id,
        debtor_unit_id,
        future_only_unit_id,
        manager_jwt: mk_jwt(manager_id, "manager"),
        board_jwt: mk_jwt(board_id, "board_member"),
        coowner_jwt: mk_jwt(coowner_id, "co_owner"),
    }
}

async fn insert_user(
    pool: &sqlx::PgPool,
    cfg: &laruche::config::AppConfig,
    building_id: Uuid,
    role: &str,
) -> Uuid {
    let user_id = Uuid::new_v4();
    let email = format!("ar-{role}-{}@test.local", Uuid::new_v4());
    let password_hash =
        laruche::auth::password::hash_password("MotDePasse123!", &cfg.auth).expect("hash");
    sqlx::query(
        "INSERT INTO user_account (id, email, last_name, first_name, password_hash) \
         VALUES ($1, $2, 'AR', 'User', $3)",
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
    .bind(role)
    .execute(pool)
    .await
    .expect("role");
    user_id
}

async fn insert_unit(pool: &sqlx::PgPool, building_id: Uuid, number: &str) -> Uuid {
    let unit_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO unit (id, building_id, unit_number, unit_type) \
         VALUES ($1, $2, $3, 'apartment')",
    )
    .bind(unit_id)
    .bind(building_id)
    .bind(number)
    .execute(pool)
    .await
    .expect("unit");
    unit_id
}

async fn insert_levy(
    pool: &sqlx::PgPool,
    budget_id: Uuid,
    unit_id: Uuid,
    due_date: &str,
    amount: &str,
    paid: bool,
) {
    let levy_id: Uuid = sqlx::query_scalar(
        "INSERT INTO levy_call (budget_id, call_label, due_date, charge_amount, status, issued_at) \
         VALUES ($1, 'Appel test', $2, $3, 'issued', NOW()) RETURNING id",
    )
    .bind(budget_id)
    .bind(due_date)
    .bind(amount)
    .fetch_one(pool)
    .await
    .expect("levy_call");

    let status = if paid { "paid" } else { "issued" };
    sqlx::query(
        "INSERT INTO levy_call_unit (levy_call_id, unit_id, amount, status, paid_at) \
         VALUES ($1, $2, $3, $4::text::levy_status, CASE WHEN $4 = 'paid' THEN NOW() END)",
    )
    .bind(levy_id)
    .bind(unit_id)
    .bind(amount)
    .bind(status)
    .execute(pool)
    .await
    .expect("levy_call_unit");
}

#[tokio::test]
async fn arrears_requires_auth_and_roles() {
    let server = common::test_server().await;
    let resp = server.get("/api/v1/arrears").await;
    assert_eq!(resp.status_code(), StatusCode::UNAUTHORIZED);

    let ctx = setup().await;
    let forbidden = server
        .get("/api/v1/arrears")
        .add_header("Authorization", format!("Bearer {}", ctx.coowner_jwt))
        .await;
    assert_eq!(forbidden.status_code(), StatusCode::FORBIDDEN);

    let ok = server
        .get("/api/v1/arrears")
        .add_header("Authorization", format!("Bearer {}", ctx.board_jwt))
        .await;
    assert_eq!(ok.status_code(), StatusCode::OK);
    let body: Value = ok.json();
    let units = body.as_array().expect("array");
    assert_eq!(units.len(), 1, "only the unit with an overdue unpaid levy");
    assert_eq!(units[0]["unit_id"], ctx.debtor_unit_id.to_string());
    assert_eq!(units[0]["outstanding_due"], json!("100.00"));
    assert_eq!(units[0]["acceleration_triggered"], json!(false));
}

#[tokio::test]
async fn manager_records_formal_notice_with_audit() {
    let ctx = setup().await;
    let server = common::test_server().await;

    let created = server
        .post(&format!(
            "/api/v1/units/{}/formal-notices",
            ctx.debtor_unit_id
        ))
        .add_header("Authorization", format!("Bearer {}", ctx.manager_jwt))
        .json(&json!({
            "sent_at": chrono::Utc::now().date_naive().to_string(),
            "amount": "100.00",
            "method": "registered_mail",
            "note": "Mise en demeure recommandée"
        }))
        .await;
    assert_eq!(created.status_code(), StatusCode::CREATED);
    let body: Value = created.json();
    let notice_id = body["id"].as_str().expect("id").to_string();
    assert_eq!(body["method"], "registered_mail");

    // Audit row written in the same transaction.
    let audited: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_log \
         WHERE entity_type = 'formal_notice' AND entity_id = $1 AND operation = 'CREATE'",
    )
    .bind(notice_id.parse::<Uuid>().unwrap())
    .fetch_one(&ctx.pool)
    .await
    .expect("audit count");
    assert_eq!(audited, 1);

    // History endpoint returns it.
    let history = server
        .get(&format!(
            "/api/v1/units/{}/formal-notices",
            ctx.debtor_unit_id
        ))
        .add_header("Authorization", format!("Bearer {}", ctx.board_jwt))
        .await;
    let arr: Value = history.json();
    assert_eq!(arr.as_array().expect("array").len(), 1);
}

#[tokio::test]
async fn notice_without_overdue_debt_or_in_future_is_refused() {
    let ctx = setup().await;
    let server = common::test_server().await;

    // Unit with nothing due yet: no outstanding amount.
    let no_debt = server
        .post(&format!(
            "/api/v1/units/{}/formal-notices",
            ctx.future_only_unit_id
        ))
        .add_header("Authorization", format!("Bearer {}", ctx.manager_jwt))
        .json(&json!({
            "sent_at": chrono::Utc::now().date_naive().to_string(),
            "amount": "50.00",
            "method": "registered_mail"
        }))
        .await;
    assert_eq!(no_debt.status_code(), StatusCode::BAD_REQUEST);
    assert!(
        no_debt.json::<Value>()["message"]
            .as_str()
            .unwrap()
            .contains("errors.arrears.no_outstanding_amount")
    );

    // Claimed amount larger than debt + accelerable provisions.
    let too_much = server
        .post(&format!(
            "/api/v1/units/{}/formal-notices",
            ctx.debtor_unit_id
        ))
        .add_header("Authorization", format!("Bearer {}", ctx.manager_jwt))
        .json(&json!({
            "sent_at": chrono::Utc::now().date_naive().to_string(),
            "amount": "1000.00",
            "method": "registered_mail"
        }))
        .await;
    assert_eq!(too_much.status_code(), StatusCode::BAD_REQUEST);
    assert!(
        too_much.json::<Value>()["message"]
            .as_str()
            .unwrap()
            .contains("errors.arrears.amount_exceeds_debt")
    );

    // Sent date in the future.
    let future = server
        .post(&format!(
            "/api/v1/units/{}/formal-notices",
            ctx.debtor_unit_id
        ))
        .add_header("Authorization", format!("Bearer {}", ctx.manager_jwt))
        .json(&json!({
            "sent_at": "2099-01-01",
            "amount": "100.00",
            "method": "registered_mail"
        }))
        .await;
    assert_eq!(future.status_code(), StatusCode::BAD_REQUEST);

    // Non-manager cannot record a notice.
    let forbidden = server
        .post(&format!(
            "/api/v1/units/{}/formal-notices",
            ctx.debtor_unit_id
        ))
        .add_header("Authorization", format!("Bearer {}", ctx.board_jwt))
        .json(&json!({
            "sent_at": chrono::Utc::now().date_naive().to_string(),
            "amount": "100.00",
            "method": "registered_mail"
        }))
        .await;
    assert_eq!(forbidden.status_code(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn acceleration_flag_at_j30_and_falls_back_when_paid() {
    let ctx = setup().await;
    let server = common::test_server().await;

    // Formal notice sent 40 days ago, debt still unpaid → déchéance du terme.
    sqlx::query(
        "INSERT INTO formal_notice (building_id, unit_id, sent_at, amount, method, created_by) \
         VALUES ($1, $2, CURRENT_DATE - 40, 100.00, 'registered_mail', \
                 (SELECT user_id FROM user_building WHERE building_id = $1 LIMIT 1))",
    )
    .bind(ctx.building_id)
    .bind(ctx.debtor_unit_id)
    .execute(&ctx.pool)
    .await
    .expect("old notice");

    let listed = server
        .get("/api/v1/arrears")
        .add_header("Authorization", format!("Bearer {}", ctx.manager_jwt))
        .await;
    let body: Value = listed.json();
    let unit = &body[0];
    assert_eq!(unit["unit_id"], ctx.debtor_unit_id.to_string());
    assert_eq!(unit["acceleration_triggered"], json!(true));
    // Everything (past + future provisions) is now exigible: 100 + 50.
    assert_eq!(unit["accelerated_total"], json!("150.00"));

    // The debt is settled → derived flag falls back, unit leaves the list.
    sqlx::query("UPDATE levy_call_unit SET status = 'paid', paid_at = NOW() WHERE unit_id = $1")
        .bind(ctx.debtor_unit_id)
        .execute(&ctx.pool)
        .await
        .expect("pay");
    let settled = server
        .get("/api/v1/arrears")
        .add_header("Authorization", format!("Bearer {}", ctx.manager_jwt))
        .await;
    let after: Value = settled.json();
    assert_eq!(after.as_array().expect("array").len(), 0);
}

#[tokio::test]
async fn notice_can_be_linked_to_a_debt_recovery_proceeding() {
    let ctx = setup().await;
    let server = common::test_server().await;

    let created = server
        .post(&format!(
            "/api/v1/units/{}/formal-notices",
            ctx.debtor_unit_id
        ))
        .add_header("Authorization", format!("Bearer {}", ctx.manager_jwt))
        .json(&json!({
            "sent_at": chrono::Utc::now().date_naive().to_string(),
            "amount": "100.00",
            "method": "registered_mail"
        }))
        .await;
    let notice_id = created.json::<Value>()["id"].as_str().unwrap().to_string();

    let proceeding = server
        .post("/api/v1/judicial-proceedings")
        .add_header("Authorization", format!("Bearer {}", ctx.manager_jwt))
        .json(&json!({
            "proceeding_type": "debt_recovery",
            "subject": "Recouvrement charges lot A1",
            "claimant": "Syndicat des copropriétaires",
            "defendant": "M. Debtor",
            "opened_at": chrono::Utc::now().date_naive().to_string()
        }))
        .await;
    assert_eq!(proceeding.status_code(), StatusCode::CREATED);
    let proceeding_id = proceeding.json::<Value>()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let linked = server
        .post(&format!(
            "/api/v1/formal-notices/{notice_id}/link-proceeding"
        ))
        .add_header("Authorization", format!("Bearer {}", ctx.manager_jwt))
        .json(&json!({ "proceeding_id": proceeding_id }))
        .await;
    assert_eq!(linked.status_code(), StatusCode::OK);
    let body: Value = linked.json();
    assert_eq!(body["proceeding_id"], json!(proceeding_id));

    // A proceeding from another building cannot be linked.
    let other_building = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO building (id, name, address_line1, postal_code, city, shares_total) \
         VALUES ($1, 'Other', '2 rue B', '75002', 'Paris', 1000)",
    )
    .bind(other_building)
    .execute(&ctx.pool)
    .await
    .expect("other building");
    let other_proceeding: Uuid = sqlx::query_scalar(
        "INSERT INTO judicial_proceeding \
              (building_id, proceeding_type, subject, claimant, defendant, opened_at, created_by) \
         VALUES ($1, 'debt_recovery', 'Autre', 'X', 'Y', CURRENT_DATE, \
                 (SELECT user_id FROM user_building WHERE building_id = $1 LIMIT 1)) \
         RETURNING id",
    )
    .bind(other_building)
    .fetch_one(&ctx.pool)
    .await
    .expect("other proceeding");

    let bad_link = server
        .post(&format!(
            "/api/v1/formal-notices/{notice_id}/link-proceeding"
        ))
        .add_header("Authorization", format!("Bearer {}", ctx.manager_jwt))
        .json(&json!({ "proceeding_id": other_proceeding.to_string() }))
        .await;
    assert_eq!(bad_link.status_code(), StatusCode::NOT_FOUND);

    // A proceeding of another type in the same building cannot be linked.
    let wrong_type_proceeding: Uuid = sqlx::query_scalar(
        "INSERT INTO judicial_proceeding \
              (building_id, proceeding_type, subject, claimant, defendant, opened_at, created_by) \
         VALUES ($1, 'works_dispute', 'Litige', 'X', 'Y', CURRENT_DATE, \
                 (SELECT user_id FROM user_building WHERE building_id = $1 LIMIT 1)) \
         RETURNING id",
    )
    .bind(ctx.building_id)
    .fetch_one(&ctx.pool)
    .await
    .expect("wrong-type proceeding");

    let wrong_type_link = server
        .post(&format!(
            "/api/v1/formal-notices/{notice_id}/link-proceeding"
        ))
        .add_header("Authorization", format!("Bearer {}", ctx.manager_jwt))
        .json(&json!({ "proceeding_id": wrong_type_proceeding.to_string() }))
        .await;
    assert_eq!(wrong_type_link.status_code(), StatusCode::NOT_FOUND);
    assert!(
        wrong_type_link.json::<Value>()["message"]
            .as_str()
            .unwrap()
            .contains("errors.arrears.proceeding_not_found")
    );
}
