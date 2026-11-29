//! Business activity log repository. Append-only: insert + read only.
//! Distinct from `audit_log` (accounting-grade trail): this table feeds the
//! user-facing report/task lifecycle timelines.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::errors::AppResult;

/// `activity_log.entity_type` values (TEXT column).
pub const ENTITY_REPORT: &str = "report";
pub const ENTITY_TASK: &str = "task";

pub struct ActionDef {
    pub name: &'static str,
    pub sensitive: bool,
}

#[derive(Debug, sqlx::FromRow, Serialize)]
pub struct ActivityLogRow {
    pub id: Uuid,
    pub building_id: Uuid,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub action: String,
    pub actor_id: Option<Uuid>,
    pub payload: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct TimelineEventRow {
    pub id: Uuid,
    pub building_id: Uuid,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub action: String,
    pub actor_id: Option<Uuid>,
    pub actor_name: Option<String>,
    pub payload: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

/// Events of ONE entity, chronological ascending (deterministic tie-break on id).
pub async fn list_for_entity(
    pool: &PgPool,
    building_id: Uuid,
    entity_type: &str,
    entity_id: Uuid,
) -> AppResult<Vec<ActivityLogRow>> {
    let rows = sqlx::query_as::<_, ActivityLogRow>(
        "SELECT id, building_id, entity_type, entity_id, action, actor_id, payload, created_at \
         FROM activity_log \
         WHERE building_id = $1 AND entity_type = $2 AND entity_id = $3 \
         ORDER BY created_at ASC, id ASC",
    )
    .bind(building_id)
    .bind(entity_type)
    .bind(entity_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Merged events for a (report?, task?) chain, chronological ascending.
/// `actor_name` comes from user_account (NULL for anonymous vendor submissions).
pub async fn list_for_chain(
    pool: &PgPool,
    building_id: Uuid,
    report_id: Option<Uuid>,
    task_id: Option<Uuid>,
) -> AppResult<Vec<TimelineEventRow>> {
    let rows = sqlx::query_as::<_, TimelineEventRow>(
        r#"SELECT a.id, a.building_id, a.entity_type, a.entity_id, a.action, a.actor_id,
                  u.first_name || ' ' || u.last_name AS actor_name,
                  a.payload, a.created_at
           FROM activity_log a
           LEFT JOIN user_account u ON u.id = a.actor_id
           WHERE a.building_id = $1
             AND ((a.entity_type = 'report' AND a.entity_id = $2)
               OR (a.entity_type = 'task' AND a.entity_id = $3))
           ORDER BY a.created_at ASC, a.id ASC"#,
    )
    .bind(building_id)
    .bind(report_id)
    .bind(task_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}
