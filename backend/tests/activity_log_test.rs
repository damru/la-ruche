mod common;

use axum::http::StatusCode;
use axum_test::TestServer;
use serde_json::{Value, json};
use sqlx::Row;

async fn events_for(pool: &sqlx::PgPool, entity_type: &str, entity_id: &str) -> Vec<Value> {
    let rows = sqlx::query(
        "SELECT action, actor_id::text, payload FROM activity_log \
         WHERE entity_type = $1 AND entity_id = $2::uuid ORDER BY created_at ASC, id ASC",
    )
    .bind(entity_type)
    .bind(entity_id)
    .fetch_all(pool)
    .await
    .expect("select activity_log");
    rows.iter()
        .map(|r| {
            json!({
                "action": r.try_get::<String, _>("action").unwrap(),
                "actor_id": r.try_get::<Option<String>, _>("actor_id").unwrap(),
                "payload": r.try_get::<Option<Value>, _>("payload").unwrap(),
            })
        })
        .collect()
}

async fn create_report(server: &TestServer, auth: &str, title: &str) -> String {
    let created = server
        .post("/api/v1/reports")
        .add_header("Authorization", auth)
        .json(&json!({ "title": title }))
        .await;
    assert_eq!(created.status_code(), StatusCode::CREATED);
    created.json::<Value>()["id"]
        .as_str()
        .expect("id")
        .to_string()
}

async fn create_task(server: &TestServer, auth: &str, title: &str) -> String {
    let created = server
        .post("/api/v1/tasks")
        .add_header("Authorization", auth)
        .json(&json!({ "title": title }))
        .await;
    assert!(created.status_code().is_success());
    created.json::<Value>()["id"]
        .as_str()
        .expect("id")
        .to_string()
}

#[tokio::test]
async fn insert_and_list_for_entity_are_ordered_and_transactional() {
    let (_cfg, pool) = common::test_db().await;
    let entity_id = uuid::Uuid::new_v4();
    let building_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO building (id, name, address_line1, postal_code, city, shares_total) \
         VALUES ($1, 'Activity Log Test', '1 rue du Test', '75001', 'Paris', 1000) RETURNING id",
    )
    .bind(uuid::Uuid::new_v4())
    .fetch_one(&pool)
    .await
    .expect("building");

    // Insert inside a rolled-back transaction: nothing must persist.
    let mut tx = pool.begin().await.expect("begin");
    laruche::domain::journal::emit(
        &mut *tx,
        &laruche::domain::journal::Event::activity(
            "tests::activity_log",
            building_id,
            None,
            laruche::domain::journal::EntityType::Task,
            entity_id,
            laruche::domain::journal::Action::Created,
            Some(json!({ "rolled_back": true })),
        ),
    )
    .await
    .expect("emit in tx");
    tx.rollback().await.expect("rollback");
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM activity_log WHERE entity_id = $1")
        .bind(entity_id)
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(count, 0, "rolled-back insert must not persist");

    for (action, payload) in [
        (laruche::domain::journal::Action::Created, None),
        (
            laruche::domain::journal::Action::StatusChanged,
            Some(json!({ "old_status": "open", "new_status": "in_progress" })),
        ),
        (laruche::domain::journal::Action::Closed, None),
    ] {
        let mut tx = pool.begin().await.expect("begin");
        laruche::domain::journal::emit(
            &mut *tx,
            &laruche::domain::journal::Event::activity(
                "tests::activity_log",
                building_id,
                None,
                laruche::domain::journal::EntityType::Task,
                entity_id,
                action,
                payload,
            ),
        )
        .await
        .expect("emit");
        tx.commit().await.expect("commit");
    }
    let rows = laruche::db::activity_log::list_for_entity(
        &pool,
        building_id,
        laruche::domain::journal::EntityType::Task.as_str(),
        entity_id,
    )
    .await
    .expect("list");
    let actions: Vec<&str> = rows.iter().map(|r| r.action.as_str()).collect();
    assert_eq!(actions, vec!["created", "status_changed", "closed"]);
    assert_eq!(rows[0].actor_id, None);
    assert_eq!(
        rows[1].payload.as_ref().unwrap()["new_status"],
        json!("in_progress")
    );
}

