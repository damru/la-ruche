mod common;

use axum::http::StatusCode;
use laruche::domain::Role;
use serde_json::{Value, json};
use sqlx::types::{Decimal, chrono};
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
    board_id: Uuid,
    coowner_id: Uuid,
    budget_id: Uuid,
    unit_a: Uuid,
    unit_b: Uuid,
}

/// Immeuble, trois utilisateurs (syndic, conseil, copropriÃ©taire), budget
/// approuvÃ© Ã  deux lignes (codÃ©e + non codÃ©e), et un appel de fonds Ã©mis :
/// charge non payÃ©e sur A, charge payÃ©e sur B, deux cotisations fonds
/// travaux payÃ©es.
async fn setup(pool: &sqlx::PgPool) -> Fixture {
    let building_id = Uuid::new_v4();
    let budget_id = Uuid::new_v4();
    let key_id = Uuid::new_v4();
    let unit_a = Uuid::new_v4();
    let unit_b = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO building (id, name, address_line1, postal_code, city, shares_total)
         VALUES ($1, 'AnnexBuilding', '1 rue Test', '75001', 'Paris', 1000)",
    )
    .bind(building_id)
    .execute(pool)
    .await
    .expect("building");

    let cfg = common::test_config().await;
    let manager_id = common::rbac_insert_user(pool, &cfg, building_id, Role::Manager).await;
    let board_id = common::rbac_insert_user(pool, &cfg, building_id, Role::BoardMember).await;
    let coowner_id = common::rbac_insert_user(pool, &cfg, building_id, Role::CoOwner).await;

    sqlx::query(
        "INSERT INTO allocation_key (id, building_id, name, key_type)
         VALUES ($1, $2, 'Annexe Key', 'special')",
    )
    .bind(key_id)
    .bind(building_id)
    .execute(pool)
    .await
    .expect("allocation_key");

    for (unit_id, number) in [(unit_a, "A101"), (unit_b, "B202")] {
        sqlx::query(
            "INSERT INTO unit (id, building_id, unit_number, unit_type)
             VALUES ($1, $2, $3, 'apartment')",
        )
        .bind(unit_id)
        .bind(building_id)
        .bind(number)
        .execute(pool)
        .await
        .expect("unit");
    }

    sqlx::query(
        "INSERT INTO budget (id, building_id, fiscal_year, status)
         VALUES ($1, $2, 2026, 'approved')",
    )
    .bind(budget_id)
    .bind(building_id)
    .execute(pool)
    .await
    .expect("budget");

    let charge_line_id: Uuid = sqlx::query_scalar(
        "INSERT INTO budget_line (budget_id, label, key_id, budgeted_amount, actual_amount, account_code)
         VALUES ($1, 'Entretien', $2, 1000, 800, '602')
         RETURNING id",
    )
    .bind(budget_id)
    .bind(key_id)
    .fetch_one(pool)
    .await
    .expect("budget_line codÃ©e");

    sqlx::query(
        "INSERT INTO budget_line (budget_id, label, key_id, budgeted_amount, account_code)
         VALUES ($1, 'Divers', $2, 500, NULL)",
    )
    .bind(budget_id)
    .bind(key_id)
    .execute(pool)
    .await
    .expect("budget_line non codÃ©e");

    let levy_call_id: Uuid = sqlx::query_scalar(
        "INSERT INTO levy_call (budget_id, call_label, due_date, charge_amount, works_fund_amount, status, issued_at)
         VALUES ($1, '1er trimestre', $2, 300, 100, 'issued', NOW())
         RETURNING id",
    )
    .bind(budget_id)
    .bind(chrono::NaiveDate::from_ymd_opt(2026, 3, 31).expect("date"))
    .fetch_one(pool)
    .await
    .expect("levy_call");

    // Charge : A doit 200 (Ã©mission, non payÃ©e), B a soldÃ© 100.
    async fn insert_charge_row(
        pool: &sqlx::PgPool,
        levy_call_id: Uuid,
        unit_id: Uuid,
        charge_line_id: Uuid,
        key_id: Uuid,
        amount: Decimal,
        paid: bool,
    ) {
        let paid_at: Option<chrono::DateTime<chrono::Utc>> = paid.then(|| chrono::Utc::now());
        sqlx::query(
            "INSERT INTO levy_call_unit
                 (levy_call_id, unit_id, budget_line_id, key_id, amount,
                  shares_snapshot, shares_total_snapshot, status, paid_at)
             VALUES ($1, $2, $3, $4, $5, 500, 1000, $6::levy_status, $7)",
        )
        .bind(levy_call_id)
        .bind(unit_id)
        .bind(charge_line_id)
        .bind(key_id)
        .bind(amount)
        .bind(if paid { "paid" } else { "issued" })
        .bind(paid_at)
        .execute(pool)
        .await
        .expect("levy_call_unit charge");
    }
    insert_charge_row(
        pool,
        levy_call_id,
        unit_a,
        charge_line_id,
        key_id,
        Decimal::new(20000, 2),
        false,
    )
    .await;
    insert_charge_row(
        pool,
        levy_call_id,
        unit_b,
        charge_line_id,
        key_id,
        Decimal::new(10000, 2),
        true,
    )
    .await;

    // Fonds travaux : deux cotisations payÃ©es (budget_line_id NULL).
    for unit_id in [unit_a, unit_b] {
        sqlx::query(
            "INSERT INTO levy_call_unit
                 (levy_call_id, unit_id, budget_line_id, key_id, amount,
                  shares_snapshot, shares_total_snapshot, status, paid_at)
             VALUES ($1, $2, NULL, $3, 50.00, 500, 1000, 'paid', NOW())",
        )
        .bind(levy_call_id)
        .bind(unit_id)
        .bind(key_id)
        .execute(pool)
        .await
        .expect("levy_call_unit fonds travaux");
    }

    Fixture {
        building_id,
        manager_id,
        board_id,
        coowner_id,
        budget_id,
        unit_a,
        unit_b,
    }
}

