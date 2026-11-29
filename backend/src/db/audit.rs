//! Append-only audit log repository (ADR-009).
//! No UPDATE or DELETE — every row is a permanent accounting record.

use serde::Serialize;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::errors::AppResult;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct AuditEntry {
    pub id: Uuid,
    pub building_id: Uuid,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub operation: String,
    pub changed_by: Option<Uuid>,
    pub changed_at: chrono::DateTime<chrono::Utc>,
    pub old_values: Option<Value>,
    pub new_values: Option<Value>,
}

/// Lists all audit entries for a specific entity, newest first.
pub async fn list_by_entity(
    pool: &PgPool,
    building_id: Uuid,
    entity_type: &str,
    entity_id: Uuid,
) -> AppResult<Vec<AuditEntry>> {
    let rows = sqlx::query_as::<_, AuditEntry>(
        r#"SELECT id, building_id, entity_type, entity_id, operation,
                  changed_by, changed_at, old_values, new_values
           FROM audit_log
           WHERE building_id = $1 AND entity_type = $2 AND entity_id = $3
           ORDER BY changed_at DESC"#,
    )
    .bind(building_id)
    .bind(entity_type)
    .bind(entity_id)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}
