mod common;

use axum::http::StatusCode;
use chrono::NaiveDate;
use serde_json::{Value, json};
use sqlx::Row;

struct AuditRow {
    operation: String,
    old_values: Option<Value>,
    new_values: Option<Value>,
    entity_type: String,
}

async fn audit_rows(pool: &sqlx::PgPool, entity_id: uuid::Uuid) -> Vec<AuditRow> {
    let rows = sqlx::query(
        "SELECT operation, old_values, new_values, entity_type \
         FROM audit_log WHERE entity_id = $1 ORDER BY changed_at ASC, id ASC",
    )
    .bind(entity_id)
    .fetch_all(pool)
    .await
    .expect("select audit_log");
    rows.iter()
        .map(|row| AuditRow {
            operation: row.try_get("operation").expect("operation"),
            old_values: row.try_get("old_values").expect("old_values"),
            new_values: row.try_get("new_values").expect("new_values"),
            entity_type: row.try_get("entity_type").expect("entity_type"),
        })
        .collect()
}

async fn create_meeting(server: &axum_test::TestServer, auth: &str) -> uuid::Uuid {
    let resp = server
        .post("/api/v1/meetings")
        .add_header("Authorization", auth)
        .json(&json!({
            "meeting_type": "annual",
            "meeting_date": "2027-06-15T18:00:00Z",
            "location": "Salle commune",
            "agenda": "Approbation du budget",
        }))
        .await;
    assert_eq!(resp.status_code(), StatusCode::CREATED);
    resp.json::<Value>()["id"]
        .as_str()
        .expect("id")
        .parse()
        .expect("uuid")
}

/// The meeting is the calendar act of the co-ownership: drafting, amending and
/// deleting a draft must each leave one probative line, and the deletion line
/// must still be readable once the meeting is gone.
#[tokio::test]
async fn meeting_draft_lifecycle_is_audited() {
    let (ctx, pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let auth = format!("Bearer {}", ctx.manager_jwt);

    let meeting_id = create_meeting(&server, &auth).await;

    let audit = audit_rows(&pool, meeting_id).await;
    assert_eq!(audit.len(), 1, "one line per act");
    assert_eq!(audit[0].entity_type, "assembly");
    assert_eq!(audit[0].operation, "CREATE");
    assert_eq!(
        audit[0].new_values.as_ref().expect("new values")["location"],
        json!("Salle commune")
    );

    let updated = server
        .put(&format!("/api/v1/meetings/{meeting_id}"))
        .add_header("Authorization", &auth)
        .json(&json!({
            "meeting_type": "annual",
            "meeting_date": "2027-06-16T18:00:00Z",
            "location": "Salle du conseil",
            "agenda": "Approbation du budget rectifié",
        }))
        .await;
    assert_eq!(updated.status_code(), StatusCode::OK);

    let audit = audit_rows(&pool, meeting_id).await;
    assert_eq!(audit.len(), 2);
    assert_eq!(audit[1].operation, "UPDATE");
    assert_eq!(
        audit[1].old_values.as_ref().expect("old values")["location"],
        json!("Salle commune")
    );
    assert_eq!(
        audit[1].new_values.as_ref().expect("new values")["location"],
        json!("Salle du conseil")
    );

    let deleted = server
        .delete(&format!("/api/v1/meetings/{meeting_id}"))
        .add_header("Authorization", &auth)
        .await;
    assert_eq!(deleted.status_code(), StatusCode::NO_CONTENT);

    let audit = audit_rows(&pool, meeting_id).await;
    assert_eq!(audit.len(), 3, "the deletion line survives the meeting");
    assert_eq!(audit[2].operation, "DELETE");
    assert_eq!(
        audit[2].old_values.as_ref().expect("old values")["agenda"],
        json!("Approbation du budget rectifié")
    );
    assert!(audit[2].new_values.is_none());
}

/// A proceeding is created without a closing date (the column is nullable) and
/// closed later: reading it before the update must not choke on the NULL, and
/// the diff must carry the date that was actually added.
#[tokio::test]
async fn closing_a_proceeding_audits_the_new_closing_date() {
    let (ctx, pool) = common::rbac_setup().await;
    let opened_at = NaiveDate::from_ymd_opt(2026, 1, 15).expect("date");

    let proceeding = laruche::db::judicial_proceeding::create(
        &pool,
        ctx.building_id,
        ctx.manager_id,
        laruche::db::judicial_proceeding::CreateProceedingInput {
            proceeding_type: "debt_recovery".into(),
            subject: "Recouvrement charges lot 12".into(),
            claimant: "Syndicat des copropriétaires".into(),
            defendant: "M. Dupont".into(),
            jurisdiction: Some("Tribunal judiciaire de Paris".into()),
            case_reference: Some("RG 24/12345".into()),
            opened_at,
        },
    )
    .await
    .expect("create proceeding");

    let updated = laruche::db::judicial_proceeding::update(
        &pool,
        proceeding.id,
        ctx.building_id,
        laruche::db::judicial_proceeding::UpdateProceedingInput {
            proceeding_type: "debt_recovery".into(),
            status: "closed".into(),
            subject: "Recouvrement charges lot 12".into(),
            claimant: "Syndicat des copropriétaires".into(),
            defendant: "M. Dupont".into(),
            jurisdiction: Some("Tribunal judiciaire de Paris".into()),
            case_reference: Some("RG 24/12345".into()),
            opened_at,
            closed_at: Some(NaiveDate::from_ymd_opt(2026, 5, 1).expect("date")),
            outcome: Some("Condamnation au paiement".into()),
        },
        Some(ctx.manager_id),
    )
    .await
    .expect("close proceeding")
    .expect("proceeding exists");
    assert_eq!(updated.status, "closed");

    let audit = audit_rows(&pool, proceeding.id).await;
    assert_eq!(audit.len(), 2);
    assert_eq!(audit[1].operation, "UPDATE");
    let old_values = audit[1].old_values.as_ref().expect("old values");
    assert!(
        old_values["closed_at"].is_null(),
        "a NULL column is read as null, not as a decoding failure"
    );
    assert_eq!(
        audit[1].new_values.as_ref().expect("new values")["closed_at"],
        json!("2026-05-01")
    );
}