fn token_for(
    user_id: Uuid,
    building_id: Uuid,
    role: Role,
    cfg: &laruche::config::AppConfig,
) -> String {
    laruche::auth::jwt::generate_access_token(
        user_id,
        building_id,
        vec![role],
        &cfg.auth.jwt_secret,
        cfg.auth.access_token_ttl_secs,
    )
    .expect("token")
}

async fn get_annexes(
    server: &axum_test::TestServer,
    token: &str,
    budget_id: Uuid,
) -> axum_test::TestResponse {
    server
        .get(&format!("/api/v1/budgets/{budget_id}/annexes"))
        .add_header("Authorization", format!("Bearer {token}"))
        .await
}

async fn put_manual_values(
    server: &axum_test::TestServer,
    token: &str,
    budget_id: Uuid,
    values: Value,
) -> axum_test::TestResponse {
    server
        .put(&format!(
            "/api/v1/budgets/{budget_id}/annexes/manual-values"
        ))
        .add_header("Authorization", format!("Bearer {token}"))
        .json(&values)
        .await
}

#[tokio::test]
async fn manager_reads_the_three_annexes_assembled_from_real_data() {
    let (cfg, pool) = common::test_db().await;
    let f = setup(&pool).await;
    let token = token_for(f.manager_id, f.building_id, Role::Manager, &cfg);
    let server = common::test_server_with_pool(cfg, pool).await;

    let resp = get_annexes(&server, &token, f.budget_id).await;
    assert_eq!(resp.status_code(), StatusCode::OK);
    let body: Value = resp.json();

    // Annexe I : crÃ©ances (A seulement, B a payÃ©) et fonds travaux.
    let annex_i = &body["annex_i"];
    assert_eq!(annex_i["fiscal_year"], json!(2026));
    assert_eq!(annex_i["receivables"].as_array().unwrap().len(), 1);
    assert_eq!(
        annex_i["receivables"][0]["unit_id"].as_str().unwrap(),
        f.unit_a.to_string()
    );
    assert_eq!(annex_i["receivables"][0]["unit_number"], json!("A101"));
    assert_eq!(annex_i["receivables"][0]["amount"], json!("200.00"));
    assert_eq!(annex_i["receivables_total"], json!("200.00"));
    assert_eq!(annex_i["works_fund_called"], json!("100.00"));
    assert_eq!(annex_i["works_fund_collected"], json!("100.00"));
    assert!(annex_i["bank_balance_current"].is_null());
    let missing: Vec<&str> = annex_i["manual_values_missing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(
        missing,
        vec![
            "bank_balance_current",
            "bank_balance_works_fund",
            "supplier_debts"
        ]
    );

    // Annexe II : groupement par code comptable + rubrique non codÃ©e.
    let annex_ii = &body["annex_ii"];
    let rows = annex_ii["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "une ligne codÃ©e + une non codÃ©e");
    let uncoded = rows
        .iter()
        .find(|r| r["account_code"].is_null())
        .expect("rubrique non codÃ©e");
    assert_eq!(uncoded["budgeted"], json!("500.00"));
    assert_eq!(uncoded["actual"], json!("0.00"));
    assert_eq!(uncoded["variance"], json!("-500.00"));
    let coded = rows
        .iter()
        .find(|r| r["account_code"] == json!("602"))
        .expect("ligne 602");
    assert_eq!(coded["budgeted"], json!("1000.00"));
    assert_eq!(coded["actual"], json!("800.00"));
    assert_eq!(coded["variance"], json!("-200.00"));
    assert_eq!(annex_ii["total_budgeted"], json!("1500.00"));
    assert_eq!(annex_ii["total_actual"], json!("800.00"));
    assert_eq!(annex_ii["total_variance"], json!("-700.00"));

    // Annexe III : appelÃ©/encaissÃ© du fonds travaux, dÃ©pense manquante signalÃ©e.
    let annex_iii = &body["annex_iii"];
    assert_eq!(annex_iii["called"], json!("100.00"));
    assert_eq!(annex_iii["collected"], json!("100.00"));
    assert!(annex_iii["spent"].is_null());
    assert!(annex_iii["balance"].is_null());
    assert_eq!(
        annex_iii["manual_values_missing"],
        json!(["works_fund_spent"])
    );
}

#[tokio::test]
async fn annexes_access_follows_the_rbac_matrix() {
    let (cfg, pool) = common::test_db().await;
    let f = setup(&pool).await;
    let server = common::test_server_with_pool(cfg.clone(), pool.clone()).await;

    let board_token = token_for(f.board_id, f.building_id, Role::BoardMember, &cfg);
    let resp = get_annexes(&server, &board_token, f.budget_id).await;
    assert_eq!(
        resp.status_code(),
        StatusCode::OK,
        "le conseil syndical lit les annexes"
    );

    let coowner_token = token_for(f.coowner_id, f.building_id, Role::CoOwner, &cfg);
    let resp = get_annexes(&server, &coowner_token, f.budget_id).await;
    assert_eq!(
        resp.status_code(),
        StatusCode::FORBIDDEN,
        "un copropriÃ©taire ne lit pas les annexes"
    );

    let manager_token = token_for(f.manager_id, f.building_id, Role::Manager, &cfg);
    let resp = get_annexes(&server, &manager_token, Uuid::new_v4()).await;
    assert_eq!(
        resp.status_code(),
        StatusCode::NOT_FOUND,
        "budget d'un autre immeuble"
    );
}

#[tokio::test]
async fn putting_manual_values_persists_audits_and_feeds_the_annexes() {
    let (cfg, pool) = common::test_db().await;
    let f = setup(&pool).await;
    let token = token_for(f.manager_id, f.building_id, Role::Manager, &cfg);
    let server = common::test_server_with_pool(cfg, pool.clone()).await;

    let resp = put_manual_values(
        &server,
        &token,
        f.budget_id,
        json!({ "values": { "bank_balance_current": "1500.00", "works_fund_spent": "30.00" } }),
    )
    .await;
    assert_eq!(resp.status_code(), StatusCode::OK);
    let stored: Value = resp.json();
    assert_eq!(stored["bank_balance_current"], json!("1500.00"));
    assert_eq!(stored["works_fund_spent"], json!("30.00"));

    // L'upsert est auditÃ© : diff ciblÃ© annex_manual_values, entitÃ© budget.
    let rows = audit_rows(&pool, f.budget_id).await;
    assert_eq!(rows.len(), 1, "un seul Ã©vÃ©nement d'audit");
    assert_eq!(rows[0].entity_type, "budget");
    assert_eq!(rows[0].operation, "UPDATE");
    let old = rows[0].old_values.as_ref().expect("old_values");
    assert_eq!(old["annex_manual_values"], json!({}));
    let new = rows[0].new_values.as_ref().expect("new_values");
    assert_eq!(
        new["annex_manual_values"],
        json!({ "bank_balance_current": "1500.00", "works_fund_spent": "30.00" })
    );

    // Les valeurs saisies remontent dans les annexes.
    let body: Value = get_annexes(&server, &token, f.budget_id).await.json();
    assert_eq!(body["annex_i"]["bank_balance_current"], json!("1500.00"));
    assert_eq!(body["annex_iii"]["spent"], json!("30.00"));
    assert_eq!(body["annex_iii"]["balance"], json!("70.00"));
    assert_eq!(
        body["annex_i"]["manual_values_missing"],
        json!(["bank_balance_works_fund", "supplier_debts"])
    );

    // Un second upsert ne conserve dans old que les clÃ©s touchÃ©es.
    let resp = put_manual_values(
        &server,
        &token,
        f.budget_id,
        json!({ "values": { "bank_balance_current": "1200.00" } }),
    )
    .await;
    assert_eq!(resp.status_code(), StatusCode::OK);
    let rows = audit_rows(&pool, f.budget_id).await;
    let old = rows[1].old_values.as_ref().expect("old_values");
    assert_eq!(
        old["annex_manual_values"],
        json!({ "bank_balance_current": "1500.00" })
    );
}

#[tokio::test]
async fn manual_value_input_is_validated() {
    let (cfg, pool) = common::test_db().await;
    let f = setup(&pool).await;
    let server = common::test_server_with_pool(cfg.clone(), pool.clone()).await;
    let token = token_for(f.manager_id, f.building_id, Role::Manager, &cfg);

    // ClÃ© inconnue : rejetÃ©e sans rien Ã©crire.
    let resp = put_manual_values(
        &server,
        &token,
        f.budget_id,
        json!({ "values": { "nope": "1.00" } }),
    )
    .await;
    assert_eq!(resp.status_code(), StatusCode::BAD_REQUEST);
    assert_eq!(
        resp.json::<Value>()["message"],
        json!("errors.annexes.unknown_key")
    );
    assert!(
        audit_rows(&pool, f.budget_id).await.is_empty(),
        "aucun audit sur rejet"
    );

    // DÃ©pense fonds travaux nÃ©gative : refusÃ©e.
    let resp = put_manual_values(
        &server,
        &token,
        f.budget_id,
        json!({ "values": { "works_fund_spent": "-10.00" } }),
    )
    .await;
    assert_eq!(resp.status_code(), StatusCode::BAD_REQUEST);
    assert_eq!(
        resp.json::<Value>()["message"],
        json!("errors.annexes.negative_amount")
    );

    // Solde bancaire nÃ©gatif (dÃ©couvert) : autorisÃ©.
    let resp = put_manual_values(
        &server,
        &token,
        f.budget_id,
        json!({ "values": { "bank_balance_current": "-150.00" } }),
    )
    .await;
    assert_eq!(resp.status_code(), StatusCode::OK);

    // Le conseil syndical ne peut pas saisir.
    let board_token = token_for(f.board_id, f.building_id, Role::BoardMember, &cfg);
    let resp = put_manual_values(
        &server,
        &board_token,
        f.budget_id,
        json!({ "values": { "supplier_debts": "1.00" } }),
    )
    .await;
    assert_eq!(resp.status_code(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn an_empty_manual_values_payload_writes_nothing() {
    let (cfg, pool) = common::test_db().await;
    let f = setup(&pool).await;
    let token = token_for(f.manager_id, f.building_id, Role::Manager, &cfg);
    let server = common::test_server_with_pool(cfg, pool.clone()).await;

    let resp = put_manual_values(&server, &token, f.budget_id, json!({ "values": {} })).await;
    assert_eq!(resp.status_code(), StatusCode::OK);
    let stored: Value = resp.json();
    assert_eq!(stored, json!({}), "aucune valeur stockÃ©e");
    assert!(
        audit_rows(&pool, f.budget_id).await.is_empty(),
        "no-op sans audit"
    );
}
