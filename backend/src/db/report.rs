use crate::domain::journal;
use crate::errors::{AppError, AppResult};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{PgPool, Row};
use uuid::Uuid;

/// Full report row enriched with author name (JOIN with user_account)
/// and document count (subquery on report_document).
/// Returned by all list/get API responses.
#[derive(Debug, Serialize)]
pub struct ReportRow {
    pub id: Uuid,
    pub building_id: Uuid,
    pub unit_id: Option<Uuid>,
    pub author_id: Uuid,
    pub author_first_name: String,
    pub author_last_name: String,
    pub is_anonymous: bool,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub task_id: Option<Uuid>,
    pub task_status: Option<String>,
    pub document_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const LIST_QUERY: &str = concat!(
    "SELECT r.id, r.building_id, r.unit_id, r.author_id,",
    " u.first_name AS author_first_name, u.last_name AS author_last_name,",
    " r.is_anonymous,",
    " r.title, r.description, r.status::text AS status,",
    " r.task_id, t.status::text AS task_status,",
    " (SELECT COUNT(*) FROM report_document rd",
    "   JOIN document d ON d.id = rd.document_id AND d.deleted_at IS NULL",
    "   WHERE rd.report_id = r.id) AS document_count,",
    " r.created_at, r.updated_at",
    " FROM report r",
    " JOIN user_account u ON u.id = r.author_id",
    " LEFT JOIN task t ON t.id = r.task_id AND t.building_id = r.building_id",
    " WHERE r.building_id = $1 ORDER BY r.updated_at DESC",
);

macro_rules! report_select {
    () => {
        concat!(
            "SELECT r.id, r.building_id, r.unit_id, r.author_id,",
            " u.first_name AS author_first_name, u.last_name AS author_last_name,",
            " r.is_anonymous,",
            " r.title, r.description, r.status::text AS status,",
            " r.task_id, t.status::text AS task_status,",
            " (SELECT COUNT(*) FROM report_document rd",
            "   JOIN document d ON d.id = rd.document_id AND d.deleted_at IS NULL",
            "   WHERE rd.report_id = r.id) AS document_count,",
            " r.created_at, r.updated_at",
            " FROM report r",
            " JOIN user_account u ON u.id = r.author_id",
            " LEFT JOIN task t ON t.id = r.task_id AND t.building_id = r.building_id",
        )
    };
}

const GET_QUERY: &str = concat!(report_select!(), " WHERE r.id = $1 AND r.building_id = $2");
const BY_TASK_QUERY: &str = concat!(
    report_select!(),
    " WHERE r.task_id = $1 AND r.building_id = $2"
);

fn row_to_report(r: &sqlx::postgres::PgRow) -> Result<ReportRow, sqlx::Error> {
    Ok(ReportRow {
        id: r.try_get("id")?,
        building_id: r.try_get("building_id")?,
        unit_id: r.try_get("unit_id")?,
        author_id: r.try_get("author_id")?,
        author_first_name: r.try_get("author_first_name")?,
        author_last_name: r.try_get("author_last_name")?,
        is_anonymous: r.try_get("is_anonymous")?,
        title: r.try_get("title")?,
        description: r.try_get("description")?,
        status: r.try_get("status")?,
        task_id: r.try_get("task_id")?,
        task_status: r.try_get("task_status")?,
        document_count: r.try_get("document_count")?,
        created_at: r.try_get("created_at")?,
        updated_at: r.try_get("updated_at")?,
    })
}

/// Valid report status values — mirrors the `report_status` PostgreSQL enum.
pub const VALID_STATUSES: &[&str] = &["open", "in_progress", "closed"];
pub const STATUS_CLOSED: &str = "closed";
pub const STATUS_IN_PROGRESS: &str = "in_progress";

pub fn validate_status(status: &str) -> bool {
    VALID_STATUSES.contains(&status)
}

pub async fn list(pool: &PgPool, building_id: Uuid) -> AppResult<Vec<ReportRow>> {
    let rows = sqlx::query(LIST_QUERY)
        .bind(building_id)
        .fetch_all(pool)
        .await?;
    rows.iter()
        .map(row_to_report)
        .collect::<Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub async fn get(pool: &PgPool, id: Uuid, building_id: Uuid) -> AppResult<Option<ReportRow>> {
    let row = sqlx::query(GET_QUERY)
        .bind(id)
        .bind(building_id)
        .fetch_optional(pool)
        .await?;
    row.as_ref()
        .map(row_to_report)
        .transpose()
        .map_err(Into::into)
}

#[derive(Debug, serde::Deserialize)]
pub struct CreateReportInput {
    pub title: String,
    pub description: Option<String>,
    pub unit_id: Option<Uuid>,
    #[serde(default)]
    pub is_anonymous: bool,
}

pub async fn create(
    pool: &PgPool,
    building_id: Uuid,
    author_id: Uuid,
    input: CreateReportInput,
) -> AppResult<ReportRow> {
    let mut tx = pool.begin().await?;
    let row = sqlx::query(
        "INSERT INTO report (building_id, author_id, title, description, unit_id, is_anonymous) \
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(building_id)
    .bind(author_id)
    .bind(&input.title)
    .bind(&input.description)
    .bind(input.unit_id)
    .bind(input.is_anonymous)
    .fetch_one(&mut *tx)
    .await?;
    let id: Uuid = row.try_get("id")?;
    journal::emit(
        &mut *tx,
        &journal::Event::activity(
            "db::report",
            building_id,
            Some(author_id),
            journal::EntityType::Report,
            id,
            journal::Action::Created,
            None,
        ),
    )
    .await?;
    tx.commit().await?;

    let row = get(pool, id, building_id)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("created report not found")))?;
    Ok(row)
}

pub async fn update_status(
    pool: &PgPool,
    id: Uuid,
    building_id: Uuid,
    status: &str,
    actor_id: Option<Uuid>,
) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    let old_status: Option<String> = sqlx::query_scalar(
        "SELECT status::text FROM report WHERE id = $1 AND building_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(building_id)
    .fetch_optional(&mut *tx)
    .await?;
    let old_status = match old_status {
        None => return Err(AppError::NotFound),
        Some(s) => s,
    };
    let result = sqlx::query(
        "UPDATE report SET status = $3::text::report_status, updated_at = NOW() WHERE id = $1 AND building_id = $2",
    )
    .bind(id)
    .bind(building_id)
    .bind(status)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    if old_status != status {
        journal::emit(
            &mut *tx,
            &journal::Event::activity(
                "db::report",
                building_id,
                actor_id,
                journal::EntityType::Report,
                id,
                journal::Action::StatusChanged,
                Some(serde_json::json!({ "old_status": old_status, "new_status": status })),
            ),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn find_by_task_id(
    pool: &PgPool,
    task_id: Uuid,
    building_id: Uuid,
) -> AppResult<Option<ReportRow>> {
    let row = sqlx::query(BY_TASK_QUERY)
        .bind(task_id)
        .bind(building_id)
        .fetch_optional(pool)
        .await?;
    row.as_ref()
        .map(row_to_report)
        .transpose()
        .map_err(Into::into)
}

/// Converts a report into a task (EP-011-S03).
/// Returns 404 if the report does not exist in the building.
/// Returns 409 Conflict if the report was already converted (task_id IS NOT NULL).
/// On success: inserts a task, links it back to the report via task_id, and returns the task UUID.
pub async fn convert_to_task(
    pool: &PgPool,
    report_id: Uuid,
    building_id: Uuid,
    created_by: Uuid,
    priority: &str,
) -> AppResult<Uuid> {
    let mut tx = pool.begin().await?;

    let existing: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT task_id FROM report WHERE id = $1 AND building_id = $2")
            .bind(report_id)
            .bind(building_id)
            .fetch_optional(&mut *tx)
            .await?;

    match existing {
        None => return Err(AppError::NotFound),
        Some(Some(_)) => {
            return Err(AppError::conflict_code(
                "errors.reports.already_converted_to_task",
            ));
        }
        Some(None) => {}
    }

    let report_row =
        sqlx::query("SELECT title, description FROM report WHERE id = $1 AND building_id = $2")
            .bind(report_id)
            .bind(building_id)
            .fetch_one(&mut *tx)
            .await?;
    let title: String = report_row.try_get("title")?;
    let description: Option<String> = report_row.try_get("description")?;

    let row = sqlx::query(
        r#"INSERT INTO task (building_id, title, description, priority, created_by)
           VALUES ($1, $2, $3, $4::text::task_priority, $5)
           RETURNING id"#,
    )
    .bind(building_id)
    .bind(&title)
    .bind(&description)
    .bind(priority)
    .bind(created_by)
    .fetch_one(&mut *tx)
    .await?;
    let task_id: Uuid = row.try_get("id")?;

    sqlx::query(
        "UPDATE report SET task_id = $3, status = $4::text::report_status, updated_at = NOW() \
         WHERE id = $1 AND building_id = $2",
    )
    .bind(report_id)
    .bind(building_id)
    .bind(task_id)
    .bind(STATUS_IN_PROGRESS)
    .execute(&mut *tx)
    .await?;

    journal::emit(
        &mut *tx,
        &journal::Event::activity(
            "db::report",
            building_id,
            Some(created_by),
            journal::EntityType::Report,
            report_id,
            journal::Action::ConvertedToTask,
            Some(serde_json::json!({ "task_id": task_id })),
        ),
    )
    .await?;
    journal::emit(
        &mut *tx,
        &journal::Event::activity(
            "db::report",
            building_id,
            Some(created_by),
            journal::EntityType::Task,
            task_id,
            journal::Action::Created,
            Some(serde_json::json!({ "source_report_id": report_id })),
        ),
    )
    .await?;

    tx.commit().await?;

    Ok(task_id)
}

pub async fn close_linked_to_task(
    conn: &mut sqlx::PgConnection,
    task_id: Uuid,
    building_id: Uuid,
    actor_id: Option<Uuid>,
) -> AppResult<()> {
    let old: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, status::text FROM report \
         WHERE task_id = $1 AND building_id = $2 AND status != $3::text::report_status",
    )
    .bind(task_id)
    .bind(building_id)
    .bind(STATUS_CLOSED)
    .fetch_optional(&mut *conn)
    .await?;

    let result = sqlx::query(
        "UPDATE report
         SET status = $3::text::report_status, updated_at = NOW()
         WHERE task_id = $1 AND building_id = $2 AND status != $3::text::report_status",
    )
    .bind(task_id)
    .bind(building_id)
    .bind(STATUS_CLOSED)
    .execute(&mut *conn)
    .await?;

    if result.rows_affected() > 0
        && let Some((report_id, old_status)) = old
    {
        journal::emit(
            &mut *conn,
            &journal::Event::activity(
                "db::report",
                building_id,
                actor_id,
                journal::EntityType::Report,
                report_id,
                journal::Action::StatusChanged,
                Some(serde_json::json!({ "old_status": old_status, "new_status": STATUS_CLOSED })),
            ),
        )
        .await?;
    }
    Ok(())
}

#[derive(Debug, serde::Deserialize)]
pub struct UpdateReportInput {
    pub title: String,
    pub description: Option<String>,
    pub unit_id: Option<Uuid>,
}

pub async fn update(
    pool: &PgPool,
    id: Uuid,
    building_id: Uuid,
    input: UpdateReportInput,
    actor_id: Option<Uuid>,
) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    let old: Option<(String, Option<String>, Option<Uuid>)> = sqlx::query_as(
        "SELECT title, description, unit_id FROM report WHERE id = $1 AND building_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(building_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (old_title, old_description, old_unit_id) = match old {
        None => return Err(AppError::NotFound),
        Some(values) => values,
    };

    let result = sqlx::query(
        "UPDATE report SET title = $3, description = $4, unit_id = $5, updated_at = NOW() \
         WHERE id = $1 AND building_id = $2",
    )
    .bind(id)
    .bind(building_id)
    .bind(&input.title)
    .bind(&input.description)
    .bind(input.unit_id)
    .execute(&mut *tx)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }

    let mut changed = serde_json::Map::new();
    if old_title != input.title {
        changed.insert("old_title".into(), serde_json::json!(old_title));
        changed.insert("new_title".into(), serde_json::json!(input.title));
    }
    // The description text never enters the append-only frise: the timeline only
    // needs to say it changed, and a free-text body would outlive any erasure.
    if old_description != input.description {
        changed.insert("description_changed".into(), serde_json::json!(true));
    }
    if old_unit_id != input.unit_id {
        changed.insert("old_unit_id".into(), serde_json::json!(old_unit_id));
        changed.insert("new_unit_id".into(), serde_json::json!(input.unit_id));
    }
    if !changed.is_empty() {
        journal::emit(
            &mut *tx,
            &journal::Event::activity(
                "db::report",
                building_id,
                actor_id,
                journal::EntityType::Report,
                id,
                journal::Action::Updated,
                Some(serde_json::Value::Object(changed)),
            ),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn delete(
    pool: &PgPool,
    id: Uuid,
    building_id: Uuid,
    actor_id: Option<Uuid>,
) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    let linked_document_ids = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT rd.document_id
        FROM report_document rd
        JOIN report r ON r.id = rd.report_id
        WHERE rd.report_id = $1 AND r.building_id = $2
        "#,
    )
    .bind(id)
    .bind(building_id)
    .fetch_all(&mut *tx)
    .await?;

    let result = sqlx::query("DELETE FROM report WHERE id = $1 AND building_id = $2")
        .bind(id)
        .bind(building_id)
        .execute(&mut *tx)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }

    journal::emit(
        &mut *tx,
        &journal::Event::activity(
            "db::report",
            building_id,
            actor_id,
            journal::EntityType::Report,
            id,
            journal::Action::Deleted,
            Some(serde_json::json!({ "deleted": true })),
        ),
    )
    .await?;

    crate::db::document::delete_orphaned_tx(&mut tx, &linked_document_ids, building_id).await?;
    tx.commit().await?;
    Ok(())
}

/// List documents attached to a report (id, original_name, mime_type, size_bytes, created_at).
pub async fn list_documents(
    pool: &PgPool,
    report_id: Uuid,
    building_id: Uuid,
) -> AppResult<Vec<serde_json::Value>> {
    let rows = sqlx::query(
        r#"SELECT d.id, d.original_name, d.mime_type, d.size_bytes, d.created_at
           FROM report_document rd
           JOIN document d ON d.id = rd.document_id AND d.building_id = $2
           WHERE rd.report_id = $1 AND d.deleted_at IS NULL
           ORDER BY d.created_at ASC"#,
    )
    .bind(report_id)
    .bind(building_id)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| {
            serde_json::json!({
                "id": r.try_get::<Uuid, _>("id").unwrap_or_default(),
                "original_name": r.try_get::<String, _>("original_name").unwrap_or_default(),
                "mime_type": r.try_get::<String, _>("mime_type").unwrap_or_default(),
                "size_bytes": r.try_get::<i64, _>("size_bytes").unwrap_or_default(),
                "created_at": r.try_get::<DateTime<Utc>, _>("created_at").unwrap_or_default(),
            })
        })
        .collect())
}

