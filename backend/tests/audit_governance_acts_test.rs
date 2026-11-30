mod common;

use axum::http::StatusCode;
use chrono::NaiveDate;
use serde_json::{Value, json};
use uuid::Uuid;

async fn audit_rows(
    pool: &sqlx::PgPool,
    entity_id: Uuid,
) -> Vec<(String, Option<Value>, Option<Value>)> {
    sqlx::query_as::<_, (String, Option<Value>, Option<Value>)>(
        "SELECT operation, old_values, new_values FROM audit_log
         WHERE entity_id = $1 ORDER BY changed_at, id",
    )
    .bind(entity_id)
    .fetch_all(pool)
    .await
    .expect("audit_log")
}

fn uuid_of(value: &Value) -> Uuid {
    value["id"].as_str().expect("id").parse().expect("uuid")
}

async fn seed_unit(pool: &sqlx::PgPool, building_id: Uuid, number: &str) -> Uuid {
    let unit = laruche::db::unit::create(
        pool,
        building_id,
        laruche::db::unit::CreateUnitInput {
            unit_number: number.to_string(),
            unit_type: "apartment".to_string(),
            block: None,
            staircase: None,
            floor: None,
            description: None,
        },
    )
    .await
    .expect("unit");
    let key_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO allocation_key (id, building_id, name, key_type)
         VALUES ($1, $2, 'Charges générales', 'general'::allocation_key_type)",
    )
    .bind(key_id)
    .bind(building_id)
    .execute(pool)
    .await
    .expect("allocation_key");
    sqlx::query(
        "INSERT INTO unit_allocation_key (unit_id, key_id, share_value)
         VALUES ($1, $2, 1000)",
    )
    .bind(unit.id)
    .bind(key_id)
    .execute(pool)
    .await
    .expect("unit_allocation_key");
    unit.id
}

async fn attach_notice_document(
    pool: &sqlx::PgPool,
    meeting_id: Uuid,
    building_id: Uuid,
    actor: Uuid,
) {
    let document_id: Uuid = sqlx::query_scalar(
        "INSERT INTO document (building_id, original_name, storage_path, bucket, mime_type,
                               size_bytes, visible_to_roles, uploaded_by)
         VALUES ($1, 'convocation.pdf', $2, 'test', 'application/pdf', 1, ARRAY['manager']::user_role[], $3)
         RETURNING id",
    )
    .bind(building_id)
    .bind(format!("{meeting_id}/convocation.pdf"))
    .bind(actor)
    .fetch_one(pool)
    .await
    .expect("document");
    sqlx::query(
        "INSERT INTO general_meeting_document (meeting_id, document_id, kind)
         VALUES ($1, $2, 'notice')",
    )
    .bind(meeting_id)
    .bind(document_id)
    .execute(pool)
    .await
    .expect("meeting document");
}

async fn call_meeting(pool: &sqlx::PgPool, meeting_id: Uuid, building_id: Uuid, actor: Uuid) {
    attach_notice_document(pool, meeting_id, building_id, actor).await;
    laruche::db::assembly::call(
        pool,
        meeting_id,
        building_id,
        laruche::api::assemblies::CallMeetingInput {
            channel: laruche::api::assemblies::ConvocationChannelDto::Lrar,
            sent_at: None,
        },
        Some(actor),
    )
    .await
    .expect("call");
}

async fn seed_manager(pool: &sqlx::PgPool) -> (Uuid, Uuid, String) {
    let cfg = common::test_config().await;
    let building_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO building (id, name, address_line1, postal_code, city, shares_total) \
         VALUES ($1, 'AuditActsBuilding', '1 rue Audit', '75001', 'Paris', 1000)",
    )
    .bind(building_id)
    .execute(pool)
    .await
    .expect("building");
    let manager_id =
        common::rbac_insert_user(pool, &cfg, building_id, laruche::domain::Role::Manager).await;
    let manager_jwt = laruche::auth::jwt::generate_access_token(
        manager_id,
        building_id,
        vec![laruche::domain::Role::Manager],
        &cfg.auth.jwt_secret,
        cfg.auth.access_token_ttl_secs,
    )
    .expect("jwt");
    (building_id, manager_id, manager_jwt)
}

