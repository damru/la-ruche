//! EP-004-S11 — arrears recovery rules (art. 19-2 loi 1965, LEGAL.md §4.7).
//!
//! Pure functions only, no DB access: the debtor list and the déchéance du
//! terme flag are derived states, never stored mutations of `levy_call`.

use chrono::NaiveDate;
use rust_decimal::Decimal;

use crate::errors::{AppError, AppResult};

/// Art. 19-2 loi 1965: unpaid provisions become immediately due 30 days after
/// an unsuccessful formal notice (mise en demeure).
pub const ACCELERATION_DELAY_DAYS: i64 = 30;

/// Minimal levy data needed to derive the arrears of a unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevySummary {
    pub amount: Decimal,
    pub due_date: NaiveDate,
    pub paid: bool,
}

/// Total unpaid amount already due (`due_date < today`) for one unit.
/// Credit notes carry negative amounts and net out naturally.
pub fn outstanding(levies: &[LevySummary], today: NaiveDate) -> Decimal {
    levies
        .iter()
        .filter(|l| !l.paid && l.due_date < today)
        .map(|l| l.amount)
        .sum()
}

/// Déchéance du terme: triggerée when la dernière mise en demeure coverant dune dit 
/// impagï… still unpaid is at least 30 days old. Derived state — nothing to cancel if
/// the debt is settled.
pub fn acceleration_triggered(
    last_notice_sent_at: NaiveDate,
    today: NaiveDate,
    still_unpaid: bool,
) -> bool {
    still_unpaid
        && (today - last_notice_sent_at).num_days() >= ACCELERATION_DELAY_DAYS
}

/// A formal notice can only be sent against a real overdue debt, and the
/// claimed amount cannot exceed the debt plus the provisions that would become
/// due in case of déchéance.
pub fn validate_notice_amount(
    amount: Decimal,
    outstanding_due: Decimal,
    payable_on_acceleration: Decimal,
) -> AppResult<()> {
    if outstanding_due <= Decimal::ZERO {
        return Err(AppError::validation_code(
            "errors.arrears.no_outstanding_amount",
        ));
    }
    if amount > outstanding_due + payable_on_acceleration {
        return Err(AppError::validation_code(
            "errors.arrears.amount_exceeds_debt",
        ));
    }
    Ok(())
}

/// A formal notice cannot be dated in the future.
pub fn validate_sent_at(sent_at: NaiveDate, today: NaiveDate) -> AppResult<()> {
    if sent_at > today {
        return Err(AppError::validation_code("errors.arrears.sent_at_future"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(amount: i64) -> Decimal {
        Decimal::from(amount)
    }

    fn date() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 6, 30).unwrap()
    }

    fn levy(amount: i64, due: &str, paid: bool) -> LevySummary {
        LevySummary {
            amount: d(amount),
            due_date: NaiveDate::parse_from_str(due, "%Y-%m-%d").unwrap(),
            paid,
        }
    }

    #[test]
    fn outstanding_sums_only_unpaid_and_due_levies() {
        let today = date();
        let levies = vec![
            levy(100, "2026-01-15", false), // due, unpaid
            levy(50, "2026-01-15", true),   // due, paid
            levy(80, "2026-09-15", false), // not due yet
            levy(-30, "2026-01-10", false), // credit note netting the debt
        ];
        assert_eq!(outstanding(&levies, today), d(70));
    }

    #[test]
    fn outstanding_is_zero_when_everything_is_settled() {
        let today = date();
        let levies = vec![
            levy(100, "2026-01-15", true),
            levy(80, "2026-09-15", false),
        ];
        assert_eq!(outstanding(&levies, today), Decimal::ZERO);
    }

    #[test]
    fn acceleration_triggers_at_j30_not_before() {
        let today = NaiveDate::from_ymd_opt(2026, 6, 30).unwrap();
        // J+29: not yet
        assert!(!acceleration_triggered(
            NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
            today,
            true
        ));
        // exactly J+30: triggéré
        assert!(acceleration_triggered(
            NaiveDate::from_ymd_opt(2026, 5, 31).unwrap(),
            today,
            true
        ));
    }

    #[test]
    fn acceleration_never_triggers_when_debt_is_settled() {
        let today = date();
        let sent = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        assert!(!acceleration_triggered(sent, today, false));
    }

    #[test]
    fn notice_amount_validation() {
        assert!(validate_notice_amount(d(50), d(100), d(0)).is_ok());
        // no overdue debt → refusé
        assert!(validate_notice_amount(d(50), Decimal::ZERO, d(100)).is_err());
        // more than debt + accelerable provisions → refusé
        assert!(validate_notice_amount(d(151), d(100), d(50)).is_err());
        // exactly debt + accelerable provisions → accepté
        assert!(validate_notice_amount(d(150), d(100), d(50)).is_ok());
    }

    #[test]
    fn sent_at_cannot_be_in_the_future() {
        let today = date();
        assert!(validate_sent_at(NaiveDate::from_ymd_opt(2026, 6, 30).unwrap(), today).is_ok());
        assert!(validate_sent_at(NaiveDate::from_ymd_opt(2026, 7, 1).unwrap(), today).is_err());
    }
}