/// Attach an existing document to a report.
/// Verifies both the report and the document belong to the building before linking.
/// Returns false when either does not exist.
pub async fn attach_document(
    pool: &PgPool,
    report_id: Uuid,
    document_id: Uuid,
    building_id: Uuid,
    actor_id: Option<Uuid>,
) -> AppResult<bool> {
    crate::db::document::link_to_entity(
        pool,
        journal::EntityType::Report,
        report_id,
        building_id,
        document_id,
        actor_id,
    )
    .await
}

/// Detach a document from a report.
/// Scoped to the building. Returns false if the link did not exist.
pub async fn detach_document(
    pool: &PgPool,
    report_id: Uuid,
    document_id: Uuid,
    building_id: Uuid,
    actor_id: Option<Uuid>,
) -> AppResult<bool> {
    let mut tx = pool.begin().await?;
    let result = sqlx::query(
        r#"DELETE FROM report_document rd
           USING report r
           WHERE rd.report_id = $1
             AND rd.document_id = $2
             AND r.id = rd.report_id
             AND r.building_id = $3"#,
    )
    .bind(report_id)
    .bind(document_id)
    .bind(building_id)
    .execute(&mut *tx)
    .await?;

    let detached = result.rows_affected() > 0;
    if detached {
        journal::emit(
            &mut *tx,
            &journal::Event::activity(
                "db::report",
                building_id,
                actor_id,
                journal::EntityType::Report,
                report_id,
                journal::Action::DocumentDetached,
                Some(serde_json::json!({ "document_id": document_id })),
            ),
        )
        .await?;
    }
    tx.commit().await?;
    Ok(detached)
}

