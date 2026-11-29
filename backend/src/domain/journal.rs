//! Single capture point for application events (ADR-013).
//!
//! Every journal row produced by the backend goes through [`emit`]: the
//! `(EntityType, Action)` pair is the closed catalogue, [`route`] is the only
//! place that decides which journals receive it. Adding a journal later is a
//! new sink; moving a couple to another journal is one line in [`route`],
//! never an edit in a call site.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{PgConnection, Postgres};
use uuid::Uuid;

use crate::{db::activity_log, db::audit, errors::AppResult};

/// Entities that can produce journal rows. The string is the value stored in
/// `audit_log.entity_type` / `activity_log.entity_type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityType {
    AllocationKey,
    Budget,
    BudgetLine,
    VendorContract,
    Document,
    Task,
    Report,
}

impl EntityType {
    pub fn as_str(self) -> &'static str {
        match self {
            EntityType::AllocationKey => "allocation_key",
            EntityType::Budget => "budget",
            EntityType::BudgetLine => "budget_line",
            EntityType::VendorContract => "vendor_contract",
            EntityType::Document => "document",
            EntityType::Task => "task",
            EntityType::Report => "report",
        }
    }

    /// Every variant, so the routing test can walk the whole catalogue.
    pub const ALL: &'static [EntityType] = &[
        EntityType::AllocationKey,
        EntityType::Budget,
        EntityType::BudgetLine,
        EntityType::VendorContract,
        EntityType::Document,
        EntityType::Task,
        EntityType::Report,
    ];
}

/// Actions stored verbatim in the journals. The vocabulary is the one already
/// written by the existing sites: upper case for the probative operations
/// (`audit_log.operation`), snake_case (or the legacy dotted form) for the
/// lifecycle actions (`activity_log.action`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Create,
    Update,
    Delete,
    AllocationKeyCreated,
    AllocationKeyUpdated,
    AllocationKeyDeleted,
    AllocationKeyShareSet,
    Created,
    StatusChanged,
    PhotoAdded,
    ConvertedToTask,
    AssigneeChanged,
    ContractorAssigned,
    VendorLinkGenerated,
    DocumentUploaded,
    VendorSubmissionReceived,
    Closed,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Action::Create => "CREATE",
            Action::Update => "UPDATE",
            Action::Delete => "DELETE",
            Action::AllocationKeyCreated => "allocation_key.created",
            Action::AllocationKeyUpdated => "allocation_key.updated",
            Action::AllocationKeyDeleted => "allocation_key.deleted",
            Action::AllocationKeyShareSet => "allocation_key.share_set",
            Action::Created => activity_log::actions::CREATED,
            Action::StatusChanged => activity_log::actions::STATUS_CHANGED,
            Action::PhotoAdded => activity_log::actions::PHOTO_ADDED,
            Action::ConvertedToTask => activity_log::actions::CONVERTED_TO_TASK,
            Action::AssigneeChanged => activity_log::actions::ASSIGNEE_CHANGED,
            Action::ContractorAssigned => activity_log::actions::CONTRACTOR_ASSIGNED,
            Action::VendorLinkGenerated => activity_log::actions::VENDOR_LINK_GENERATED,
            Action::DocumentUploaded => activity_log::actions::DOCUMENT_UPLOADED,
            Action::VendorSubmissionReceived => activity_log::actions::VENDOR_SUBMISSION_RECEIVED,
            Action::Closed => activity_log::actions::CLOSED,
        }
    }

    pub const ALL: &'static [Action] = &[
        Action::Create,
        Action::Update,
        Action::Delete,
        Action::AllocationKeyCreated,
        Action::AllocationKeyUpdated,
        Action::AllocationKeyDeleted,
        Action::AllocationKeyShareSet,
        Action::Created,
        Action::StatusChanged,
        Action::PhotoAdded,
        Action::ConvertedToTask,
        Action::AssigneeChanged,
        Action::ContractorAssigned,
        Action::VendorLinkGenerated,
        Action::DocumentUploaded,
        Action::VendorSubmissionReceived,
        Action::Closed,
    ];
}

/// A destination journal. `Audit` is strict (a failure aborts the mutation),
/// `Activity` is lenient (a failure is logged and rolled back to its
/// savepoint, the mutation survives).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sink {
    Audit,
    Activity,
}

impl Sink {
    fn is_strict(self) -> bool {
        matches!(self, Sink::Audit)
    }
}

