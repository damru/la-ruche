//! EP-004-S11 — arrears recovery API (LEGAL.md §4.7).
//!
//! `GET /arrears` and the notice history are manager/board reads; recording a
//! formal notice and linking a proceeding are manager-only writes.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::Utc;
use serde_json::Value;
use std::sync::Arc;
use uuid::Uuid;

use crate::{
    db::{self, AppState, formal_notice},
    domain::{AuthUser, Role, arrears},
    errors::{AppError, AppResult, json_value},
};

fn require_read(auth: &AuthUser) -> AppResult<()> {
    auth.require_any_role(&[Role::Manager, Role::BoardMember])
}

pub async fn list(
    auth: AuthUser,
    State(state): State<Arc<AppState>>,
) -> AppResult<Json<Value>> {
    require_read(&auth)?;
    let units = db::arrears::list_debtor_units(&state.pool, auth.building_id).await?;
    json_value(units)
}

pub async fn list_notices(
    auth: AuthUser,
    State(state): State<Arc<AppState>>,
    Path(unit_id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    require_read(&auth)?;
    let notices =
        db::formal_notice::list_by_unit(&state.pool, auth.building_id, unit_id).await?;
    json_value(notices)
}

pub async fn create_notice(
    auth: AuthUser,
    State(state): State<Arc<AppState>>,
    Path(unit_id): Path<Uuid>,
    Json(input): Json<formal_notice::CreateFormalNoticeInput>,
) -> AppResult<(StatusCode, Json<Value>)> {
    auth.require_role(&Role::Manager)?;

    let today = Utc::now().date_naive();
    arrears::validate_sent_at(input.sent_at, today)?;

    // Derived debt of the unit: refuses the notice when nothing is due.
    let debtor = db::arrears::debtor_unit(&state.pool, auth.building_id, unit_id)
        .await?
        .ok_or(AppError::validation_code(
            "errors.arrears.no_outstanding_amount",
        ))?;
    arrears::validate_notice_amount(
        input.amount,
        debtor.outstanding_due,
        debtor.unpaid_future,
    )?;

    let notice = formal_notice::create(
        &state.pool,
        auth.building_id,
        unit_id,
        auth.user_id,
        input,
    )
    .await?;
    Ok((StatusCode::CREATED, json_value(notice)?))
}

pub async fn link_proceeding(
    auth: AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(input): Json<formal_notice::LinkProceedingInput>,
) -> AppResult<Json<Value>> {
    auth.require_role(&Role::Manager)?;
    let notice = formal_notice::link_proceeding(
        &state.pool,
        id,
        auth.building_id,
        input,
        auth.user_id,
    )
    .await?
    .ok_or(AppError::NotFound)?;
    json_value(notice)
}
