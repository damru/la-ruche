//! Single capture point for application events (ADR-013).
//!
//! Every journal row produced by the backend goes through [`emit`]: the
//! `(EntityType, Action)` pair is the closed catalogue, [`route`] is the only
//! place that decides which journals receive it. Adding a journal later is a
//! new sink; moving a couple to another journal is one line in [`route`],
//! never an edit in a call site.

use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::errors::AppResult;

/// Entities that can produce journal rows. The string is the value stored in
/// `audit_log.entity_type` / `activity_log.entity_type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityType {
    AllocationKey,
    Budget,
    BudgetLine,
    WorksFund,
    VendorContract,
    Document,
    Task,
    Report,
    UserAccount,
    Assembly,
    Resolution,
    GovernanceMandate,
    JudicialProceeding,
    FormalNotice,
}

impl EntityType {
    pub fn as_str(self) -> &'static str {
        match self {
            EntityType::AllocationKey => "allocation_key",
            EntityType::Budget => "budget",
            EntityType::BudgetLine => "budget_line",
            EntityType::WorksFund => "works_fund",
            EntityType::VendorContract => "vendor_contract",
            EntityType::Document => "document",
            EntityType::Task => "task",
            EntityType::Report => "report",
            EntityType::UserAccount => "user_account",
            EntityType::Assembly => "assembly",
            EntityType::Resolution => "resolution",
            EntityType::GovernanceMandate => "governance_mandate",
            EntityType::JudicialProceeding => "judicial_proceeding",
            EntityType::FormalNotice => "formal_notice",
        }
    }

    /// Every variant, so the routing test can walk the whole catalogue.
    pub const ALL: &'static [EntityType] = &[
        EntityType::AllocationKey,
        EntityType::Budget,
        EntityType::BudgetLine,
        EntityType::WorksFund,
        EntityType::VendorContract,
        EntityType::Document,
        EntityType::Task,
        EntityType::Report,
        EntityType::UserAccount,
        EntityType::Assembly,
        EntityType::Resolution,
        EntityType::GovernanceMandate,
        EntityType::JudicialProceeding,
        EntityType::FormalNotice,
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
    Call,
    Start,
    Close,
    Vote,
    Sign,
    ShareSet,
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
    Updated,
    Deleted,
    CommentAdded,
    DocumentDetached,
    LinkRevoked,
    RoleChange,
    Anonymize,
    Deactivate,
    Reactivate,
    Accept,
    Invite,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Action::Create => "CREATE",
            Action::Update => "UPDATE",
            Action::Delete => "DELETE",
            Action::Call => "CALL",
            Action::Start => "START",
            Action::Close => "CLOSE",
            Action::Vote => "VOTE",
            Action::Sign => "SIGN",
            Action::ShareSet => "SHARE_SET",
            Action::Created => "created",
            Action::StatusChanged => "status_changed",
            Action::PhotoAdded => "photo_added",
            Action::ConvertedToTask => "converted_to_task",
            Action::AssigneeChanged => "assignee_changed",
            Action::ContractorAssigned => "contractor_assigned",
            Action::VendorLinkGenerated => "vendor_link_generated",
            Action::DocumentUploaded => "document_uploaded",
            Action::VendorSubmissionReceived => "vendor_submission_received",
            Action::Closed => "closed",
            Action::Updated => "updated",
            Action::Deleted => "deleted",
            Action::CommentAdded => "comment_added",
            Action::DocumentDetached => "document_detached",
            Action::LinkRevoked => "link_revoked",
            Action::RoleChange => "ROLE_CHANGE",
            Action::Anonymize => "ANONYMIZE",
            Action::Deactivate => "DEACTIVATE",
            Action::Reactivate => "REACTIVATE",
            Action::Accept => "ACCEPT",
            Action::Invite => "INVITE",
        }
    }

    /// The action and payload of a status transition: closing a task is the
    /// only case that gets its own action and a reduced payload, every other
    /// transition is a `status_changed` carrying both statuses.
    pub fn status_change(old_status: &str, new_status: &str) -> (Action, Option<Value>) {
        if new_status == "closed" {
            (
                Action::Closed,
                Some(serde_json::json!({ "old_status": old_status })),
            )
        } else {
            (
                Action::StatusChanged,
                Some(serde_json::json!({ "old_status": old_status, "new_status": new_status })),
            )
        }
    }

    /// Actions whose existence leaks personal or contractual detail: only
    /// manager / board_member may read them in a timeline.
    pub fn is_sensitive(self) -> bool {
        matches!(
            self,
            Action::AssigneeChanged | Action::VendorLinkGenerated | Action::CommentAdded
        )
    }

    /// Edits carry no readable content for a resident: the detail lives in the
    /// full journal, not in the frise they scroll. Manager and board still see
    /// them, which is why this shares the restricted-role rule with `is_sensitive`.
    pub fn is_staff_only(self) -> bool {
        matches!(self, Action::Updated)
    }

    /// Reverse of [`Action::as_str`], for the read paths that receive the
    /// stored string and must apply the same visibility rules.
    pub fn parse(action: &str) -> Option<Action> {
        Action::ALL
            .iter()
            .copied()
            .find(|candidate| candidate.as_str() == action)
    }

    pub const ALL: &'static [Action] = &[
        Action::Create,
        Action::Update,
        Action::Delete,
        Action::Call,
        Action::Start,
        Action::Close,
        Action::Vote,
        Action::Sign,
        Action::ShareSet,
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
        Action::Updated,
        Action::Deleted,
        Action::CommentAdded,
        Action::DocumentDetached,
        Action::LinkRevoked,
        Action::RoleChange,
        Action::Anonymize,
        Action::Deactivate,
        Action::Reactivate,
        Action::Accept,
        Action::Invite,
    ];
}