async fn seed_meeting(pool: &sqlx::PgPool, building_id: Uuid, actor: Uuid) -> Uuid {
    let meeting = laruche::db::assembly::create(
        pool,
        building_id,
        actor,
        laruche::api::assemblies::CreateMeetingInput {
            meeting_type: laruche::api::assemblies::MeetingTypeDto::Annual,
            meeting_date: chrono::Utc::now() + chrono::Duration::days(30),
            location: Some("Salle commune".to_string()),
            agenda: Some("Budget".to_string()),
        },
    )
    .await
    .expect("meeting");
    meeting.id
}

async fn seed_resolution(
    pool: &sqlx::PgPool,
    meeting_id: Uuid,
    building_id: Uuid,
    actor: Uuid,
    number: i32,
) -> Uuid {
    let resolution = laruche::db::assembly::create_resolution(
        pool,
        meeting_id,
        building_id,
        laruche::api::assemblies::CreateResolutionInput {
            title: format!("Resolution {number}"),
            description: None,
            vote_type: "simple_majority".into(),
            number,
        },
        Some(actor),
    )
    .await
    .expect("resolution");
    uuid_of(&resolution)
}

async fn start_meeting(pool: &sqlx::PgPool, meeting_id: Uuid, building_id: Uuid, actor: Uuid) {
    call_meeting(pool, meeting_id, building_id, actor).await;
    laruche::db::assembly::start(
        pool,
        meeting_id,
        building_id,
        laruche::api::assemblies::StartMeetingInput {
            president_name: "President de seance".into(),
            president_user_id: Some(actor),
            secretary_name: "Secretaire de seance".into(),
            secretary_user_id: Some(actor),
            scrutineers: vec![],
        },
        Some(actor),
    )
    .await
    .expect("start");
}

async fn save_attendance(
    pool: &sqlx::PgPool,
    meeting_id: Uuid,
    building_id: Uuid,
    unit_id: Uuid,
    mode: laruche::api::assemblies::MeetingAttendanceModeDto,
    actor: Uuid,
) {
    laruche::db::assembly::save_attendance(
        pool,
        meeting_id,
        building_id,
        vec![laruche::api::assemblies::MeetingAttendanceInputEntry {
            unit_id,
            mode,
            representative_name: None,
        }],
        Some(actor),
    )
    .await
    .expect("save attendance");
}

#[tokio::test]
async fn calling_a_meeting_journals_the_notice_date_it_writes() {
    let (server, pool) = common::isolated_test_server_with_pool().await;
    let (building_id, manager_id, manager_jwt) = seed_manager(&pool).await;
    let meeting_id = seed_meeting(&pool, building_id, manager_id).await;
    attach_notice_document(&pool, meeting_id, building_id, manager_id).await;

    let response = server
        .post(&format!("/api/v1/meetings/{meeting_id}/call"))
        .add_header("Authorization", &format!("Bearer {manager_jwt}"))
        .json(&json!({
            "channel": "lrar",
            "sent_at": "2020-01-01T09:00:00Z",
        }))
        .await;
    assert_eq!(response.status_code(), StatusCode::NO_CONTENT);

    let rows = audit_rows(&pool, meeting_id).await;
    let (operation, old, new) = rows
        .iter()
        .find(|(op, _, _)| op == "CALL")
        .expect("call row");
    assert_eq!(operation, "CALL");
    let old = old.as_ref().expect("old values");
    assert!(
        old["notice_date"].is_null(),
        "no notice date before the call"
    );
    let new = new.as_ref().expect("new values");
    let notice_date = new["notice_date"]
        .as_str()
        .expect("the notice date is journalled");
    let notice_date = NaiveDate::parse_from_str(notice_date, "%Y-%m-%d").expect("date");
    assert_eq!(
        notice_date,
        chrono::Utc::now().date_naive(),
        "the journalled date is the one the update wrote, not the one claimed by the caller"
    );
    assert_eq!(
        new["convocation_sent_at"],
        json!("2020-01-01T09:00:00Z"),
        "the claimed date stays visible, next to the effective one"
    );
}

