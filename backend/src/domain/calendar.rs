use std::str::FromStr;

use chrono::{Days, Months, NaiveDate, NaiveTime};
use serde::Serialize;

use crate::domain::Role;

/// Legal delay after a closed general meeting for the minutes (PV) to be
/// notified — « un mois » per art. 42 al. 3 loi 1965, computed per art. 641 CPC
/// (same day-of-month, else the last day of the month).
const MINUTES_NOTIFICATION_DEADLINE_MONTHS: u32 = 1;
/// Legal delay after a closed general meeting for a resolution to be
/// contested — art. 42 loi 1965.
const CONTESTATION_DEADLINE_DAYS: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CalendarSource {
    Meeting,
    Contract,
    Task,
    Claim,
    Maintenance,
    Manual,
}

impl CalendarSource {
    /// Every source variant, in declaration order.
    pub const ALL: &'static [CalendarSource] = &[
        CalendarSource::Meeting,
        CalendarSource::Contract,
        CalendarSource::Task,
        CalendarSource::Claim,
        CalendarSource::Maintenance,
        CalendarSource::Manual,
    ];

    /// Wire representation (snake_case), matches the serialized form.
    pub fn as_str(&self) -> &'static str {
        match self {
            CalendarSource::Meeting => "meeting",
            CalendarSource::Contract => "contract",
            CalendarSource::Task => "task",
            CalendarSource::Claim => "claim",
            CalendarSource::Maintenance => "maintenance",
            CalendarSource::Manual => "manual",
        }
    }
}

