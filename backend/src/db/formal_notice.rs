//! EP-004-S11 — formal notices (mise en demeure) repository.
//!
//! A formal notice is a legal act (art. 19-2 loi 1965): INSERT only. The single
//! later write allowed is linking a judicial proceeding, and both writes are
//! journalled in `audit_log` in the same transaction (ADR-009 / ADR-013).

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use sqlx::types::Decimal;
use uuid::Uuid;

use crate::domain::journal;
use crate::errors::{AppError, AppResult};

const VALID_METHODS: &[&str] = &["registered_mail", "hand_delivery", "bailiff", "other"];

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct FormalNoticeRow {
    pub id: Uuid,
    pub building_id: Uuid,
    pub unit_id: Uuid,
    pub sent_at: NaiveDate,
    pub amount: Decimal,
    pub method: String,
    pub note: Option<String>,
    pub proceeding_id: Option<Uuid>,
    pub created_by: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateFormalNoticeInput {
    pub sent_at: NaiveDate,
    pub amount: Decimal,
    pub method: String,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LinkProceedingInput {
    pub proceeding_id: Uuid,
}

fn validate_method(method: &str) -> AppResult<()> {
    if VALID_METHODS.contains(&method) {
        Ok(())
    } else {
        Err(AppError::validation_code("errors.arrears.invalid_method"))
    }
}

const GET_QUERY: &str = concat!(
    "SELECT id, building_id, unit_id, sent_at, amount,",
    " method::text AS method, note, proceeding_id, created_by, created_at",
    " FROM formal_notice WHERE id = $1 AND building_id = $2"
);

const LIST_BY_UNIT_QUERY: &str = concat!(
    "SELECT id, building_id, unit_id, sent_at, amount,",
    " method::text AS method, note, proceeding_id, created_by, created_at",
    " FROM formal_notice WHERE building_id = $1 AND unit_id = $2",
    " ORDER BY sent_at DESC, created_at DESC"
);

/// Records a formal notice. Append-only: no UPDATE/DELETE is exposed anywhere.
pub async fn create(
    pool: &PgPool,
    building_id: Uuid,
    unit_id: Uuid,
    created_by: Uuid,
    input: CreateFormalNoticeInput,
) -> AppResult<FormalNoticeRow> {
    validate_method(&input.method)?;

    let method = input.method.clone();
    let note = input
        .note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut tx = pool.begin().await?;

    let new_id: Uuid = sqlx::query_scalar(
        "INSERT INTO formal_notice \
              (building_id, unit_id, sent_at, amount, method, note, created_by) \
          VALUES ($1, $2, $3, $4, $5::text::notice_method, $6, $7) \
          RETURNING id",
    )
    .bind(building_id)
    .bind(unit_id)
    .bind(input.sent_at)
    .bind(input.amount)
    .bind(&input.method)
    .bind(note)
    .bind(created_by)
    .fetch_one(&mut *tx)
    .await?;

    journal::emit(
        &mut *tx,
        &journal::Event::audit(
            "db::formal_notice",
            building_id,
            Some(created_by),
            journal::EntityType::FormalNotice,
            new_id,
            journal::Action::Create,
            None,
            Some(serde_json::json!({
                "unit_id": unit_id,
                "sent_at": input.sent_at,
                "amount": input.amount,
                "method": method,
                "note": note,
            })),
        ),
    )
    .await?;

    tx.commit().await?;

    get(pool, new_id, building_id)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("created formal notice not found")))
}

async fn get(pool: &PgPool, id: Uuid, building_id: Uuid) -> AppResult<Option<FormalNoticeRow>> {
    let row = sqlx::query_as::<_, FormalNoticeRow>(GET_QUERY)
        .bind(id)
        .bind(building_id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

/// History of the formal notices of a unit, newest first.
pub async fn list_by_unit(
    pool: &PgPool,
    building_id: Uuid,
    unit_id: Uuid,
) -> AppResult<Vec<FormalNoticeRow>> {
    let rows = sqlx::query_as::<_, FormalNoticeRow>(LIST_BY_UNIT_QUERY)
        .bind(building_id)
        .bind(unit_id)
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

/// Links a `debt_recovery` judicial proceeding to a formal notice.
/// The only write allowed after creation; audited like the creation.
pub async fn link_proceeding(
    pool: &PgPool,
    id: Uuid,
    building_id: Uuid,
    input: LinkProceedingInput,
    actor_id: Uuid,
) -> AppResult<Option<FormalNoticeRow>> {
    let mut tx = pool.begin().await?;

    let before: Option<(Option<Uuid>,)> = sqlx::query_as(
        "SELECT proceeding_id FROM formal_notice \
         WHERE id = $1 AND building_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(building_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((old_proceeding_id,)) = before else {
        return Ok(None);
    };

    let linked = sqlx::query(
        "UPDATE formal_notice SET proceeding_id = $3 \
         WHERE id = $1 AND building_id = $2 \
           AND EXISTS (SELECT 1 FROM judicial_proceeding jp \
                       WHERE jp.id = $3 AND jp.building_id = $2 \
                         AND jp.proceeding_type = 'debt_recovery')",
    )
    .bind(id)
    .bind(building_id)
    .bind(input.proceeding_id)
    .execute(&mut *tx)
    .await?;

    if linked.rows_affected() == 0 {
        return Err(AppError::not_found_code(
            "errors.arrears.proceeding_not_found",
        ));
    }

    journal::emit(
        &mut *tx,
        &journal::Event::audit(
            "db::formal_notice",
            building_id,
            Some(actor_id),
            journal::EntityType::FormalNotice,
            id,
            journal::Action::Update,
            Some(serde_json::json!({ "proceeding_id": old_proceeding_id })),
            Some(serde_json::json!({ "proceeding_id": input.proceeding_id })),
        ),
    )
    .await?;

    tx.commit().await?;

    let row = sqlx::query_as::<_, FormalNoticeRow>(GET_QUERY)
        .bind(id)
        .bind(building_id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}
