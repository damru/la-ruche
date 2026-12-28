//! Pattern-A immutability guards (ADR-009).
//!
//! Pure stateless functions — no DB access. Call `assert_mutable` before any
//! financial mutation in `domain/` or `db/` layers, never in handlers.

use crate::errors::{AppError, AppResult};

/// `general_meeting.status` values (PG enum `meeting_status`).
pub mod meeting_status {
    pub const DRAFT: &str = "draft";
    pub const CALLED: &str = "called";
    pub const ONGOING: &str = "ongoing";
    pub const CLOSED: &str = "closed";
}

/// `task.status` values (PG enum `task_status`).
pub mod task_status {
    pub const AWAITING_QUOTE: &str = "awaiting_quote";
    pub const QUOTE_RECEIVED: &str = "quote_received";
    pub const CLOSED: &str = "closed";
    pub const CANCELLED: &str = "cancelled";
}

/// PRD US-TP-012 (EP-007-S07): a task in quote phase can be taken back by the
/// manager, returning to `in_progress` without revoking the vendor token.
pub(crate) fn can_take_back(status: &str) -> bool {
    matches!(
        status,
        task_status::AWAITING_QUOTE | task_status::QUOTE_RECEIVED
    )
}

/// `levy_call.status` values (PG enum `levy_status`).
pub mod levy_status {
    pub const DRAFT: &str = "draft";
}

/// `vendor_contract.status` values (PG enum `contract_status`).
pub mod contract_status {
    pub const DRAFT: &str = "draft";
}

/// `budget.status` values (PG enum `budget_status`).
pub mod budget_status {
    pub const DRAFT: &str = "draft";
}

/// Synthetic status passed for transmitted claims (no `claim_status` value
/// corresponds — transmission is tracked by `transmitted_at IS NOT NULL`).
pub const CLAIM_TRANSMITTED: &str = "transmitted";

/// `resolution.status` values (PG enum `resolution_status`).
pub mod resolution_status {
    pub const PENDING: &str = "pending";
    pub const PASSED: &str = "passed";
    pub const REJECTED: &str = "rejected";
    pub const WITHDRAWN: &str = "withdrawn";
}

/// Pattern-A entities whose fields are frozen on a terminal state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entity {
    /// Frozen once `status != 'draft'` (i.e. issued / paid / overdue).
    LevyCall,
    /// Frozen once the parent assembly reaches `ongoing` or `closed`.
    Vote,
    /// Frozen once convoked.
    Resolution,
    /// Vote-time description patch, `ongoing` only.
    ResolutionVote,
    /// `completion_cost` / `closed_at` frozen when `status = 'closed'`.
    Task,
    /// Financial fields frozen once `transmitted_at IS NOT NULL` (pass "transmitted").
    Claim,
    /// All entries frozen (EP-018-S07 Pattern C); corrections use append-only correction entries.
    MaintenanceLog,
    /// Financial/legal fields (`amount`, `start_date`, `end_date`, `notice_days`,
    /// `contract_type`, `payment_frequency`, `auto_renewal`) frozen once
    /// `status != 'draft'`. Amended via `POST /contracts/{id}/amendments`
    /// (Pattern B, ADR-009, PRD Contrats fournisseurs §4).
    VendorContract,
    /// Budget and its lines are frozen once approved in AG: the budget becomes a
    /// legal act. Amended via `POST /budgets/{id}/rectificatif`
    /// (Pattern B, ADR-009, PRD Budget et charges §Immuabilité).
    Budget,
    /// Formal notice (mise en demeure, EP-004-S11): a legal act, append-only.
    /// Never mutable, never deletable; the only later write is linking a
    /// judicial proceeding, which does not touch the act's own fields.
    FormalNotice,
    /// Session-bound writable records (votes, attendance): writable only while
    /// the meeting is `ongoing`. Frozen forever once `closed` (LEGAL §11.1 —
    /// votes are legally immutable), and not yet open in `draft`/`called`.
    MeetingSession,
}