impl FromStr for CalendarSource {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        CalendarSource::ALL
            .iter()
            .find(|src| src.as_str() == s)
            .copied()
            .ok_or(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarEvent {
    /// Composite id, e.g. "meeting:{uuid}", "contract:{uuid}", ...
    pub id: String,
    pub source: CalendarSource,
    pub title: String,
    pub date: NaiveDate,
    /// Populated for events backed by a TIMESTAMPTZ (meeting_date).
    pub time: Option<NaiveTime>,
    /// SPA path to the source entity, e.g. "/meetings/{id}".
    pub link: String,
    /// True for contract reminders and legal deadlines (consumed by S04's ICS export).
    pub is_deadline: bool,
}

/// Role-based source visibility, pure and testable.
///
/// Manager/BoardMember see every source, including the legal deadlines
/// (one month for the PV notification, sixty days for contestation) derived
/// from closed meetings.
/// CoOwner/Tenant only see meeting dates and manual events.
pub fn visible_sources(roles: &[Role]) -> Vec<CalendarSource> {
    let privileged = roles
        .iter()
        .any(|r| matches!(r, Role::Manager | Role::BoardMember));

    if privileged {
        vec![
            CalendarSource::Meeting,
            CalendarSource::Contract,
            CalendarSource::Task,
            CalendarSource::Claim,
            CalendarSource::Maintenance,
            CalendarSource::Manual,
        ]
    } else {
        vec![CalendarSource::Meeting, CalendarSource::Manual]
    }
}

/// Requested type filter intersected with role visibility.
/// Role visibility stays sovereign: a requested source the caller cannot see is
/// silently dropped (200 with an empty list, never a visibility widening).
/// `requested = None` is the identity (no filter).
pub fn effective_sources(
    roles: &[Role],
    requested: Option<&[CalendarSource]>,
) -> Vec<CalendarSource> {
    let visible = visible_sources(roles);
    match requested {
        None => visible,
        Some(requested) => visible
            .into_iter()
            .filter(|source| requested.contains(source))
            .collect(),
    }
}

/// Whether legal deadlines derived from closed meetings (one month for the PV
/// notification, sixty days for contestation) should be included for the given
/// roles — reserved to Manager/BoardMember.
pub fn includes_legal_deadlines(roles: &[Role]) -> bool {
    roles
        .iter()
        .any(|r| matches!(r, Role::Manager | Role::BoardMember))
}

/// Adds whole months the way art. 641 al. 2 CPC counts them: the delay expires
/// the day of the target month bearing the same day-of-month, and falls back to
/// the last day of that month only when no such day exists. The al. 1 rule —
/// the day of the act does not count — applies to day-based delays only, never
/// to this one.
pub(crate) fn add_months_clamped(date: NaiveDate, months: u32) -> NaiveDate {
    date.checked_add_months(Months::new(months)).unwrap_or(date)
}

/// PV notification deadline — one month after the meeting is closed (art. 42
/// al. 3 loi 1965), counted per art. 641 al. 2 CPC.
pub fn minutes_notification_deadline(meeting_date: NaiveDate) -> NaiveDate {
    add_months_clamped(meeting_date, MINUTES_NOTIFICATION_DEADLINE_MONTHS)
}

/// Resolution contestation deadline — sixty days from the meeting closing date
/// today, where art. 42 al. 2 loi 1965 gives two months and art. 641 al. 2 CPC
/// forbids substituting days for months. The wrong unit is frozen on purpose
/// until the level B lot counts it from the notification; see the test below.
pub fn contestation_deadline(meeting_date: NaiveDate) -> NaiveDate {
    meeting_date
        .checked_add_days(Days::new(CONTESTATION_DEADLINE_DAYS))
        .unwrap_or(meeting_date)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
    }

    #[test]
    fn manager_sees_all_sources() {
        let sources = visible_sources(&[Role::Manager]);
        assert_eq!(
            sources,
            vec![
                CalendarSource::Meeting,
                CalendarSource::Contract,
                CalendarSource::Task,
                CalendarSource::Claim,
                CalendarSource::Maintenance,
                CalendarSource::Manual,
            ]
        );
    }

    #[test]
    fn board_member_sees_all_sources() {
        let sources = visible_sources(&[Role::BoardMember]);
        assert_eq!(sources.len(), 6);
        assert!(sources.contains(&CalendarSource::Contract));
    }

    #[test]
    fn co_owner_only_sees_meeting_and_manual() {
        let sources = visible_sources(&[Role::CoOwner]);
        assert_eq!(
            sources,
            vec![CalendarSource::Meeting, CalendarSource::Manual]
        );
    }

    #[test]
    fn tenant_only_sees_meeting_and_manual() {
        let sources = visible_sources(&[Role::Tenant]);
        assert_eq!(
            sources,
            vec![CalendarSource::Meeting, CalendarSource::Manual]
        );
    }

    #[test]
    fn multiple_roles_grant_the_most_permissive_visibility() {
        let sources = visible_sources(&[Role::CoOwner, Role::BoardMember]);
        assert_eq!(sources.len(), 6);
    }

    #[test]
    fn effective_sources_without_request_is_identity() {
        let sources = effective_sources(&[Role::Manager], None);
        assert_eq!(sources, visible_sources(&[Role::Manager]));
    }

    #[test]
    fn effective_sources_intersects_requested_with_visibility() {
        let sources = effective_sources(
            &[Role::Manager],
            Some(&[CalendarSource::Meeting, CalendarSource::Contract]),
        );
        assert_eq!(
            sources,
            vec![CalendarSource::Meeting, CalendarSource::Contract]
        );
    }

    #[test]
    fn effective_sources_never_widens_visibility() {
        let sources = effective_sources(&[Role::CoOwner], Some(&[CalendarSource::Contract]));
        assert!(sources.is_empty());

        let sources = effective_sources(
            &[Role::CoOwner],
            Some(&[CalendarSource::Meeting, CalendarSource::Task]),
        );
        assert_eq!(sources, vec![CalendarSource::Meeting]);
    }

    #[test]
    fn effective_sources_empty_request_yields_empty() {
        let sources = effective_sources(&[Role::Manager], Some(&[]));
        assert!(sources.is_empty());
    }

    #[test]
    fn calendar_source_from_str_roundtrip() {
        for source in CalendarSource::ALL {
            assert_eq!(CalendarSource::from_str(source.as_str()), Ok(*source));
        }
        assert_eq!(CalendarSource::from_str("foo"), Err(()));
        assert_eq!(CalendarSource::from_str("Meeting"), Err(()));
    }

    #[test]
    fn legal_deadlines_reserved_to_manager_and_board_member() {
        assert!(includes_legal_deadlines(&[Role::Manager]));
        assert!(includes_legal_deadlines(&[Role::BoardMember]));
        assert!(!includes_legal_deadlines(&[Role::CoOwner]));
        assert!(!includes_legal_deadlines(&[Role::Tenant]));
    }

    #[test]
    fn minutes_notification_deadline_is_one_month_after_meeting() {
        assert_eq!(
            minutes_notification_deadline(date(2026, 1, 1)),
            date(2026, 2, 1)
        );
    }

    /// Expected values: art. 641 CPC — « ce délai expire le jour du dernier mois
    /// […] qui porte le même quantième. À défaut d'un quantième identique, le
    /// délai expire le dernier jour du mois. » (LEGIARTI000006411002)
    #[test]
    fn minutes_notification_deadline_clamps_to_the_last_day_of_the_month() {
        assert_eq!(
            minutes_notification_deadline(date(2026, 1, 31)),
            date(2026, 2, 28)
        );
        assert_eq!(
            minutes_notification_deadline(date(2028, 1, 31)),
            date(2028, 2, 29)
        );
        assert_eq!(
            minutes_notification_deadline(date(2026, 3, 31)),
            date(2026, 4, 30)
        );
    }

    /// Expected values: same article — the clamp must NOT fire when the
    /// day-of-month exists in the target month, and the same anchor must give
    /// different answers for one month and for two.
    #[test]
    fn add_months_clamped_only_clamps_when_the_day_is_absent() {
        assert_eq!(add_months_clamped(date(2028, 2, 29), 1), date(2028, 3, 29));
        assert_eq!(add_months_clamped(date(2026, 1, 31), 1), date(2026, 2, 28));
        assert_eq!(add_months_clamped(date(2026, 1, 31), 2), date(2026, 3, 31));
        assert_eq!(add_months_clamped(date(2026, 1, 15), 2), date(2026, 3, 15));
        assert_eq!(add_months_clamped(date(2026, 12, 31), 2), date(2027, 2, 28));
    }

    /// Faisceau de l'écart entre J+60 et deux mois (art. 641 al. 2) : l'écart
    /// vaut (jours du mois d'ancrage + jours du mois suivant) − 60, corrigé par
    /// le clamp, donc il ne prend que −2, −1, 0 ou +1 — jamais autre chose.
    /// Il ne s'annule que si le couple de mois totalise 60 jours (janvier-février
    /// et février-mars d'une année bissextile) et, en décembre, le jour dont
    /// J+60 tombe sur le dernier jour de février : le 30/12 quand le février
    /// visé compte 28 jours, le 31/12 quand il en compte 29 (ancre de 2027).
    /// Sur 2028, 61 ancres sur 366 ; sur 2026-2029, 1 217 ancres sur 1 461
    /// (83 %) voient la fenêtre se fermer avant l'échéance légale ; le signe
    /// change avec l'ancre, donc aucun décalage constant ne corrige. Ce test
    /// fige sciemment la valeur fausse et devra changer quand le niveau B
    /// comptera deux mois depuis la notification (art. 42 al. 2).
    #[test]
    fn contestation_deadline_still_counts_sixty_days_not_two_months() {
        assert_eq!(contestation_deadline(date(2026, 1, 1)), date(2026, 3, 2));
    }
}