/// A destination journal. `Audit` is strict (ADR-009: a failed probative write
/// aborts the mutation); `Activity` is lenient (ADR-013 §3: a failed projection
/// is logged and contained in a savepoint, the mutation survives —
/// recoverability depends on a transactional outbox that does not exist yet).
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
    pub building_id: Uuid,
    pub actor: Option<Uuid>,
    pub entity_type: EntityType,
    pub entity_id: Uuid,
    pub action: Action,
    /// Projection payload (`activity_log.payload`). Redacted by [`redact`]
    /// before it reaches the sink, so a token can never land in a journal.
    pub payload: Option<Value>,
    /// Probative diff (`audit_log.old_values` / `new_values`).
    pub old_values: Option<Value>,
    pub new_values: Option<Value>,
    pub source: &'static str,
}

impl Event {
    /// Probative event: the diff is the payload, and only the audit journal
    /// can receive it.
    #[allow(clippy::too_many_arguments)]
    pub fn audit(
        source: &'static str,
        building_id: Uuid,
        actor: Option<Uuid>,
        entity_type: EntityType,
        entity_id: Uuid,
        action: Action,
        old_values: Option<Value>,
        new_values: Option<Value>,
    ) -> Self {
        Self::new(
            source,
            building_id,
            actor,
            entity_type,
            entity_id,
            action,
            None,
            old_values,
            new_values,
        )
    }

    /// Lifecycle event: the payload is the projection, and no probative diff
    /// exists for it.
    pub fn activity(
        source: &'static str,
        building_id: Uuid,
        actor: Option<Uuid>,
        entity_type: EntityType,
        entity_id: Uuid,
        action: Action,
        payload: Option<Value>,
    ) -> Self {
        Self::new(
            source,
            building_id,
            actor,
            entity_type,
            entity_id,
            action,
            payload,
            None,
            None,
        )
    }

