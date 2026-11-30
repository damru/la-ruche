use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use validator::Validate;

use crate::{
    auth::token,
    db::{self, AppState},
    domain::{AuthUser, Role, owners},
    errors::{AppError, AppResult},
};

/// Default invite expiry in hours (AC-GP-002-A).
const DEFAULT_INVITE_EXPIRY_HOURS: i64 = 72;

/// Parses a role string from an API payload, rejecting unknown values.
fn parse_role(raw: &str) -> AppResult<Role> {
    raw.parse::<Role>()
        .map_err(|_| AppError::validation_code("errors.users.invalid_role"))
}

#[derive(Deserialize, Validate)]
pub struct InviteInput {
    #[validate(email)]
    pub email: String,
    pub role: String,
    pub unit_id: Option<Uuid>,
    /// Expiry in hours — defaults to 72 (AC-GP-002-A)
    pub expires_in_hours: Option<u32>,
}

#[derive(Serialize)]
pub struct InviteResponse {
    pub token: String,
    pub email: String,
    pub role: String,
    pub expires_at: DateTime<Utc>,
    pub invite_link: String,
}

#[derive(Deserialize, Validate)]
pub struct UpdateRolesInput {
    pub roles: Vec<String>,
}

#[derive(Deserialize, Default)]
pub struct DeactivateInput {
    pub departure_date: Option<NaiveDate>,
}

#[derive(Deserialize, Validate)]
pub struct UpdateResidentInput {
    #[validate(length(min = 1))]
    pub first_name: String,
    #[validate(length(min = 1))]
    pub last_name: String,
    #[validate(email)]
    pub email: Option<String>,
    pub phone: Option<String>,
}

#[derive(Deserialize, Validate)]
pub struct AnonymizeInput {
    #[validate(length(min = 1))]
    pub confirm_name: String,
}

#[derive(Deserialize, Validate)]
pub struct CreateResidentInput {
    #[validate(length(min = 1))]
    pub first_name: String,
    #[validate(length(min = 1))]
    pub last_name: String,
    #[validate(email)]
    pub email: Option<String>,
    pub role: String,
    pub unit_id: Option<Uuid>,
}

#[derive(Deserialize, Validate)]
pub struct SendInviteInput {
    #[validate(email)]
    pub email: Option<String>,
}

#[derive(Serialize)]
pub struct UserUnitSummary {
    pub unit_id: Uuid,
    pub unit_number: String,
    pub unit_type: String,
    pub start_date: NaiveDate,
}

#[derive(Serialize)]
pub struct UserDetailResponse {
    pub id: Uuid,
    pub email: Option<String>,
    pub last_name: String,
    pub first_name: String,
    pub phone: Option<String>,
    pub active: bool,
    pub has_access: bool,
    pub roles: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub units: Vec<UserUnitSummary>,
}

fn require_manager(auth: &AuthUser) -> AppResult<()> {
    auth.require_role(&Role::Manager)
}

fn require_manager_or_board(auth: &AuthUser) -> AppResult<()> {
    auth.require_any_role(&[Role::Manager, Role::BoardMember])
}

/// GET /users — list active users + pending invitations for the current building
pub async fn list(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
) -> AppResult<Json<Vec<serde_json::Value>>> {
    require_manager_or_board(&auth)?;
    let mut users = db::user::list(&state.pool, auth.building_id).await?;
    let mut pending = db::user::list_pending_invites(&state.pool, auth.building_id).await?;
    users.append(&mut pending);
    Ok(Json(users))
}

/// POST /users/invite — generate an invitation link (EP-002-S01, S03)
pub async fn invite(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(input): Json<InviteInput>,
) -> AppResult<(StatusCode, Json<InviteResponse>)> {
    require_manager(&auth)?;
    input
        .validate()
        .map_err(|_| AppError::validation_code("errors.users.invalid_invite_payload"))?;

    let role = parse_role(&input.role)?;

    if role == Role::Tenant && input.unit_id.is_none() {
        return Err(AppError::validation_code(
            "errors.users.tenant_requires_unit",
        ));
    }

    db::user::revoke_pending_invites(&state.pool, &input.email, auth.building_id).await?;

    let expiry_hours = input
        .expires_in_hours
        .map(i64::from)
        .unwrap_or(DEFAULT_INVITE_EXPIRY_HOURS);
    let expires_at = Utc::now() + Duration::hours(expiry_hours);

    let (plain, hash, _) = token::generate_token(Duration::hours(expiry_hours));

    db::user::create_invite_token(
        &state.pool,
        &input.email,
        &hash,
        auth.building_id,
        role.as_str(),
        input.unit_id,
        expires_at,
        Some(auth.user_id),
    )
    .await?;

    let invite_link = format!(
        "{}/invite/{}",
        state.cfg.app.public_url.trim_end_matches('/'),
        plain
    );

    Ok((
        StatusCode::CREATED,
        Json(InviteResponse {
            token: plain,
            email: input.email,
            role: role.to_string(),
            expires_at,
            invite_link,
        }),
    ))
}

