use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use std::sync::Arc;

use crate::{auth::jwt::validate_access_token, db::AppState, domain::AuthUser, errors::AppError};

/// Axum extractor — injects AuthUser into all protected handlers.
/// Reads JWT from the `access_token` cookie (httpOnly).
/// Falls back to the Authorization: Bearer <token> header for API clients.
impl FromRequestParts<Arc<AppState>> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let token = extract_token(parts).ok_or(AppError::Unauthorized)?;
        let claims = validate_access_token(&token, &state.cfg.auth.jwt_secret)?;

        Ok(AuthUser {
            user_id: claims.sub,
            building_id: claims.building_id,
            roles: claims.roles,
        })
    }
}

/// Reads the access token from the request. The cookie wins: two `Set-Cookie`
/// values become two `Cookie` headers after a redirect, and each must be read
/// separately — a single concatenated value would truncate the second one. The
/// `Authorization: Bearer` header is the fallback for API clients that hold no
/// cookie jar.
fn extract_token(parts: &Parts) -> Option<String> {
    token_from_cookies(parts).or_else(|| token_from_bearer(parts))
}

fn token_from_cookies(parts: &Parts) -> Option<String> {
    for cookie_header in parts.headers.get_all(header::COOKIE) {
        let Ok(cookies) = cookie_header.to_str() else {
            continue;
        };
        for cookie in cookies.split(';') {
            if let Some(value) = cookie.trim().strip_prefix("access_token=") {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn token_from_bearer(parts: &Parts) -> Option<String> {
    let header = parts.headers.get(header::AUTHORIZATION)?;
    let value = header.to_str().ok()?;
    value.strip_prefix("Bearer ").map(str::to_string)
}

/// Optional extractor — for mixed routes (auth or public)
pub struct MaybeAuthUser(pub Option<AuthUser>);

impl FromRequestParts<Arc<AppState>> for MaybeAuthUser {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await.ok();
        Ok(MaybeAuthUser(user))
    }
}

/// Extractor for vendor routes (URL token, no JWT)
pub struct VendorToken(pub String);

impl<S: Send + Sync> FromRequestParts<S> for VendorToken {
    type Rejection = AppError;

    async fn from_request_parts(_parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Err(AppError::Unauthorized)
    }
}