    fn new(
        source: &'static str,
        building_id: Uuid,
        actor: Option<Uuid>,
        entity_type: EntityType,
        entity_id: Uuid,
        action: Action,
        payload: Option<Value>,
        old_values: Option<Value>,
        new_values: Option<Value>,
    ) -> Self {
        Self {
            building_id,
            actor,
            entity_type,
            entity_id,
            action,
            payload,
            old_values,
            new_values,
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
        (E::AllocationKey, A::Create) => &[Audit],
        (E::AllocationKey, A::Update) => &[Audit],
        (E::AllocationKey, A::Delete) => &[Audit],
        (E::AllocationKey, A::ShareSet) => &[Audit],
        (E::Budget, A::Create) => &[Audit],
        (E::Budget, A::Update) => &[Audit],
        (E::WorksFund, A::Update) => &[Audit],
        (E::BudgetLine, A::Create) => &[Audit],
        (E::BudgetLine, A::Update) => &[Audit],
        (E::BudgetLine, A::Delete) => &[Audit],
        (E::VendorContract, A::Update) => &[Audit],
        (E::Document, A::Update) => &[Audit],
        (E::Task, A::Created) => &[Activity],
        (E::Task, A::StatusChanged) => &[Activity],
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
        (E::Report, A::Updated) => &[Activity],
        (E::Report, A::Deleted) => &[Activity],
        (E::Report, A::CommentAdded) => &[Activity],
        (E::Report, A::DocumentDetached) => &[Activity],
        (E::Task, A::Deleted) => &[Activity],
        (E::Task, A::LinkRevoked) => &[Activity],
        (E::Task, A::Updated) => &[Activity],
        (E::UserAccount, A::Create) => &[Audit],
        (E::UserAccount, A::Update) => &[Audit],
        (E::UserAccount, A::RoleChange) => &[Audit],
        (E::UserAccount, A::Anonymize) => &[Audit],
        (E::UserAccount, A::Deactivate) => &[Audit],
        (E::UserAccount, A::Reactivate) => &[Audit],
        (E::UserAccount, A::Accept) => &[Audit],
        (E::UserAccount, A::Invite) => &[Audit],
        (E::Assembly, A::Create) => &[Audit],
        (E::Assembly, A::Update) => &[Audit],
        (E::Assembly, A::Delete) => &[Audit],
        (E::Assembly, A::Call) => &[Audit],
        (E::Assembly, A::Start) => &[Audit],
        (E::Assembly, A::Close) => &[Audit],
        (E::Assembly, A::Sign) => &[Audit],
        (E::Resolution, A::Create) => &[Audit],
        (E::Resolution, A::Update) => &[Audit],
        (E::Resolution, A::Delete) => &[Audit],
        (E::Resolution, A::Vote) => &[Audit],
        (E::GovernanceMandate, A::Create) => &[Audit],
        (E::GovernanceMandate, A::Update) => &[Audit],
        (E::GovernanceMandate, A::Delete) => &[Audit],
        (E::JudicialProceeding, A::Create) => &[Audit],
        (E::JudicialProceeding, A::Update) => &[Audit],
        (E::JudicialProceeding, A::Delete) => &[Audit],
        (E::FormalNotice, A::Create) => &[Audit],
        (E::FormalNotice, A::Update) => &[Audit],
        _ => &[],
    }
}

/// Journalled couple, so `emit` can be called on it without a runtime check.
pub fn is_journalled(entity_type: EntityType, action: Action) -> bool {
    !route(entity_type, action).is_empty()
}

/// Dispatches one event to every sink of its route, inside the caller's
/// transaction: a strict sink failure aborts the mutation, a lenient one is
/// rolled back to its savepoint and only logged.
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
        if sink.is_strict() {
            write_audit(conn, event).await?;
            continue;
        }
        sqlx::query("SAVEPOINT journal_lenient")
            .execute(&mut *conn)
            .await?;
        match write_activity(conn, event).await {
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

    Ok(())
}

/// Masks the values of the keys that must never reach a journal, at any depth.
pub fn redact(payload: Value) -> Value {
    const SECRET_KEYS: &[&str] = &[
        "token",
        "vendor_token",
        "access_token",
        "refresh_token",
        "secret",
        "password",
        "api_key",
    ];
    match payload {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| {
                    if SECRET_KEYS
                        .iter()
                        .any(|secret| key.eq_ignore_ascii_case(secret))
                    {
                        (key, Value::String("[REDACTED]".into()))
                    } else {
                        (key, redact(value))
                    }
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(redact).collect()),
        other => other,
    }
}

async fn write_audit(conn: &mut PgConnection, event: &Event) -> AppResult<()> {
    sqlx::query(
        r#"INSERT INTO audit_log
               (building_id, entity_type, entity_id, operation, changed_by, old_values, new_values)
           VALUES ($1, $2, $3, $4, $5, $6, $7)"#,
    )
    .bind(event.building_id)
    .bind(event.entity_type.as_str())
    .bind(event.entity_id)
    .bind(event.action.as_str())
    .bind(event.actor)
    .bind(event.old_values.clone())
    .bind(event.new_values.clone())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn write_activity(conn: &mut PgConnection, event: &Event) -> AppResult<()> {
    let payload = event.payload.clone().map(redact);
    sqlx::query(
        "INSERT INTO activity_log (building_id, entity_type, entity_id, action, actor_id, payload) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(event.building_id)
    .bind(event.entity_type.as_str())
    .bind(event.entity_id)
    .bind(event.action.as_str())
    .bind(event.actor)
    .bind(payload)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exact sentence of the routing table, entity by entity. Adding or
    /// removing a route must be reflected here: the table is the contract, and
    /// a couple missing from it is a compile-time decision, never a silent
    /// no-op at the call site.
    /// Every `Action` must be listed here; the match has no catch-all so a new
    /// variant breaks the build instead of slipping past the routing test.
    fn catalogue_is_complete(action: Action) {
        match action {
            Action::Create
            | Action::Update
            | Action::Delete
            | Action::Call
            | Action::Start
            | Action::Close
            | Action::Vote
            | Action::Sign
            | Action::ShareSet
            | Action::Created
            | Action::StatusChanged
            | Action::PhotoAdded
            | Action::ConvertedToTask
            | Action::AssigneeChanged
            | Action::ContractorAssigned
            | Action::VendorLinkGenerated
            | Action::DocumentUploaded
            | Action::VendorSubmissionReceived
            | Action::Closed
            | Action::Updated
            | Action::Deleted
            | Action::CommentAdded
            | Action::DocumentDetached
            | Action::LinkRevoked
            | Action::RoleChange
            | Action::Anonymize
            | Action::Deactivate
            | Action::Reactivate
            | Action::Accept
            | Action::Invite => {}
        }
    }

    fn routed_actions(entity_type: EntityType) -> Vec<&'static str> {
        Action::ALL
            .iter()
            .filter(|action| is_journalled(entity_type, **action))
            .map(|action| action.as_str())
            .collect()
    }

    #[test]
    fn routing_table_is_the_declared_one() {
        for action in Action::ALL {
            catalogue_is_complete(*action);
        }
        assert_eq!(
            routed_actions(EntityType::AllocationKey),
            vec!["CREATE", "UPDATE", "DELETE", "SHARE_SET"]
        );
        assert_eq!(routed_actions(EntityType::Budget), vec!["CREATE", "UPDATE"]);
        assert_eq!(
            routed_actions(EntityType::BudgetLine),
            vec!["CREATE", "UPDATE", "DELETE"]
        );
        assert_eq!(routed_actions(EntityType::WorksFund), vec!["UPDATE"]);
        assert_eq!(routed_actions(EntityType::VendorContract), vec!["UPDATE"]);
        assert_eq!(routed_actions(EntityType::Document), vec!["UPDATE"]);
        assert_eq!(
            routed_actions(EntityType::Task),
            vec![
                "created",
                "status_changed",
                "assignee_changed",
                "contractor_assigned",
                "vendor_link_generated",
                "document_uploaded",
                "vendor_submission_received",
                "closed",
                "updated",
                "deleted",
                "link_revoked",
            ]
        );
        assert_eq!(
            routed_actions(EntityType::Report),
            vec![
                "created",
                "status_changed",
                "photo_added",
                "converted_to_task",
                "updated",
                "deleted",
                "comment_added",
                "document_detached",
            ]
        );
        assert_eq!(
            routed_actions(EntityType::UserAccount),
            vec![
                "CREATE",
                "UPDATE",
                "ROLE_CHANGE",
                "ANONYMIZE",
                "DEACTIVATE",
                "REACTIVATE",
                "ACCEPT",
                "INVITE",
            ]
        );
        assert_eq!(
            routed_actions(EntityType::Assembly),
            vec![
                "CREATE", "UPDATE", "DELETE", "CALL", "START", "CLOSE", "SIGN"
            ]
        );
        assert_eq!(
            routed_actions(EntityType::Resolution),
            vec!["CREATE", "UPDATE", "DELETE", "VOTE"]
        );
        assert_eq!(
            routed_actions(EntityType::GovernanceMandate),
            vec!["CREATE", "UPDATE", "DELETE"]
        );
        assert_eq!(
            routed_actions(EntityType::JudicialProceeding),
            vec!["CREATE", "UPDATE", "DELETE"]
        );
        assert_eq!(
            routed_actions(EntityType::FormalNotice),
            vec!["CREATE", "UPDATE"]
        );
    }

    #[test]
    fn every_action_is_routed_for_at_least_one_entity() {
        for action in Action::ALL {
            assert!(
                EntityType::ALL
                    .iter()
                    .any(|entity| is_journalled(*entity, *action)),
                "action {} is declared but never routed",
                action.as_str()
            );
        }
    }

    #[test]
    fn an_unrouted_couple_is_refused_not_dropped() {
        assert!(!is_journalled(EntityType::VendorContract, Action::Delete));
        assert!(route(EntityType::VendorContract, Action::Delete).is_empty());
    }

    #[test]
    fn every_route_reaches_a_journal() {
        assert_eq!(
            route(EntityType::Budget, Action::Update),
            &[Sink::Audit][..]
        );
        assert_eq!(
            route(EntityType::Task, Action::StatusChanged),
            &[Sink::Activity][..]
        );
    }

    #[test]
    fn redact_masks_secret_keys_at_any_depth() {
        let payload = serde_json::json!({
            "vendor_token": "abc",
            "nested": { "password": "p", "ok": 1 },
            "list": [{ "api_key": "k" }],
        });
        let redacted = redact(payload);
        assert_eq!(redacted["vendor_token"], "[REDACTED]");
        assert_eq!(redacted["nested"]["password"], "[REDACTED]");
        assert_eq!(redacted["nested"]["ok"], 1);
        assert_eq!(redacted["list"][0]["api_key"], "[REDACTED]");
    }

    #[test]
    fn stored_strings_match_the_existing_journals() {
        assert_eq!(Action::Update.as_str(), "UPDATE");
        assert_eq!(Action::ShareSet.as_str(), "SHARE_SET");
        assert_eq!(Action::StatusChanged.as_str(), "status_changed");
        assert_eq!(EntityType::VendorContract.as_str(), "vendor_contract");
        assert_eq!(EntityType::AllocationKey.as_str(), "allocation_key");
    }
}