/// GET /users/{id} — get user detail with lots and roles (EP-002-S04)
pub async fn get(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<UserDetailResponse>> {
    require_manager_or_board(&auth)?;

    let detail = db::user::get_user_detail(&state.pool, id, auth.building_id)
        .await?
        .ok_or(AppError::NotFound)?;

    let units = db::user::get_user_units(&state.pool, id, auth.building_id)
        .await?
        .into_iter()
        .map(|u| UserUnitSummary {
            unit_id: u.unit_id,
            unit_number: u.unit_number,
            unit_type: u.unit_type,
            start_date: u.start_date,
        })
        .collect();

    Ok(Json(UserDetailResponse {
        id: detail.id,
        email: detail.email,
        last_name: detail.last_name,
        first_name: detail.first_name,
        phone: detail.phone,
        active: detail.active,
        has_access: detail.has_access,
        roles: detail.roles,
        created_at: detail.created_at,
        units,
    }))
}

/// DELETE /users/{id} — archive user (revoke access, keep data) (EP-002-S16, US-GP-004)
pub async fn deactivate(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    body: Option<Json<DeactivateInput>>,
) -> AppResult<StatusCode> {
    require_manager(&auth)?;

    if id == auth.user_id {
        return Err(AppError::validation_code(
            "errors.users.cannot_deactivate_self",
        ));
    }

    let departure_date = body
        .and_then(|b| b.departure_date)
        .unwrap_or_else(|| chrono::Utc::now().naive_utc().date());

    let found = db::user::archive_user(
        &state.pool,
        id,
        auth.building_id,
        departure_date,
        Some(auth.user_id),
    )
    .await?;
    if !found {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Every role in the payload must be one the catalogue knows, refused before the
/// write so a typo cannot reach the enum cast in SQL.
fn ensure_roles_are_known(roles: &[String]) -> AppResult<()> {
    for role in roles {
        parse_role(role)?;
    }
    Ok(())
}

/// A manager cannot strip their own manager role: doing so locks the building
/// out of its administrator with no way back, since only a manager may grant it.
fn ensure_manager_role_retained(target: Uuid, actor: Uuid, roles: &[String]) -> AppResult<()> {
    if target == actor && !roles.iter().any(|r| r == Role::Manager.as_str()) {
        return Err(AppError::validation_code(
            "errors.users.cannot_remove_own_manager_role",
        ));
    }
    Ok(())
}

/// The unique partial index on `user_account.email` is the only thing that makes
/// a duplicate address an error; translate it into a conflict the client can act
/// on, and leave every other database error untranslated.
fn map_email_conflict(error: AppError) -> AppError {
    if error.to_string().contains("user_account_email_unique") {
        AppError::Conflict("errors.users.email_already_exists".into())
    } else {
        error
    }
}

/// PUT /users/{id}/roles — update user roles (EP-002-S06, US-GP-006)
pub async fn update_roles(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateRolesInput>,
) -> AppResult<StatusCode> {
    require_manager(&auth)?;
    ensure_roles_are_known(&input.roles)?;
    ensure_manager_role_retained(id, auth.user_id, &input.roles)?;

    db::user::update_roles(
        &state.pool,
        id,
        auth.building_id,
        &input.roles,
        Some(auth.user_id),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /users/{id}/anonymize — RGPD anonymization (EP-002-S05, US-GP-005)
pub async fn anonymize(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<AnonymizeInput>,
) -> AppResult<StatusCode> {
    require_manager(&auth)?;
    input
        .validate()
        .map_err(|_| AppError::validation_code("errors.users.invalid_anonymize_payload"))?;

    let detail = db::user::get_user_detail(&state.pool, id, auth.building_id)
        .await?
        .ok_or(AppError::NotFound)?;

    let full_name = format!("{} {}", detail.first_name, detail.last_name);
    if !owners::validate_anonymize_confirmation(&full_name, &input.confirm_name) {
        return Err(AppError::validation_code(
            "errors.users.anonymize_confirmation_mismatch",
        ));
    }

    let anon_id = Uuid::new_v4();
    let anon_value = owners::anonymized_value(anon_id);

    db::user::anonymize_user(
        &state.pool,
        id,
        auth.building_id,
        &anon_value,
        Some(auth.user_id),
    )
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /users/invites/{id} — revoke a pending invitation token (EP-002-S03)
pub async fn revoke_invite(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(token_id): Path<Uuid>,
) -> AppResult<StatusCode> {
    require_manager(&auth)?;
    let found =
        db::user::revoke_invite_by_id(&state.pool, token_id, auth.building_id, Some(auth.user_id))
            .await?;
    if !found {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// POST /users — create a resident without immediate invitation (EP-002-S13, US-GP-008)
pub async fn create(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Json(input): Json<CreateResidentInput>,
) -> AppResult<(StatusCode, Json<serde_json::Value>)> {
    require_manager(&auth)?;
    input
        .validate()
        .map_err(|_| AppError::validation_code("errors.users.invalid_create_payload"))?;

    owners::validate_resident_creation(&input.first_name, &input.last_name)
        .map_err(AppError::validation_code)?;

    let role = parse_role(&input.role)?;

    let email = input.email.as_deref().map(str::to_lowercase);
    let user_id = db::user::create_resident(
        &state.pool,
        &input.first_name,
        &input.last_name,
        email.as_deref(),
        auth.building_id,
        Some(auth.user_id),
    )
    .await
    .map_err(map_email_conflict)?;

    let mut conn = state.pool.acquire().await?;
    db::user::create_user_building(&mut conn, user_id, auth.building_id, role.as_str()).await?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "id": user_id })),
    ))
}

/// POST /users/{id}/invite — send invitation to an existing no_access resident (EP-002-S13, AC-GP-008-D/F)
pub async fn send_invite(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<SendInviteInput>,
) -> AppResult<(StatusCode, Json<InviteResponse>)> {
    require_manager(&auth)?;

    if let Some(ref e) = input.email {
        input
            .validate()
            .map_err(|_| AppError::validation_code("errors.users.invalid_email"))?;
        let _ = e;
    }

    let detail = db::user::get_user_detail(&state.pool, id, auth.building_id)
        .await?
        .ok_or(AppError::NotFound)?;

    if detail.has_access {
        return Err(AppError::validation_code(
            "errors.users.user_already_has_access",
        ));
    }

    let email = match (input.email.as_deref(), detail.email.as_deref()) {
        (Some(new_email), _) => new_email.to_lowercase(),
        (None, Some(existing)) => existing.to_string(),
        (None, None) => {
            return Err(AppError::validation_code(
                "errors.users.no_email_for_invite",
            ));
        }
    };

    if let Some(ref new_email) = input.email {
        let normalized = new_email.to_lowercase();
        if detail.email.as_deref() != Some(&normalized) {
            db::user::update_user_email(&state.pool, id, &normalized)
                .await
                .map_err(|e| {
                    if e.to_string().contains("user_account_email_unique") {
                        AppError::Conflict("errors.users.email_already_exists".into())
                    } else {
                        e
                    }
                })?;
        }
    }

    db::user::revoke_pending_invites_by_user_id(&state.pool, id, auth.building_id).await?;

    let expires_at = Utc::now() + Duration::hours(DEFAULT_INVITE_EXPIRY_HOURS);
    let (plain, hash, _) = token::generate_token(Duration::hours(DEFAULT_INVITE_EXPIRY_HOURS));

    let role = detail
        .roles
        .first()
        .map(|r| r.as_str())
        .unwrap_or(Role::CoOwner.as_str());

    db::user::create_invite_for_existing_user(
        &state.pool,
        id,
        &email,
        &hash,
        auth.building_id,
        role,
        None,
        expires_at,
        Some(auth.user_id),
    )
    .await?;

    let invite_link = format!(
        "{}/invite/{}",
        state.cfg.app.public_url.trim_end_matches('/'),
        plain
    );

    Ok((
        StatusCode::CREATED,
        Json(InviteResponse {
            token: plain,
            email,
            role: role.to_string(),
            expires_at,
            invite_link,
        }),
    ))
}

/// PUT /users/{id} — update resident profile fields (EP-002-S14, US-GP-001)
pub async fn update_resident(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateResidentInput>,
) -> AppResult<StatusCode> {
    require_manager(&auth)?;
    input
        .validate()
        .map_err(|_| AppError::validation_code("errors.users.invalid_update_payload"))?;

    let email = input.email.as_deref().map(|e| e.to_lowercase());
    let phone = input.phone.as_deref().filter(|p| !p.trim().is_empty());

    db::user::update_resident(
        &state.pool,
        id,
        input.first_name.trim(),
        input.last_name.trim(),
        email.as_deref(),
        phone,
        auth.building_id,
        Some(auth.user_id),
    )
    .await
    .map_err(|e| {
        if e.to_string().contains("user_account_email_unique") {
            AppError::Conflict("errors.users.email_already_exists".into())
        } else {
            e
        }
    })?;

    Ok(StatusCode::NO_CONTENT)
}

/// POST /users/{id}/reactivate — restore building access for an archived user (EP-002-S16, US-GP-004)
pub async fn reactivate(
    State(state): State<Arc<AppState>>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    require_manager(&auth)?;

    let found =
        db::user::reactivate_user(&state.pool, id, auth.building_id, Some(auth.user_id)).await?;
    if !found {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
