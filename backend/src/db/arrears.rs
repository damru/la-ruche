//! EP-004-S11 — debtor units (derived state, nothing stored here).
//!
//! A unit is a debtor when the sum of its unpaid `levy_call_unit` rows with a
//! past due date is strictly positive. Credit notes (negative amounts) net the
//! debt out naturally. The déchéance du terme flag is derived from the last
//! formal notice (see `domain::arrears`).

use chrono::NaiveDate;
use serde::Serialize;
use sqlx::types::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::arrears;
use crate::errors::AppResult;

/// Raw aggregate for one debtor unit, straight from SQL.
#[derive(Debug, sqlx::FromRow)]
pub struct DebtorUnitRow {
    pub unit_id: Uuid,
    pub unit_number: String,
    pub owner_name: Option<String>,
    pub outstanding_due: Decimal,
    pub unpaid_future: Decimal,
    pub oldest_due_date: Option<NaiveDate>,
    pub last_notice_sent_at: Option<NaiveDate>,
    pub last_notice_id: Option<Uuid>,
    pub proceeding_id: Option<Uuid>,
}

/// API shape: the debtor unit plus the derived acceleration state.
#[derive(Debug, Serialize)]
pub struct ArrearsUnit {
    pub unit_id: Uuid,
    pub unit_number: String,
    pub owner_name: Option<String>,
    pub outstanding_due: Decimal,
    pub unpaid_future: Decimal,
    pub oldest_due_date: Option<NaiveDate>,
    pub last_notice_sent_at: Option<NaiveDate>,
    pub acceleration_triggered: bool,
    /// When acceleration is triggered: everything (due + not yet due) is exigible (art. 19-2).
    pub accelerated_total: Option<Decimal>,
    pub proceeding_id: Option<Uuid>,
}

impl From<DebtorUnitRow> for ArrearsUnit {
    fn from(row: DebtorUnitRow) -> Self {
        let acceleration_triggered = row
            .last_notice_sent_at
            .is_some_and(|sent_at| arrears::acceleration_triggered(sent_at, today(), true));
        ArrearsUnit {
            unit_id: row.unit_id,
            unit_number: row.unit_number,
            owner_name: row.owner_name,
            outstanding_due: row.outstanding_due,
            unpaid_future: row.unpaid_future,
            oldest_due_date: row.oldest_due_date,
            last_notice_sent_at: row.last_notice_sent_at,
            acceleration_triggered,
            accelerated_total: acceleration_triggered
                .then(|| row.outstanding_due + row.unpaid_future),
            proceeding_id: row.proceeding_id,
        }
    }
}

/// Today as a `DATE` for due-date comparisons.
fn today() -> NaiveDate {
    chrono::Utc::now().date_naive()
}

const DEBTOR_QUERY: &str = r#"
    SELECT u.id AS unit_id,
           u.unit_number,
           owner.owner_name,
           COALESCE(SUM(lcu.amount) FILTER (WHERE lc.due_date < $2), 0)::numeric AS outstanding_due,
           COALESCE(SUM(lcu.amount) FILTER (WHERE lc.due_date >= $2), 0)::numeric AS unpaid_future,
           MIN(lc.due_date) FILTER (WHERE lc.due_date < $2) AS oldest_due_date,
           notice.sent_at AS last_notice_sent_at,
           notice.id AS last_notice_id,
           notice.proceeding_id
    FROM levy_call_unit lcu
    JOIN levy_call lc ON lc.id = lcu.levy_call_id
    JOIN budget b ON b.id = lc.budget_id
    JOIN unit u ON u.id = lcu.unit_id AND u.building_id = $1
    LEFT JOIN LATERAL (
        SELECT ua.last_name || ' ' || ua.first_name As owner_name
        FROM unit_owner uo
        JOIN user_account ua ON ua.id = uo.user_id
        WHERE uo.unit_id = u.id AND uo.end_date IS NULL AND uo.user_id IS NOT NULL
        LIMIT 1
    ) owner ON TRUE
    LEFT JOIN LATERAL (
        SELECT fn.id, fn.sent_at, fn.proceeding_id
        FROM formal_notice fn
        WHERE fn.unit_id = u.id AND fn.building_id = $1
        ORDER BY fn.sent_at DESC, fn.created_at DESC
        LIMIT 1
    ) notice ON TRUE
    WHERE b.building_id = $1
      AND lc.status = 'issued'
      AND lcu.status <> 'paid'
    GROUP BY u.id, u.unit_number, owner.owner_name, notice.sent_at, notice.id, notice.proceeding_id
    HAVING COALESCE(SUM(lcu.amount) FILTER (WHERE lc.due_date < $2), 0) > 0
    ORDER BY outstanding_due DESC, u.unit_number
"#;

/// Lists every debtor unit of the building (outstanding due > 0).
pub async fn list_debtor_units(
    pool: &PgPool,
    building_id: Uuid,
) -> AppResult<Vec<ArrearsUnit>> {
    let rows = sqlx::query_as::<_, DebtorUnitRow>(DEBTOR_QUERY)
        .bind(building_id)
        .bind(today())
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

/// Same aggregate restricted to one unit; `None` when the unit has no overdue debt.
/// Reuses the building-wide list (tens of units per résidence, PRD volumétrie)
/// instead of duplicating the aggregate SQL.
pub async fn debtor_unit(
    pool: &PgPool,
    building_id: Uuid,
    unit_id: Uuid,
) -> AppResult<Option<ArrearsUnit>> {
    Ok(list_debtor_units(pool, building_id)
        .await?
        .into_iter()
        .find(|u| u.unit_id == unit_id))
}
