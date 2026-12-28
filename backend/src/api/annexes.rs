//! Endpoints des annexes comptables légales (EP-004-S13, LEGAL.md §4.2) :
//! lecture manager + conseil syndical, saisie des valeurs manuelles syndic.

use axum::{
    Json,
    extract::{Path, State},
};
use serde::Deserialize;
use sqlx::types::Decimal;
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

use crate::db::{self, AppState};
use crate::domain::annexes::{self, AnnexManualKey, AnnexManualValues};
use crate::domain::{AuthUser, Role};
use crate::errors::{AppError, AppResult};

/// Les trois annexes I / II / III, générées à la volée sur l'état courant :
/// l'arrêté officiel reste le document imprimé/archivé par le syndic.
pub async fn get_annexes(
    auth: AuthUser,
    State(state): State<Arc<AppState>>,
    Path(budget_id): Path<Uuid>,
) -> AppResult<Json<annexes::Annexes>> {
    auth.require_any_role(&[Role::Manager, Role::BoardMember])?;

    let budget = db::budget::get(&state.pool, budget_id, auth.building_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let lines = db::budget::list_lines(&state.pool, budget_id, auth.building_id)
        .await?;
    let receivables = db::annexes::receivables_by_unit(&state.pool, budget_id, auth.building_id)
        .await?;
    let works_fund = db::annexes::works_fund_totals(&state.pool, budget_id, auth.building_id)
        .await?;
    let manual = db::annexes::list_manual_values(&state.pool, budget_id, auth.building_id)
        .await?;

    Ok(Json(annexes::build_annexes(
        budget.fiscal_year,
        &lines,
        receivables,
        &works_fund,
        &manual,
    )))
}

#[derive(Debug, Deserialize)]
pub struct ManualValuesInput {
    /// Clé de valeur manuelle → montant.
    pub values: BTreeMap<String, Decimal>,
}

/// Upsert des valeurs manuelles (map clé → montant), audité. Un lot vide
/// n'écrit rien et renvoie les valeurs courantes.
pub async fn put_manual_values(
    auth: AuthUser,
    State(state): State<Arc<AppState>>,
    Path(budget_id): Path<Uuid>,
    Json(input): Json<ManualValuesInput>,
) -> AppResult<Json<AnnexManualValues>> {
    auth.require_role(&Role::Manager)?;

    let mut values = AnnexManualValues::new();
    for (key, amount) in input.values {
        let key = AnnexManualKey::parse(&key)?;
        if amount < Decimal::ZERO && !key.allows_negative() {
            return Err(AppError::validation_code("errors.annexes.negative_amount"));
        }
        values.insert(key, amount);
    }

    if values.is_empty() {
        let exists = db::budget::get(&state.pool, budget_id, auth.building_id)
            .await?;
        if exists.is_none() {
            return Err(AppError::NotFound);
        }
        let current = db::annexes::list_manual_values(&state.pool, budget_id, auth.building_id)
            .await?;
        return Ok(Json(current));
    }

    let stored = db::annexes::upsert_manual_values(
        &state.pool,
        budget_id,
        auth.building_id,
        auth.user_id,
        &values,
    )
    .await?;
    Ok(Json(stored))
}