/// Comment row enriched with author name (JOIN user_account).
/// Append-only: never updated nor deleted (cascade on report delete only).
#[derive(Debug, Serialize)]
pub struct ReportCommentRow {
    pub id: Uuid,
    pub report_id: Uuid,
    pub author_id: Uuid,
    pub author_first_name: String,
    pub author_last_name: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

/// Inserts a comment after verifying the report belongs to the building.
/// Returns NotFound if the report doesn't exist in this building.
pub async fn add_comment(
    pool: &PgPool,
    report_id: Uuid,
    building_id: Uuid,
    author_id: Uuid,
    body: &str,
) -> AppResult<ReportCommentRow> {
    let mut tx = pool.begin().await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM report WHERE id = $1 AND building_id = $2)",
    )
    .bind(report_id)
    .bind(building_id)
    .fetch_one(&mut *tx)
    .await?;
    if !exists {
        return Err(AppError::NotFound);
    }

    let row = sqlx::query(
        r#"INSERT INTO report_comment (report_id, author_id, body)
           VALUES ($1, $2, $3)
           RETURNING id, report_id, author_id, body, created_at"#,
    )
    .bind(report_id)
    .bind(author_id)
    .bind(body.trim())
    .fetch_one(&mut *tx)
    .await?;
    let comment_id: Uuid = row.try_get("id")?;

    // Only the comment id reaches the payload: the actor is already the event
    // author, and repeating an id that survives anonymisation would let the
    // timeline re-identify a reporter whose name was erased.
    journal::emit(
        &mut *tx,
        &journal::Event::activity(
            "db::report",
            building_id,
            Some(author_id),
            journal::EntityType::Report,
            report_id,
            journal::Action::CommentAdded,
            Some(serde_json::json!({ "comment_id": comment_id })),
        ),
    )
    .await?;
    tx.commit().await?;

    let author_row = sqlx::query("SELECT first_name, last_name FROM user_account WHERE id = $1")
        .bind(author_id)
        .fetch_one(pool)
        .await?;
    let author_first_name: String = author_row.try_get("first_name")?;
    let author_last_name: String = author_row.try_get("last_name")?;

    Ok(ReportCommentRow {
        id: comment_id,
        report_id,
        author_id,
        author_first_name,
        author_last_name,
        body: row.try_get("body")?,
        created_at: row.try_get("created_at")?,
    })
}

/// Lists comments chronologically (oldest first), scoped to the building via the
/// report join (a report of another building yields an empty list).
pub async fn list_comments(
    pool: &PgPool,
    report_id: Uuid,
    building_id: Uuid,
) -> AppResult<Vec<ReportCommentRow>> {
    let rows = sqlx::query(
        r#"SELECT c.id, c.report_id, c.author_id,
                  u.first_name AS author_first_name, u.last_name AS author_last_name,
                  c.body, c.created_at
           FROM report_comment c
           JOIN user_account u ON u.id = c.author_id
           JOIN report r ON r.id = c.report_id AND r.building_id = $2
           WHERE c.report_id = $1
           ORDER BY c.created_at ASC"#,
    )
    .bind(report_id)
    .bind(building_id)
    .fetch_all(pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(ReportCommentRow {
                id: row.try_get("id")?,
                report_id: row.try_get("report_id")?,
                author_id: row.try_get("author_id")?,
                author_first_name: row.try_get("author_first_name")?,
                author_last_name: row.try_get("author_last_name")?,
                body: row.try_get("body")?,
                created_at: row.try_get("created_at")?,
            })
        })
        .collect()
}