#[tokio::test]
async fn report_lifecycle_events() {
    let (ctx, pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let tenant = format!("Bearer {}", ctx.tenant_jwt);
    let manager = format!("Bearer {}", ctx.manager_jwt);

    let report_id = create_report(&server, &tenant, "Fuite en cuisine").await;
    let ev = events_for(&pool, "report", &report_id).await;
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0]["action"], json!("created"));
    assert!(ev[0]["actor_id"].is_string(), "creator must be the actor");

    let resp = server
        .put(&format!("/api/v1/reports/{report_id}/status"))
        .add_header("Authorization", &manager)
        .json(&json!({ "status": "in_progress" }))
        .await;
    assert_eq!(resp.status_code(), StatusCode::NO_CONTENT);
    let ev = events_for(&pool, "report", &report_id).await;
    assert_eq!(ev.len(), 2);
    assert_eq!(ev[1]["action"], json!("status_changed"));
    assert_eq!(ev[1]["payload"]["old_status"], json!("open"));
    assert_eq!(ev[1]["payload"]["new_status"], json!("in_progress"));

    server
        .put(&format!("/api/v1/reports/{report_id}/status"))
        .add_header("Authorization", &manager)
        .json(&json!({ "status": "in_progress" }))
        .await;
    assert_eq!(events_for(&pool, "report", &report_id).await.len(), 2);

    let resp = server
        .post(&format!("/api/v1/reports/{report_id}/task"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(resp.status_code(), StatusCode::OK);
    let task_id = resp.json::<Value>()["task_id"]
        .as_str()
        .expect("task_id")
        .to_string();

    let report_ev = events_for(&pool, "report", &report_id).await;
    assert_eq!(report_ev.len(), 3);
    assert_eq!(report_ev[2]["action"], json!("converted_to_task"));
    assert_eq!(report_ev[2]["payload"]["task_id"], json!(task_id));

    let task_ev = events_for(&pool, "task", &task_id).await;
    assert_eq!(task_ev.len(), 1);
    assert_eq!(task_ev[0]["action"], json!("created"));
    assert_eq!(task_ev[0]["payload"]["source_report_id"], json!(report_id));
    assert!(
        task_ev[0]["actor_id"].is_string(),
        "task.created from a conversion carries the manager as actor"
    );
}

#[tokio::test]
async fn task_mutation_events_and_closed_transition() {
    let (ctx, pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let manager = format!("Bearer {}", ctx.manager_jwt);

    let task_id = create_task(&server, &manager, "Refaire la peinture").await;
    assert_eq!(
        events_for(&pool, "task", &task_id).await[0]["action"],
        json!("created")
    );

    let resp = server
        .put(&format!("/api/v1/tasks/{task_id}"))
        .add_header("Authorization", &manager)
        .json(&json!({ "status": "in_progress", "contractor_name": "Plomberie Pro" }))
        .await;
    assert_eq!(resp.status_code(), StatusCode::NO_CONTENT);
    let ev = events_for(&pool, "task", &task_id).await;
    assert_eq!(ev.len(), 3);
    // status_changed and contractor_assigned land in the same tx (same NOW()):
    // their relative order follows the id tie-break, so assert as a set.
    let mut pair: Vec<&str> = ev[1..3]
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    pair.sort_unstable();
    assert_eq!(pair, vec!["contractor_assigned", "status_changed"]);
    let status_ev = ev
        .iter()
        .find(|e| e["action"] == json!("status_changed"))
        .expect("status event");
    assert_eq!(status_ev["payload"]["new_status"], json!("in_progress"));
    let contractor_ev = ev
        .iter()
        .find(|e| e["action"] == json!("contractor_assigned"))
        .expect("contractor event");
    assert_eq!(
        contractor_ev["payload"]["contractor_name"],
        json!("Plomberie Pro")
    );

    server
        .put(&format!("/api/v1/tasks/{task_id}"))
        .add_header("Authorization", &manager)
        .json(&json!({ "status": "in_progress", "contractor_name": "Plomberie Pro" }))
        .await;
    assert_eq!(events_for(&pool, "task", &task_id).await.len(), 3);

    server
        .put(&format!("/api/v1/tasks/{task_id}"))
        .add_header("Authorization", &manager)
        .json(&json!({ "status": "closed" }))
        .await;
    let ev = events_for(&pool, "task", &task_id).await;
    assert_eq!(ev.last().unwrap()["action"], json!("closed"));
    assert_eq!(
        ev.last().unwrap()["payload"]["old_status"],
        json!("in_progress")
    );
}

#[tokio::test]
async fn vendor_token_and_submission_events() {
    let (ctx, pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let manager = format!("Bearer {}", ctx.manager_jwt);

    let task_id = create_task(&server, &manager, "Intervention chauffe-eau").await;

    let resp = server
        .post(&format!("/api/v1/tasks/{task_id}/vendor-token"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(resp.status_code(), StatusCode::OK);
    let body = resp.json::<Value>();
    let token = body["token"].as_str().expect("token").to_string();

    let ev = events_for(&pool, "task", &task_id).await;
    let link = ev
        .iter()
        .find(|e| e["action"] == json!("vendor_link_generated"))
        .expect("link event");
    assert!(link["payload"]["expires_at"].is_string());
    assert!(
        !serde_json::to_string(&link["payload"])
            .unwrap()
            .contains(&token),
        "raw vendor token must never appear in the payload"
    );
    let status = ev
        .iter()
        .find(|e| e["action"] == json!("status_changed"))
        .expect("status event");
    assert_eq!(status["payload"]["new_status"], json!("awaiting_vendor"));

    let resp = server
        .post(&format!("/api/v1/vendor/{token}/submission"))
        .json(&json!({ "comment": "Devis ci-joint", "documents": [] }))
        .await;
    assert_eq!(resp.status_code(), StatusCode::CREATED);
    let ev = events_for(&pool, "task", &task_id).await;
    let sub = ev
        .iter()
        .find(|e| e["action"] == json!("vendor_submission_received"))
        .expect("submission event");
    assert_eq!(sub["actor_id"], Value::Null);
    assert!(sub["payload"]["submission_id"].is_string());
}

#[tokio::test]
async fn take_back_from_quote_phase_emits_status_changed() {
    let (ctx, pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let manager = format!("Bearer {}", ctx.manager_jwt);

    let task_id = create_task(&server, &manager, "Devis toiture").await;
    sqlx::query("UPDATE task SET status = 'awaiting_quote'::task_status WHERE id = $1::uuid")
        .bind(&task_id)
        .execute(&pool)
        .await
        .expect("set quote phase");

    let resp = server
        .post(&format!("/api/v1/tasks/{task_id}/take-back"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(resp.status_code(), StatusCode::OK);
    assert_eq!(resp.json::<Value>()["status"], json!("in_progress"));

    let ev = events_for(&pool, "task", &task_id).await;
    assert_eq!(ev.len(), 2);
    assert_eq!(ev[1]["action"], json!("status_changed"));
    assert_eq!(ev[1]["payload"]["old_status"], json!("awaiting_quote"));
    assert_eq!(ev[1]["payload"]["new_status"], json!("in_progress"));
    assert!(ev[1]["actor_id"].is_string());

    let resp = server
        .post(&format!("/api/v1/tasks/{task_id}/take-back"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(resp.status_code(), StatusCode::BAD_REQUEST);
    assert_eq!(events_for(&pool, "task", &task_id).await.len(), 2);
}

#[tokio::test]
async fn timeline_endpoints_return_the_same_merged_chain() {
    let (ctx, _pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let manager = format!("Bearer {}", ctx.manager_jwt);
    let tenant = format!("Bearer {}", ctx.tenant_jwt);

    let report_id = create_report(&server, &tenant, "Portail cassé").await;
    let resp = server
        .post(&format!("/api/v1/reports/{report_id}/task"))
        .add_header("Authorization", &manager)
        .await;
    let task_id = resp.json::<Value>()["task_id"]
        .as_str()
        .expect("task_id")
        .to_string();
    server
        .put(&format!("/api/v1/tasks/{task_id}"))
        .add_header("Authorization", &manager)
        .json(&json!({ "status": "in_progress" }))
        .await;

    let from_report = server
        .get(&format!("/api/v1/reports/{report_id}/timeline"))
        .add_header("Authorization", &tenant)
        .await;
    assert_eq!(from_report.status_code(), StatusCode::OK);
    let from_task = server
        .get(&format!("/api/v1/tasks/{task_id}/timeline"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(from_task.status_code(), StatusCode::OK);
    let a = from_report.json::<Vec<Value>>();
    let b = from_task.json::<Vec<Value>>();
    assert_eq!(
        a, b,
        "both maillons of the chain must return the same timeline"
    );
    // Order is by (created_at, id): both conversion events share the same
    // millisecond, so the stable tie-break on id decides between them.
    let actions: Vec<&str> = a.iter().map(|e| e["action"].as_str().unwrap()).collect();
    assert_eq!(actions.len(), 4);
    assert_eq!(actions[0], "created");
    assert_eq!(actions[3], "status_changed");
    let mut middle: Vec<&str> = actions[1..3].to_vec();
    middle.sort_unstable();
    assert_eq!(middle, vec!["converted_to_task", "created"]);
    assert!(a[0]["actor_name"].is_string());

    let lone = create_task(&server, &manager, "Tâche isolée").await;
    let resp = server
        .get(&format!("/api/v1/tasks/{lone}/timeline"))
        .add_header("Authorization", &manager)
        .await;
    let events = resp.json::<Vec<Value>>();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["action"], json!("created"));

    let plain = create_report(&server, &tenant, "Ampoule couloir").await;
    let resp = server
        .get(&format!("/api/v1/reports/{plain}/timeline"))
        .add_header("Authorization", &tenant)
        .await;
    let events = resp.json::<Vec<Value>>();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["entity_type"], json!("report"));

    let other_building = uuid::Uuid::new_v4();
    let (_cfg, pool) = common::test_db().await;
    sqlx::query(
        "INSERT INTO building (id, name, address_line1, postal_code, city, shares_total) \
         VALUES ($1, 'Other', '2 rue Autre', '75002', 'Paris', 1000)",
    )
    .bind(other_building)
    .execute(&pool)
    .await
    .expect("building");
    let resp = server
        .get(&format!("/api/v1/tasks/{task_id}/timeline"))
        .add_header("Authorization", &format!("Bearer {}", ctx.manager_jwt))
        .await;
    assert_eq!(resp.status_code(), StatusCode::OK);
    let unknown = uuid::Uuid::new_v4();
    let resp = server
        .get(&format!("/api/v1/tasks/{unknown}/timeline"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(resp.status_code(), StatusCode::NOT_FOUND);
    let resp = server
        .get(&format!("/api/v1/reports/{unknown}/timeline"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(resp.status_code(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn anonymous_report_timeline_masks_reporter_identity() {
    let (ctx, _pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let author = format!("Bearer {}", ctx.tenant_jwt);
    let other = format!("Bearer {}", ctx.coowner_jwt);
    let manager = format!("Bearer {}", ctx.manager_jwt);

    let created = server
        .post("/api/v1/reports")
        .add_header("Authorization", &author)
        .json(&json!({ "title": "Anonyme", "is_anonymous": true }))
        .await;
    assert_eq!(created.status_code(), StatusCode::CREATED);
    let report_id = created.json::<Value>()["id"]
        .as_str()
        .expect("id")
        .to_string();

    let as_other = server
        .get(&format!("/api/v1/reports/{report_id}/timeline"))
        .add_header("Authorization", &other)
        .await;
    assert_eq!(as_other.status_code(), StatusCode::OK);
    let events = as_other.json::<Vec<Value>>();
    let created_event = events
        .iter()
        .find(|e| e["action"] == json!("created"))
        .expect("created event");
    assert_eq!(created_event["actor_id"], Value::Null);
    assert_eq!(created_event["actor_name"], Value::Null);

    let as_manager = server
        .get(&format!("/api/v1/reports/{report_id}/timeline"))
        .add_header("Authorization", &manager)
        .await;
    let events = as_manager.json::<Vec<Value>>();
    assert!(
        events
            .iter()
            .all(|e| e["actor_name"].is_null() || e["action"] != json!("created"))
    );

    let as_author = server
        .get(&format!("/api/v1/reports/{report_id}/timeline"))
        .add_header("Authorization", &author)
        .await;
    let events = as_author.json::<Vec<Value>>();
    let created_event = events
        .iter()
        .find(|e| e["action"] == json!("created"))
        .expect("created event");
    assert!(
        created_event["actor_id"].is_string(),
        "reporter sees themself"
    );
    assert!(created_event["actor_name"].is_string());
}

#[tokio::test]
async fn sensitive_actions_are_filtered_for_residents() {
    let (ctx, _pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let tenant = format!("Bearer {}", ctx.tenant_jwt);
    let manager = format!("Bearer {}", ctx.manager_jwt);
    let board = format!("Bearer {}", ctx.board_member_jwt);

    let report_id = create_report(&server, &tenant, "Fuite filtrée").await;
    let converted = server
        .post(&format!("/api/v1/reports/{report_id}/task"))
        .add_header("Authorization", &manager)
        .await;
    let task_id = converted.json::<Value>()["task_id"]
        .as_str()
        .expect("task_id")
        .to_string();
    server
        .put(&format!("/api/v1/tasks/{task_id}"))
        .add_header("Authorization", &manager)
        .json(&json!({ "assigned_to": ctx.manager_id }))
        .await;
    server
        .post(&format!("/api/v1/tasks/{task_id}/vendor-token"))
        .add_header("Authorization", &manager)
        .await;

    let sensitive = ["assignee_changed", "vendor_link_generated"];
    let resident_events = server
        .get(&format!("/api/v1/reports/{report_id}/timeline"))
        .add_header("Authorization", &tenant)
        .await
        .json::<Vec<Value>>();
    assert!(
        resident_events
            .iter()
            .all(|e| !sensitive.contains(&e["action"].as_str().unwrap_or_default())),
        "residents must never see sensitive actions: {resident_events:?}"
    );
    assert!(
        resident_events
            .iter()
            .any(|e| e["action"] == json!("status_changed"))
    );

    let resident_task_events = server
        .get(&format!("/api/v1/tasks/{task_id}/timeline"))
        .add_header("Authorization", &tenant)
        .await
        .json::<Vec<Value>>();
    assert!(
        resident_task_events
            .iter()
            .all(|e| !sensitive.contains(&e["action"].as_str().unwrap_or_default())),
        "the task timeline is open to every authenticated role and must filter too"
    );

    let manager_events = server
        .get(&format!("/api/v1/reports/{report_id}/timeline"))
        .add_header("Authorization", &manager)
        .await
        .json::<Vec<Value>>();
    let board_events = server
        .get(&format!("/api/v1/reports/{report_id}/timeline"))
        .add_header("Authorization", &board)
        .await
        .json::<Vec<Value>>();
    assert!(
        manager_events
            .iter()
            .any(|e| e["action"] == json!("assignee_changed"))
    );
    assert!(
        manager_events
            .iter()
            .any(|e| e["action"] == json!("vendor_link_generated"))
    );
    assert_eq!(manager_events.len(), resident_events.len() + 2);
    assert_eq!(board_events, manager_events);
}

#[tokio::test]
async fn report_update_emits_updated_with_changed_fields_only() {
    let (ctx, pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let manager = format!("Bearer {}", ctx.manager_jwt);
    let tenant = format!("Bearer {}", ctx.tenant_jwt);

    let report_id = create_report(&server, &tenant, "Titre initial").await;

    let resp = server
        .put(&format!("/api/v1/reports/{report_id}"))
        .add_header("Authorization", &manager)
        .json(&json!({ "title": "Titre modifié" }))
        .await;
    assert_eq!(resp.status_code(), StatusCode::NO_CONTENT);

    let ev = events_for(&pool, "report", &report_id).await;
    assert_eq!(ev.len(), 2);
    assert_eq!(ev[1]["action"], json!("updated"));
    assert_eq!(ev[1]["payload"]["old_title"], json!("Titre initial"));
    assert_eq!(ev[1]["payload"]["new_title"], json!("Titre modifié"));
    // Only the changed field reaches the payload: description and unit were
    // untouched, so they must be absent — never `null` stubs.
    assert!(ev[1]["payload"].get("old_description").is_none());
    assert!(ev[1]["payload"].get("new_description").is_none());
    assert!(ev[1]["payload"].get("old_unit_id").is_none());
    assert!(ev[1]["payload"].get("new_unit_id").is_none());
    assert!(ev[1]["actor_id"].is_string(), "updater is the actor");
}

#[tokio::test]
async fn report_update_with_unchanged_fields_emits_nothing() {
    let (ctx, pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let manager = format!("Bearer {}", ctx.manager_jwt);
    let tenant = format!("Bearer {}", ctx.tenant_jwt);

    let report_id = create_report(&server, &tenant, "Titre stable").await;

    // Identical payload: no field actually changed, so no `updated` event.
    let resp = server
        .put(&format!("/api/v1/reports/{report_id}"))
        .add_header("Authorization", &manager)
        .json(&json!({ "title": "Titre stable" }))
        .await;
    assert_eq!(resp.status_code(), StatusCode::NO_CONTENT);

    let ev = events_for(&pool, "report", &report_id).await;
    assert_eq!(ev.len(), 1, "no-op update must not emit");
    assert_eq!(ev[0]["action"], json!("created"));
}

#[tokio::test]
async fn report_delete_emits_deleted_readable_after_entity_gone() {
    let (ctx, pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let manager = format!("Bearer {}", ctx.manager_jwt);
    let tenant = format!("Bearer {}", ctx.tenant_jwt);

    let report_id = create_report(&server, &tenant, "À supprimer").await;

    let resp = server
        .delete(&format!("/api/v1/reports/{report_id}"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(resp.status_code(), StatusCode::NO_CONTENT);

    let gone = server
        .get(&format!("/api/v1/reports/{report_id}"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(gone.status_code(), StatusCode::NOT_FOUND);

    // The deletion event survives the entity's disappearance (no join needed).
    let ev = events_for(&pool, "report", &report_id).await;
    assert_eq!(ev.len(), 2);
    assert_eq!(ev[1]["action"], json!("deleted"));
    assert_eq!(ev[1]["payload"], json!({ "deleted": true }));
    assert!(ev[1]["actor_id"].is_string());

    // And it stays readable through the API, not only through SQL.
    let timeline = server
        .get(&format!("/api/v1/reports/{report_id}/timeline"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(timeline.status_code(), StatusCode::OK);
    let events = timeline.json::<Value>();
    let actions: Vec<String> = events
        .as_array()
        .expect("timeline array")
        .iter()
        .map(|e| e["action"].as_str().unwrap_or_default().to_string())
        .collect();
    assert!(actions.contains(&"deleted".to_string()));
}

#[tokio::test]
async fn report_comment_emits_comment_added_without_body_or_name() {
    let (ctx, pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let manager = format!("Bearer {}", ctx.manager_jwt);
    let tenant = format!("Bearer {}", ctx.tenant_jwt);

    let report_id = create_report(&server, &tenant, "Commentaire").await;
    let body = "MARQUEUR_UNIQUE_CORPS_7841";

    let resp = server
        .post(&format!("/api/v1/reports/{report_id}/comments"))
        .add_header("Authorization", &manager)
        .json(&json!({ "body": body }))
        .await;
    assert_eq!(resp.status_code(), StatusCode::CREATED);
    let comment_id = resp.json::<Value>()["id"]
        .as_str()
        .expect("comment id")
        .to_string();

    let ev = events_for(&pool, "report", &report_id).await;
    assert_eq!(ev.len(), 2);
    assert_eq!(ev[1]["action"], json!("comment_added"));
    assert_eq!(ev[1]["payload"]["comment_id"], json!(comment_id));
    // The actor is already the event author; a second copy of the id would
    // survive an anonymisation of the account it points to.
    assert!(ev[1]["payload"].get("author_id").is_none());
    assert_eq!(ev[1]["payload"].as_object().unwrap().len(), 1);
    let raw = serde_json::to_string(&ev[1]["payload"]).unwrap();
    assert!(
        !raw.contains(body),
        "comment body must not leak into the payload"
    );
    assert!(
        !raw.contains("Rbac"),
        "a person's name must not leak into the payload"
    );
}

#[tokio::test]
async fn report_document_detach_emits_document_detached() {
    let (ctx, pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let manager = format!("Bearer {}", ctx.manager_jwt);
    let tenant = format!("Bearer {}", ctx.tenant_jwt);

    let report_id = create_report(&server, &tenant, "Pièce jointe").await;

    let document_id: uuid::Uuid = sqlx::query_scalar(
        r#"INSERT INTO document (building_id, uploaded_by, original_name, storage_path,
           bucket, mime_type, size_bytes, visible_to_roles, category)
           VALUES ($1, $2, 'photo.jpg', 'staging/photo.jpg', 'bucket', 'image/jpeg', 100,
                   ARRAY['manager']::user_role[], 'libre')
           RETURNING id"#,
    )
    .bind(ctx.building_id)
    .bind(ctx.manager_id)
    .fetch_one(&pool)
    .await
    .expect("insert document");
    sqlx::query("INSERT INTO report_document (report_id, document_id) VALUES ($1::uuid, $2)")
        .bind(&report_id)
        .bind(document_id)
        .execute(&pool)
        .await
        .expect("link document");

    let resp = server
        .delete(&format!(
            "/api/v1/reports/{report_id}/documents/{document_id}"
        ))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(resp.status_code(), StatusCode::NO_CONTENT);

    let ev = events_for(&pool, "report", &report_id).await;
    assert_eq!(ev.len(), 2);
    assert_eq!(ev[1]["action"], json!("document_detached"));
    assert_eq!(ev[1]["payload"]["document_id"], json!(document_id));
    assert!(ev[1]["actor_id"].is_string());
}

#[tokio::test]
async fn task_delete_emits_deleted() {
    let (ctx, pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let manager = format!("Bearer {}", ctx.manager_jwt);

    let task_id = create_task(&server, &manager, "Tâche à supprimer").await;
    assert_eq!(events_for(&pool, "task", &task_id).await.len(), 1);

    let resp = server
        .delete(&format!("/api/v1/tasks/{task_id}"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(resp.status_code(), StatusCode::NO_CONTENT);

    let ev = events_for(&pool, "task", &task_id).await;
    assert_eq!(ev.len(), 2);
    assert_eq!(ev[1]["action"], json!("deleted"));
    assert_eq!(ev[1]["payload"], json!({ "deleted": true }));
    assert!(ev[1]["actor_id"].is_string());
}

#[tokio::test]
async fn task_revoke_token_emits_link_revoked_only_when_token_existed() {
    let (ctx, pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let manager = format!("Bearer {}", ctx.manager_jwt);

    // With a token: revoking clears it and emits exactly one link_revoked.
    let with_token = create_task(&server, &manager, "Avec lien").await;
    let token_gen = server
        .post(&format!("/api/v1/tasks/{with_token}/vendor-token"))
        .add_header("Authorization", &manager)
        .await;
    assert!(token_gen.status_code().is_success());

    let resp = server
        .delete(&format!("/api/v1/tasks/{with_token}/vendor-token"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(resp.status_code(), StatusCode::NO_CONTENT);

    let ev = events_for(&pool, "task", &with_token).await;
    let revocations = ev
        .iter()
        .filter(|e| e["action"] == json!("link_revoked"))
        .count();
    assert_eq!(revocations, 1);
    let revoked = ev
        .iter()
        .find(|e| e["action"] == json!("link_revoked"))
        .expect("link_revoked");
    assert!(
        revoked["payload"].is_null(),
        "no technical token detail in payload"
    );

    // Without a token: revoking is a no-op and must not emit a phantom event.
    let blank = create_task(&server, &manager, "Sans lien").await;
    let resp = server
        .delete(&format!("/api/v1/tasks/{blank}/vendor-token"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(resp.status_code(), StatusCode::NO_CONTENT);

    let ev = events_for(&pool, "task", &blank).await;
    assert_eq!(ev.len(), 1, "no phantom link_revoked for a tokenless task");
    assert_eq!(ev[0]["action"], json!("created"));
}

#[tokio::test]
async fn comment_appears_in_report_timeline() {
    let (ctx, _pool) = common::rbac_setup().await;
    let server = common::test_server().await;
    let manager = format!("Bearer {}", ctx.manager_jwt);
    let tenant = format!("Bearer {}", ctx.tenant_jwt);

    let report_id = create_report(&server, &tenant, "Commentaire timeline").await;

    let resp = server
        .post(&format!("/api/v1/reports/{report_id}/comments"))
        .add_header("Authorization", &manager)
        .json(&json!({ "body": "Réponse prochaine" }))
        .await;
    assert_eq!(resp.status_code(), StatusCode::CREATED);
    let comment_id = resp.json::<Value>()["id"]
        .as_str()
        .expect("comment id")
        .to_string();

    // The comment body is readable by manager and board only, so its existence
    // must not reach a co-owner's timeline: same rule as the comment itself.
    let tenant_timeline = server
        .get(&format!("/api/v1/reports/{report_id}/timeline"))
        .add_header("Authorization", &tenant)
        .await;
    assert_eq!(tenant_timeline.status_code(), StatusCode::OK);
    assert!(
        tenant_timeline
            .json::<Vec<Value>>()
            .iter()
            .all(|e| e["action"] != json!("comment_added")),
        "a co-owner must not see the comment event"
    );

    let manager_timeline = server
        .get(&format!("/api/v1/reports/{report_id}/timeline"))
        .add_header("Authorization", &manager)
        .await;
    assert_eq!(manager_timeline.status_code(), StatusCode::OK);
    let events = manager_timeline.json::<Vec<Value>>();
    let comment_ev = events
        .iter()
        .find(|e| e["action"] == json!("comment_added"))
        .expect("comment_added visible to the manager");
    assert_eq!(comment_ev["payload"]["comment_id"], json!(comment_id));
}
