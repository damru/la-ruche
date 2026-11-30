use crate::domain::Role;
use crate::domain::journal::Action;

/// Sensitive lifecycle actions are reserved for manager / board_member
/// ("conseil syndical"). Anything else is visible to every role that can read
/// the underlying entity; new vocabulary is visible by default.
/// Allow-list: an unknown or future role is treated as unprivileged.
pub(crate) fn can_view_action(roles: &[Role], action: &str) -> bool {
    let Some(parsed) = Action::parse(action) else {
        return true;
    };
    if parsed.is_sensitive() || parsed.is_staff_only() {
        return roles
            .iter()
            .any(|r| matches!(r, Role::Manager | Role::BoardMember));
    }
    true
}

/// Drops the events the viewer may not see. Applied after serialization and
/// before `report_privacy::mask_timeline`: the anonymity mask must still see
/// every event, and the two rules stay in this order at a single place.
pub(crate) fn filter_events(events: &mut serde_json::Value, roles: &[Role]) {
    let Some(list) = events.as_array_mut() else {
        return;
    };
    list.retain(|event| {
        let action = event
            .get("action")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        can_view_action(roles, action)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_catalogue_is_sane() {
        let names: Vec<&str> = Action::ALL.iter().map(|a| a.as_str()).collect();
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), names.len(), "duplicate action name");

        let sensitive: Vec<&str> = Action::ALL
            .iter()
            .filter(|a| a.is_sensitive())
            .map(|a| a.as_str())
            .collect();
        assert_eq!(
            sensitive,
            vec!["assignee_changed", "vendor_link_generated", "comment_added"]
        );
        assert!(!Action::parse("some_future_action").is_some_and(Action::is_sensitive));
        assert!(Action::parse("status_changed").is_some());
    }

    #[test]
    fn filter_events_keeps_only_visible_actions() {
        let mut events = serde_json::json!([
            { "action": Action::StatusChanged.as_str() },
            { "action": Action::AssigneeChanged.as_str() },
            { "action": Action::VendorLinkGenerated.as_str() },
            { "action": "future_action" }
        ]);
        filter_events(&mut events, &[Role::Tenant]);
        let kept: Vec<&str> = events
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["action"].as_str().unwrap())
            .collect();
        assert_eq!(kept, vec![Action::StatusChanged.as_str(), "future_action"]);
    }

    #[test]
    fn sensitive_actions_restricted_to_managers() {
        for roles in [vec![Role::CoOwner], vec![Role::Tenant]] {
            assert!(!can_view_action(&roles, Action::AssigneeChanged.as_str()));
            assert!(!can_view_action(
                &roles,
                Action::VendorLinkGenerated.as_str()
            ));
            assert!(can_view_action(&roles, Action::StatusChanged.as_str()));
            assert!(can_view_action(&roles, Action::ContractorAssigned.as_str()));
        }
        for roles in [vec![Role::Manager], vec![Role::BoardMember]] {
            assert!(can_view_action(&roles, Action::AssigneeChanged.as_str()));
            assert!(can_view_action(
                &roles,
                Action::VendorLinkGenerated.as_str()
            ));
        }
    }

    #[test]
    fn unknown_action_is_visible_by_default() {
        assert!(can_view_action(&[Role::Tenant], "some_future_action"));
    }
}