#[tokio::test]
async fn attendance_is_journalled_with_the_state_before_and_after() {
    use laruche::api::assemblies::MeetingAttendanceModeDto;

    let (ctx, pool) = common::rbac_setup().await;
    let unit_id = seed_unit(&pool, ctx.building_id, "A1").await;
    let meeting_id = seed_meeting(&pool, ctx.building_id, ctx.manager_id).await;
    start_meeting(&pool, meeting_id, ctx.building_id, ctx.manager_id).await;

    save_attendance(
        &pool,
        meeting_id,
        ctx.building_id,
        unit_id,
        MeetingAttendanceModeDto::Present,
        ctx.manager_id,
    )
    .await;
    save_attendance(
        &pool,
        meeting_id,
        ctx.building_id,
        unit_id,
        MeetingAttendanceModeDto::Proxy,
        ctx.manager_id,
    )
    .await;

    let rows = audit_rows(&pool, meeting_id).await;
    let attendance: Vec<_> = rows.iter().filter(|(op, _, _)| op == "UPDATE").collect();
    assert_eq!(attendance.len(), 2, "one line per attendance save");

    let before = attendance[0].2.as_ref().expect("first state");
    let (_, old, new) = attendance[1];
    let old = old.as_ref().expect("state before the correction");
    let new = new.as_ref().expect("state after the correction");
    assert_eq!(
        before[0]["unit_id"],
        json!(unit_id),
        "the first save already carries the attendance list"
    );
    assert_eq!(before[0]["mode"], json!("present"));
    assert_eq!(old[0]["mode"], json!("present"));
    assert_eq!(new[0]["mode"], json!("proxy"));
    assert_ne!(
        old, new,
        "a quorum correction must show the state before it, not only after"
    );
}

#[tokio::test]
async fn a_vote_is_journalled_without_the_voter_identity() {
    let (ctx, pool) = common::rbac_setup().await;
    let unit_id = seed_unit(&pool, ctx.building_id, "A2").await;
    let meeting_id = seed_meeting(&pool, ctx.building_id, ctx.manager_id).await;
    start_meeting(&pool, meeting_id, ctx.building_id, ctx.manager_id).await;
    let resolution_id =
        seed_resolution(&pool, meeting_id, ctx.building_id, ctx.manager_id, 1).await;

    laruche::db::assembly::cast_vote(
        &pool,
        meeting_id,
        resolution_id,
        ctx.building_id,
        ctx.coowner_id,
        laruche::api::assemblies::VoteInput {
            unit_id,
            position: "in_favor".into(),
            proxy_for: None,
        },
    )
    .await
    .expect("vote");

    let rows = audit_rows(&pool, resolution_id).await;
    let (_, _, new) = rows
        .iter()
        .find(|(op, _, _)| op == "VOTE")
        .expect("vote row");
    let payload = new.as_ref().expect("new values");
    assert_eq!(payload["unit_id"], json!(unit_id));
    let raw = payload.to_string();
    assert!(!raw.contains("Rbac"), "no name may enter the probative row");
    assert!(!raw.contains('@'), "no address may enter the probative row");
}

#[tokio::test]
async fn reordering_resolutions_writes_one_aggregated_row() {
    let (ctx, pool) = common::rbac_setup().await;
    let meeting_id = seed_meeting(&pool, ctx.building_id, ctx.manager_id).await;

    let mut ids = Vec::new();
    for number in 1..=3 {
        ids.push(seed_resolution(&pool, meeting_id, ctx.building_id, ctx.manager_id, number).await);
    }
    ids.reverse();

    laruche::db::assembly::reorder_resolutions(
        &pool,
        meeting_id,
        ctx.building_id,
        ids.clone(),
        Some(ctx.manager_id),
    )
    .await
    .expect("reorder");

    let rows = audit_rows(&pool, meeting_id).await;
    let reorder = rows
        .iter()
        .find(|(op, old, _)| op == "UPDATE" && old.is_some())
        .expect("reorder row");
    assert_eq!(
        reorder.1.as_ref().unwrap()["ordered_ids"],
        json!([ids[2], ids[1], ids[0]]),
        "the order before the reorder"
    );
    assert_eq!(
        reorder.2.as_ref().unwrap()["ordered_ids"],
        json!(ids),
        "the order after the reorder"
    );
}
