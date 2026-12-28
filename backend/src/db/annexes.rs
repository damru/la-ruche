//! AgrÃ©gats SQL des annexes comptables (EP-004-S13, LEGAL.md Â§4.2) : crÃ©ances
//! par lot, cumuls du fonds travaux, valeurs manuelles persistÃ©es.

use serde::Serialize;
use sqlx::PgPool;
use sqlx::types::Decimal;
use uuid::Uuid;

use crate::domain::annexes::{AnnexManualKey, AnnexManualValues};
use crate::domain::journal;
use crate::errors::{AppError, AppResult};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct UnitReceivable {
    pub unit_id: Uuid,
    pub unit_number: String,
    pub amount: Decimal,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct WorksFundTotals {
    pub called: Decimal,
    pub collected: Decimal,
}

/// Appels Ã©mis non soldÃ©s, agrÃ©gÃ©s par lot : les crÃ©ances copropriÃ©taires de
/// l'annexe I.
pub async fn receivables_by_unit(
    pool: &PgPool,
    budget_id: Uuid,
    building_id: Uuid,
) -> AppResult<Vec<UnitReceivable>> {
    Ok(sqlx::query_as::<_, UnitReceivable>(
        r#"SELECT u.id AS unit_id, u.unit_number,
                  COALESCE(SUM(lcu.amount), 0)::numeric AS amount
           FROM levy_call_unit lcu
           JOIN levy_call lc ON lc.id = lcu.levy_call_id
           JOIN budget b ON b.id = lc.budget_id AND b.building_id = $2
           JOIN unit u ON u.id = lcu.unit_id
           WHERE lc.budget_id = $1 AND lcu.status::text <> 'paid'
           GROUP BY u.id, u.unit_number
           ORDER BY u.unit_number"#,
    )
    .bind(budget_id)
    .bind(building_id)
    .fetch_all(pool)
    .await?)
}

/// Cotisations du fonds travaux de l'exercice : appelÃ©es et encaissÃ©es.
pub async fn works_fund_totals(
    pool: &PgPool,
    budget_id: Uuid,
    building_id: Uuid,
) -> AppResult<WorksFundTotals> {
    Ok(sqlx::query_as::<_, WorksFundTotals>(
        r#"SELECT
               COALESCE(SUM(lcu.amount) FILTER (WHERE lcu.budget_line_id IS NULL), 0)::numeric AS called,
               COALESCE(SUM(lcu.amount) FILTER (WHERE lcu.budget_line_id IS NULL AND lcu.status::text = 'paid'), 0)::numeric AS collected
           FROM levy_call_unit lcu
           JOIN levy_call lc ON lc.id = lcu.levy_call_id
           JOIN budget b ON b.id = lc.budget_id AND b.building_id = $2
           WHERE lc.budget_id = $1"#,
    )
    .bind(budget_id)
    .bind(building_id)
    .fetch_one(pool)
    .await?)
}

/// Valeurs manuelles persistÃ©es pour le budget. Une clÃ© inconnue en base
/// (liste amenÃ©e Ã  Ã©voluer) est ignorÃ©e : la lecture ne doit jamais casser
/// sur une saisie antÃ©rieure.
pub async fn list_manual_values(
    pool: &PgPool,
    budget_id: Uuid,
    building_id: Uuid,
) -> AppResult<AnnexManualValues> {
    let rows: Vec<(String, Decimal)> = sqlx::query_as(
        r#"SELECT amv.key, amv.amount
           FROM annex_manual_value amv
           JOIN budget b ON b.id = amv.budget_id AND b.building_id = $2
           WHERE amv.budget_id = $1"#,
    )
    .bind(budget_id)
    .bind(building_id)
    .fetch_all(pool)
    .await?;
    Ok(parse_manual_rows(rows))
}

fn parse_manual_rows(rows: Vec<(String, Decimal)>) -> AnnexManualValues {
    let mut values = AnnexManualValues::new();
    for (key, amount) in rows {
        if let Ok(key) = AnnexManualKey::parse(&key) {
            values.insert(key, amount);
        }
    }
    values
}

fn manual_values_json(values: &AnnexManualValues) -> serde_json::Value {
    let map: std::collections::BTreeMap<&str, String> = values
        .iter()
        .map(|(key, amount)| (key.as_str(), amount.to_string()))
        .collect();
    serde_json::to_value(map).unwrap_or(serde_json::Value::Null)
}

/// Upsert des valeurs manuelles d'un budget, auditÃ© dans la mÃªme transaction
/// (diff ciblÃ© `annex_manual_values`, `entity_type = budget` â couple dÃ©jï¿½
/// routÃ© vers `audit_log` par `journal::route`).
pub async fn upsert_manual_values(
    pool: &PgPool,
    budget_id: Uuid,
    building_id: Uuid,
    actor_id: Uuid,
    values: &AnnexManualValues,
) -> AppResult<AnnexManualValues> {
    let mut tx = pool.begin().await?;

    let exists: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM budget WHERE id = $1 AND building_id = $2 FOR UPDATE")
            .bind(budget_id)
            .bind(building_id)
            .fetch_optional(&mut *tx)
            .await?;
    if exists.is_none() {
        return Err(AppError::NotFound);
    }

    let rows: Vec<(String, Decimal)> =
        sqlx::query_as("SELECT key, amount FROM annex_manual_value WHERE budget_id = $1")
            .bind(budget_id)
            .fetch_all(&mut *tx)
            .await?;
    let previous = parse_manual_rows(rows);
    let old: AnnexManualValues = values
        .keys()
        .filter_map(|key| previous.get(key).map(|amount| (*key, *amount)))
        .collect();

    for (key, amount) in values {
        sqlx::query(
            r#"INSERT INTO annex_manual_value (budget_id, key, amount, updated_by)
               VALUES ($1, $2, $3, $4)
               ON CONFLICT (budget_id, key)
               DO UPDATE SET amount = EXCLUDED.amount,
                             updated_by = EXCLUDED.updated_by,
                             updated_at = NOW()"#,
        )
        .bind(budget_id)
        .bind(key.as_str())
        .bind(amount)
        .bind(actor_id)
        .execute(&mut *tx)
        .await?;
    }

    journal::emit(
        &mut *tx,
        &journal::Event::audit(
            "db::annexes",
            building_id,
            Some(actor_id),
            journal::EntityType::Budget,
            budget_id,
            journal::Action::Update,
            Some(serde_json::json!({ "annex_manual_values": manual_values_json(&old) })),
            Some(serde_json::json!({ "annex_manual_values": manual_values_json(values) })),
        ),
    )
    .await?;

    tx.commit().await?;
    Ok(values.clone())
}