/// One captured event, before dispatch.
#[derive(Debug, Clone)]
pub struct Event {
    pub event_id: Uuid,
    pub occurred_at: DateTime<Utc>,
    pub building_id: Uuid,
    pub actor: Option<Uuid>,
    pub entity_type: EntityType,
    pub entity_id: Uuid,
    pub action: Action,
    /// Projection payload (`activity_log.payload`), never a secret.
    pub payload: Value,
    /// Probative diff (`audit_log.old_values` / `new_values`).
    pub old_values: Option<Value>,
    pub new_values: Option<Value>,
    pub correlation_id: Uuid,
    pub source: &'static str,
}

impl Event {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        building_id: Uuid,
        entity_type: EntityType,
        entity_id: Uuid,
        action: Action,
        actor: Option<Uuid>,
        payload: Value,
        old_values: Option<Value>,
        new_values: Option<Value>,
        source: &'static str,
    ) -> Self {
        Self {
            event_id: Uuid::new_v4(),
            occurred_at: Utc::now(),
            building_id,
            actor,
            entity_type,
            entity_id,
            action,
            payload,
            old_values,
            new_values,
            correlation_id: Uuid::new_v4(),
            source,
        }
    }
}

/// Routing table: the single decision point. An empty slice means the couple
/// is declared as not journalled — `emit` refuses it instead of dropping it
/// silently, and the exhaustiveness test walks the whole cartesian product.
pub fn route(entity_type: EntityType, action: Action) -> &'static [Sink] {
    use Action as A;
    use EntityType as E;
    use Sink::{Activity, Audit};

    match (entity_type, action) {
        (E::AllocationKey, A::AllocationKeyCreated) => &[Audit],
        (E::AllocationKey, A::AllocationKeyUpdated) => &[Audit],
        (E::AllocationKey, A::AllocationKeyDeleted) => &[Audit],
        (E::AllocationKey, A::AllocationKeyShareSet) => &[Audit],
        (E::Budget, A::Create) => &[Audit],
        (E::Budget, A::Update) => &[Audit],
        (E::BudgetLine, A::Update) => &[Audit],
        (E::BudgetLine, A::Delete) => &[Audit],
        (E::VendorContract, A::Update) => &[Audit],
        (E::Document, A::Update) => &[Audit],
        (E::Task, A::Created) => &[Activity],
        (E::Task, A::StatusChanged) => &[Activity],
        (E::Task, A::PhotoAdded) => &[Activity],
        (E::Task, A::AssigneeChanged) => &[Activity],
        (E::Task, A::ContractorAssigned) => &[Activity],
        (E::Task, A::VendorLinkGenerated) => &[Activity],
        (E::Task, A::DocumentUploaded) => &[Activity],
        (E::Task, A::VendorSubmissionReceived) => &[Activity],
        (E::Task, A::Closed) => &[Activity],
        (E::Report, A::Created) => &[Activity],
        (E::Report, A::StatusChanged) => &[Activity],
        (E::Report, A::PhotoAdded) => &[Activity],
        (E::Report, A::ConvertedToTask) => &[Activity],
        _ => &[],
    }
}

/// Journalled couple, so `emit` can be called on it without a runtime check.
pub fn is_journalled(entity_type: EntityType, action: Action) -> bool {
    !route(entity_type, action).is_empty()
}

/// Dispatches one event to every sink of its route, inside the caller's
/// transaction: a strict sink failure aborts the mutation, a lenient one is
/// contained in a savepoint.
pub async fn emit(conn: &mut PgConnection, event: &Event) -> AppResult<()> {
    let sinks = route(event.entity_type, event.action);
    if sinks.is_empty() {
        return Err(crate::errors::AppError::Internal(anyhow::anyhow!(
            "journal: journalled event ({}, {}) has no route, emitted from {}",
            event.entity_type.as_str(),
            event.action.as_str(),
            event.source
        )));
    }

    for sink in sinks {
        match sink {
            Sink::Audit => write_audit(&mut *conn, event).await?,
            Sink::Activity => {
                sqlx::query("SAVEPOINT journal_lenient")
                    .execute(&mut *conn)
                    .await?;
                match write_activity(&mut *conn, event).await {
                    Ok(()) => {
                        sqlx::query("RELEASE SAVEPOINT journal_lenient")
                            .execute(&mut *conn)
                            .await?;
                    }
                    Err(err) => {
                        tracing::warn!(
                            entity = event.entity_type.as_str(),
                            action = event.action.as_str(),
                            source = event.source,
                            error = %err,
                            "journal: lenient sink failed, rolled back to savepoint"
                        );
                        sqlx::query("ROLLBACK TO SAVEPOINT journal_lenient")
                            .execute(&mut *conn)
                            .await?;
                    }
                }
            }
        }
    }

    Ok(())
}