/// Returns `true` when the entity may still be mutated.
///
/// `status` semantics per entity:
/// - `LevyCall`       → levy_status string ("draft" | "issued" | "paid" | "overdue")
/// - `Vote`           → parent assembly's meeting_status
/// - `Resolution`     → parent assembly's meeting_status
/// - `ResolutionVote` → parent assembly's meeting_status
/// - `Task`           → task_status string
/// - `Claim`          → "transmitted" when transmitted_at IS NOT NULL, else any other value
/// - `MaintenanceLog` → ignored; always frozen (EP-018-S07 Pattern C)
pub fn is_mutable(entity: &Entity, status: &str) -> bool {
    match entity {
        Entity::LevyCall => status == levy_status::DRAFT,
        Entity::Vote => !matches!(status, meeting_status::ONGOING | meeting_status::CLOSED),
        Entity::Resolution => status == meeting_status::DRAFT,
        Entity::ResolutionVote => status == meeting_status::ONGOING,
        Entity::Task => !matches!(status, task_status::CLOSED | task_status::CANCELLED),
        Entity::Claim => status != CLAIM_TRANSMITTED,
        Entity::MaintenanceLog => false,
        Entity::FormalNotice => false,
        Entity::VendorContract => status == contract_status::DRAFT,
        Entity::Budget => status == budget_status::DRAFT,
        Entity::MeetingSession => status == meeting_status::ONGOING,
    }
}

/// Returns `true` when the entity may be deleted.
///
/// For Pattern-A entities deletion follows the same rule as mutation.
pub fn is_deletable(entity: &Entity, status: &str) -> bool {
    is_mutable(entity, status)
}

/// Asserts the entity is still mutable; returns `errors.immutability.frozen` otherwise.
pub fn assert_mutable(entity: &Entity, status: &str) -> AppResult<()> {
    if is_mutable(entity, status) {
        Ok(())
    } else {
        Err(AppError::validation_code("errors.immutability.frozen"))
    }
}

pub fn can_reopen_task(status: &str) -> bool {
    matches!(status, task_status::CLOSED | task_status::CANCELLED)
}

/// Founding documents (règlement de copropriété, EDD) are permanent legal
/// acts (LEGAL §1.2): hard delete is forbidden, replacement only via a new
/// version (`supersedes_id` chain).
pub(crate) fn is_document_deletable(category: &str) -> bool {
    !matches!(category, "reglement_copropriete" | "edd")
}

