# Technical debt: extract the blocks that lost their explanation

## Why

The comment sweep removed every inline comment. The rule is that complex code gets
extracted into a named function whose doc comment carries the reason, so a
removed comment above a dense block is a signal: either the block deserved a
function, or the comment was narration.

`scripts/review_stripped.py` lists those cases. This PR sorts them and does the
extractions that are owed.

## Method

Each entry is triaged into one of three outcomes, and the triage is reproducible
because it lives in this file:

| Outcome | Criterion |
|---|---|
| **Extract** | The comment states a rule, an invariant or a constraint that a reader cannot deduce from the code. The block becomes a function whose name is the rule and whose doc comment carries the reason. |
| **Delete** | The comment narrated what the next lines do, or repeated the code. It is gone for good. |
| **Move** | The reason belongs to an ADR, a migration or a test, not to a statement. It is relocated, never lost. |

The list below is the inventory. Every line is either struck through with its
outcome, or carries the commit that extracted it.

## Inventory (54)

### db/ — financial and lifecycle rules

- `db/budget.rs:584` — *"Only a budget voted in AG can be amended: a draft is simply edited."* → **extract** `ensure_budget_can_be_amended`
- `db/budget.rs:729` — *"at the same point in the transaction."* → **delete** (fragment of a sentence about `emit`)
- `db/budget.rs:1139` — *"works_fund portion) and the per-line totals in one pass, then bulk-insert."* → **extract** `split_works_fund_from_lines`
- `db/budget.rs:1156` — *"Works_fund portion carries a NULL budget_line_id."* → **extract** (same function, doc comment)
- `db/budget.rs:1169` — *"7 binds/row → chunk well under the 65k cap."* → **extract** `chunk_for_bind_limit`
- `db/budget.rs:1191` — *"Bulk-insert aggregate totals per budget_line into levy_call_line."* → **delete** (narrates the call)
- `db/budget.rs:1473` — *"otherwise leave an orphan credit-note header without its unit breakdown."* → **extract** `delete_credit_note_with_units`
- `db/contract.rs:422` — *"activating an amendment closes its predecessor atomically."* → **extract** `close_predecessor_contract`
- `db/consultation.rs:463` — *"Delete in dependency order: response_choices → responses → choices → consultation"* → **extract** `delete_consultation_in_dependency_order`
- `db/assembly.rs:1227` — *"List frozen: only update mode/representative_name for existing records."* → **extract** `update_only_attendance_mode`
- `db/assembly.rs:1527` — *"`/close` cannot interleave."* → **extract** `lock_meeting_for_session` (already exists, doc it)
- `db/report.rs:140` — *"below happens after the commit."* → **move** to the outbox note in ADR-013
- `db/calendar.rs:389` — *"Manual events (calendar_event table, EP-014-S03)."* → **delete** (tracker reference)

### api/ — guard rules

- `api/auth.rs:290` — *"Always returns 204 — no account existence leak"* → **extract** `reset_password_request` returns a constant; doc the rule
- `api/auth.rs:386` — *"410 Gone — expired"* → **extract** `reject_expired_invite`
- `api/auth.rs:423` — *"Standard flow: create or update user account by email"* → **extract** `activate_or_create_account`
- `api/auth.rs:457` — *"If tenant invite with unit_id, create unit_owner record"* → **delete** (narrates)
- `api/auth.rs:520` — *"full_name is prefilled/locked"* → **extract** `ensure_name_not_rewritten`
- `api/claims.rs:34` — *"Drafts are invisible to non-managers (404, not 403)."* → **extract** `ensure_claim_visible`
- `api/consultations.rs:251` — *"Only co-owners and tenants may vote."* → **extract** `ensure_can_vote`
- `api/users.rs:247` — *"Prevent self-deactivation"* → **extract** `ensure_not_self_deactivation`
- `api/users.rs:279` — *"Prevent removing manager role from self without replacement"* → **extract** `ensure_manager_role_retained`
- `api/users.rs:361` — *"Unique partial index violation → duplicate email"* → **extract** `map_email_conflict`
- `api/units.rs:166` — *"Pre-check: is the number already taken by an archived unit?"* → **delete** (narrates)
- `api/units.rs:328` — *"Revoke building access for old owner if they have no remaining active units"* → **extract** `revoke_orphaned_owner_access`
- `api/contractor.rs:144` — *"Use a DB transaction so partial failures don't leave inconsistent state"* → **delete** (the `begin()` says it)
- `api/contractor.rs:153` — *"Move each file from staging to the building's final bucket"* → **extract** `promote_staged_documents`
- `api/onboarding.rs:147` — *"Atomic transaction — includes first-run guard"* → **extract** `bootstrap_first_run`
- `api/notification_preferences.rs:83` — *"Validate before writing anything"* → **delete** (narrates)

### domain/ — algorithms

- `domain/ics.rs:24` — *"Don't split a UTF-8 char in the middle."* → **extract** `split_on_char_boundary`
- `domain/legal_documents.rs:895` — *"Point each annex page's /Parent at the base page tree."* → **extract** `reparent_annex_pages`
- `domain/edd_check.rs:107` — *"Per-key totals"* → **delete** (the variable name says it)
- `domain/reminders.rs:66,88,100` — *"Expiration / Renewal / Payment due reminders"* → **extract** three named builders
- `domain/retention.rs:11,15` — *"Founding acts and AG minutes: unlimited retention."* → **extract** `retention_in_days` with the legal citation in its doc comment
- `domain/logbook_pdf.rs:223,243` — *"── Double header ──"*, *"── Annex meta ──"* → **delete** (section banners)

### rest

- `errors.rs:88,110` — *"Log 5xx errors"* / *"5xx: generic message to client"* → **extract** `into_response_body`
- `auth/middleware.rs:33,45` — cookie-splitting and Bearer-fallback notes → **extract** `read_access_token` with both paths documented
- `jobs/s3_cleanup.rs:121` — *"orphan rattrapé by the next pass-1 run (idempotent)"* → **extract** `purge_orphans_next_pass`
- `api/building.rs:381,579`, `api/documents.rs:158`, `api/users.rs:134,154,274,414`, `api/units.rs:256` → **delete** (narration)

## Status

Triage complete. Extractions land in follow-up commits, one file at a time, each
verified by `cargo check` and the linter before the next.