/// Post-commit best-effort dispatch. Refuses any event routed to a strict
/// sink: a probative row is never written outside the mutation's transaction.
pub async fn emit_after_commit<'e, E>(executor: E, event: &Event) -> AppResult<()>
where
    E: sqlx::Executor<'e, Database = Postgres> + Copy,
{
    let sinks = route(event.entity_type, event.action);
    if sinks.iter().any(|sink| sink.is_strict()) {
        return Err(crate::errors::AppError::Internal(anyhow::anyhow!(
            "journal: strict-routed event ({}, {}) cannot be emitted after commit",
            event.entity_type.as_str(),
            event.action.as_str()
        )));
    }
    for sink in sinks {
        if *sink == Sink::Activity
            && let Err(err) = write_activity(executor, event).await
        {
            tracing::warn!(
                entity = event.entity_type.as_str(),
                action = event.action.as_str(),
                error = %err,
                "journal: post-commit sink failed, mutation kept"
            );
        }
    }
    Ok(())
}

async fn write_audit<'e, E>(executor: E, event: &Event) -> AppResult<()>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    audit::insert(
        executor,
        audit::NewAuditEntry {
            building_id: event.building_id,
            entity_type: event.entity_type.as_str(),
            entity_id: event.entity_id,
            operation: event.action.as_str(),
            changed_by: event.actor,
            old_values: event.old_values.clone(),
            new_values: event.new_values.clone(),
        },
    )
    .await?;
    Ok(())
}

async fn write_activity<'e, E>(executor: E, event: &Event) -> AppResult<()>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    activity_log::insert(
        executor,
        event.building_id,
        event.entity_type.as_str(),
        event.entity_id,
        event.action.as_str(),
        event.actor,
        Some(event.payload.clone()),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exact sentence of the routing table, entity by entity. Adding or
    /// removing a route must be reflected here: the table is the contract, and
    /// a couple missing from it is a compile-time decision, never a silent
    /// no-op at the call site.
    fn routed_actions(entity_type: EntityType) -> Vec<&'static str> {
        Action::ALL
            .iter()
            .filter(|action| is_journalled(entity_type, **action))
            .map(|action| action.as_str())
            .collect()
    }

    #[test]
    fn routing_table_is_the_declared_one() {
        assert_eq!(
            routed_actions(EntityType::AllocationKey),
            vec![
                "allocation_key.created",
                "allocation_key.updated",
                "allocation_key.deleted",
                "allocation_key.share_set",
            ]
        );
        assert_eq!(routed_actions(EntityType::Budget), vec!["CREATE", "UPDATE"]);
        assert_eq!(
            routed_actions(EntityType::BudgetLine),
            vec!["UPDATE", "DELETE"]
        );
        assert_eq!(routed_actions(EntityType::VendorContract), vec!["UPDATE"]);
        assert_eq!(routed_actions(EntityType::Document), vec!["UPDATE"]);
        assert_eq!(
            routed_actions(EntityType::Task),
            vec![
                "created",
                "status_changed",
                "photo_added",
                "assignee_changed",
                "contractor_assigned",
                "vendor_link_generated",
                "document_uploaded",
                "vendor_submission_received",
                "closed",
            ]
        );
        assert_eq!(
            routed_actions(EntityType::Report),
            vec![
                "created",
                "status_changed",
                "photo_added",
                "converted_to_task",
            ]
        );
    }

    #[test]
    fn an_unrouted_couple_is_refused_not_dropped() {
        assert!(!is_journalled(EntityType::AllocationKey, Action::Update));
        assert!(route(EntityType::AllocationKey, Action::Update).is_empty());
    }

    #[test]
    fn audit_routing_is_strict_and_activity_is_lenient() {
        assert_eq!(
            route(EntityType::Budget, Action::Update),
            &[Sink::Audit][..]
        );
        assert!(route(EntityType::Budget, Action::Update)[0].is_strict());
        assert_eq!(
            route(EntityType::Task, Action::StatusChanged),
            &[Sink::Activity][..]
        );
        assert!(!route(EntityType::Task, Action::StatusChanged)[0].is_strict());
    }

    #[test]
    fn stored_strings_match_the_existing_journals() {
        assert_eq!(Action::Update.as_str(), "UPDATE");
        assert_eq!(
            Action::AllocationKeyShareSet.as_str(),
            "allocation_key.share_set"
        );
        assert_eq!(Action::StatusChanged.as_str(), "status_changed");
        assert_eq!(EntityType::VendorContract.as_str(), "vendor_contract");
        assert_eq!(EntityType::AllocationKey.as_str(), "allocation_key");
    }
}