/// Critical categories require the justified-replacement workflow
/// (US-DOC-007): plain deletion is refused, replacement demands a reason.
pub(crate) fn document_requires_replacement_reason(category: &str) -> bool {
    matches!(category, "reglement_copropriete" | "edd")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levy_call_draft_is_mutable() {
        assert!(is_mutable(&Entity::LevyCall, "draft"));
    }

    #[test]
    fn levy_call_issued_is_frozen() {
        assert!(!is_mutable(&Entity::LevyCall, "issued"));
        assert!(!is_mutable(&Entity::LevyCall, "paid"));
        assert!(!is_mutable(&Entity::LevyCall, "overdue"));
    }

    #[test]
    fn vote_frozen_on_ongoing_and_closed() {
        assert!(!is_mutable(&Entity::Vote, "ongoing"));
        assert!(!is_mutable(&Entity::Vote, "closed"));
        assert!(is_mutable(&Entity::Vote, "draft"));
        assert!(is_mutable(&Entity::Vote, "called"));
    }

    #[test]
    fn resolution_mutable_only_in_draft() {
        assert!(is_mutable(&Entity::Resolution, "draft"));
        assert!(!is_mutable(&Entity::Resolution, "called"));
        assert!(!is_mutable(&Entity::Resolution, "ongoing"));
        assert!(!is_mutable(&Entity::Resolution, "closed"));
    }

    #[test]
    fn resolution_vote_mutable_only_in_ongoing() {
        assert!(is_mutable(&Entity::ResolutionVote, "ongoing"));
        assert!(!is_mutable(&Entity::ResolutionVote, "draft"));
        assert!(!is_mutable(&Entity::ResolutionVote, "called"));
        assert!(!is_mutable(&Entity::ResolutionVote, "closed"));
    }

    #[test]
    fn task_frozen_on_closed() {
        assert!(!is_mutable(&Entity::Task, "closed"));
        assert!(!is_mutable(&Entity::Task, "cancelled"));
        assert!(is_mutable(&Entity::Task, "open"));
        assert!(is_mutable(&Entity::Task, "in_progress"));
        assert!(is_mutable(&Entity::Task, "awaiting_quote"));
        assert!(is_mutable(&Entity::Task, "quote_received"));
    }

    #[test]
    fn take_back_allowed_only_in_quote_phase() {
        assert!(can_take_back("awaiting_quote"));
        assert!(can_take_back("quote_received"));
        assert!(!can_take_back("open"));
        assert!(!can_take_back("in_progress"));
        assert!(!can_take_back("awaiting_vendor"));
        assert!(!can_take_back("awaiting_validation"));
        assert!(!can_take_back("closed"));
        assert!(!can_take_back("cancelled"));
    }

    #[test]
    fn claim_frozen_when_transmitted() {
        assert!(!is_mutable(&Entity::Claim, "transmitted"));
        assert!(is_mutable(&Entity::Claim, "open"));
        assert!(is_mutable(&Entity::Claim, "in_progress"));
        assert!(is_mutable(&Entity::Claim, "closed"));
    }

    #[test]
    fn maintenance_log_always_frozen() {
        assert!(!is_mutable(&Entity::MaintenanceLog, "automatic"));
        assert!(!is_mutable(&Entity::MaintenanceLog, "manual"));
    }

    #[test]
    fn formal_notice_always_frozen() {
        assert!(!is_mutable(&Entity::FormalNotice, ""));
        assert!(!is_deletable(&Entity::FormalNotice, ""));
    }

    #[test]
    fn vendor_contract_draft_is_mutable() {
        assert!(is_mutable(&Entity::VendorContract, "draft"));
        assert!(!is_mutable(&Entity::VendorContract, "active"));
        assert!(!is_mutable(&Entity::VendorContract, "terminated"));
        assert!(!is_mutable(&Entity::VendorContract, "expired"));
    }

    #[test]
    fn budget_frozen_once_approved() {
        assert!(is_mutable(&Entity::Budget, "draft"));
        assert!(!is_mutable(&Entity::Budget, "approved"));
        assert!(!is_mutable(&Entity::Budget, "closed"));
    }

    #[test]
    fn meeting_session_writable_only_in_ongoing() {
        assert!(is_mutable(&Entity::MeetingSession, meeting_status::ONGOING));
        assert!(!is_mutable(&Entity::MeetingSession, meeting_status::DRAFT));
        assert!(!is_mutable(&Entity::MeetingSession, meeting_status::CALLED));
        assert!(!is_mutable(&Entity::MeetingSession, meeting_status::CLOSED));
    }

    #[test]
    fn is_deletable_mirrors_is_mutable() {
        for (entity, status, expected) in [
            (&Entity::LevyCall, "issued", false),
            (&Entity::LevyCall, "draft", true),
            (&Entity::Task, "closed", false),
            (&Entity::MaintenanceLog, "automatic", false),
            (&Entity::MaintenanceLog, "manual", false),
        ] {
            assert_eq!(is_deletable(entity, status), expected);
        }
    }

    #[test]
    fn assert_mutable_returns_error_when_frozen() {
        let err = assert_mutable(&Entity::LevyCall, "issued").unwrap_err();
        assert!(
            matches!(err, AppError::Validation(ref msg) if msg == "errors.immutability.frozen")
        );
    }

    #[test]
    fn assert_mutable_ok_when_mutable() {
        assert!(assert_mutable(&Entity::Task, "open").is_ok());
    }

    #[test]
    fn task_reopenable_only_from_terminal_states() {
        assert!(can_reopen_task("closed"));
        assert!(can_reopen_task("cancelled"));
        assert!(!can_reopen_task("open"));
        assert!(!can_reopen_task("in_progress"));
        assert!(!can_reopen_task("awaiting_vendor"));
        assert!(!can_reopen_task("awaiting_validation"));
    }

    #[test]
    fn founding_categories_are_not_deletable() {
        assert!(!is_document_deletable("reglement_copropriete"));
        assert!(!is_document_deletable("edd"));
    }

    #[test]
    fn non_founding_category_is_deletable() {
        assert!(is_document_deletable("autre"));
    }

    #[test]
    fn founding_categories_require_replacement() {
        assert!(document_requires_replacement_reason(
            "reglement_copropriete"
        ));
        assert!(document_requires_replacement_reason("edd"));
    }

    #[test]
    fn non_founding_category_does_not_require_replacement() {
        assert!(!document_requires_replacement_reason("autre"));
    }
}
