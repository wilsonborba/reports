mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{json, Value};

async fn call_with_headers(
    t: &TestApp,
    method: &str,
    uri: &str,
    user: Option<&str>,
    headers: &[(&str, &str)],
    mut body: Option<Value>,
) -> (StatusCode, Value) {
    if method == "POST" && uri.starts_with("/me/projects/") && uri.ends_with("/items") {
        if let Some(object) = body.as_mut().and_then(Value::as_object_mut) {
            object.entry("source_app").or_insert(json!("reports"));
        }
    }
    let mut hdrs: Vec<(&str, &str)> = headers.to_vec();
    if let Some(u) = user {
        hdrs.push(("x-uuid", u));
    }
    let (status, val, _) = t.call(method, uri, &hdrs, body).await;
    (status, val)
}

const USER_1: &str = "11111111-1111-4111-8111-111111111111";
const USER_2: &str = "22222222-2222-4222-8222-222222222222";

#[tokio::test]
async fn owner_api_create_idempotency_limits_if_match_visibility_and_delete() {
    let t = TestApp::new().await;
    t.seed_cortex().await;
    let (status, value) = t
        .service(
            "PUT",
            "/projects/annotations/admin/project",
            json!({"name":{"en":"Annotations"}}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{value}");
    seed_owner_chart_template(&t).await;

    // Invalid mapping is rejected before storage.
    let (st, _) = call_with_headers(
        &t,
        "POST",
        "/me/projects/annotations/items",
        Some(USER_1),
        &[],
        Some(json!({
            "template_id": "bar-v1",
            "template_version": 1,
            "mapping": {},
            "rows": [{ "x": "A", "y": 10 }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Oversize (> 1000 records) is rejected before storage.
    let many_rows: Vec<Value> = (0..1001).map(|i| json!({ "x": i, "y": i })).collect();
    let (st, _) = call_with_headers(
        &t,
        "POST",
        "/me/projects/annotations/items",
        Some(USER_1),
        &[],
        Some(json!({
            "template_id": "bar-v1",
            "template_version": 1,
            "mapping": { "x": "x", "y": "y" },
            "rows": many_rows
        })),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Idempotent create with Idempotency-Key creates one item.
    let payload = json!({
        "title": "My Personal Chart",
        "template_id": "bar-v1",
        "template_version": 1,
        "mapping": { "category": "x", "value": "y" },
        "config": { "legend": true },
        "rows": [{ "x": "A", "y": 10 }, { "x": "B", "y": 20 }]
    });
    let (st1, created1) = call_with_headers(
        &t,
        "POST",
        "/me/projects/annotations/items",
        Some(USER_1),
        &[("idempotency-key", "req-abc")],
        Some(payload.clone()),
    )
    .await;
    assert_eq!(st1, StatusCode::CREATED);
    let item_id = created1["item"]["id"].as_str().unwrap().to_string();
    assert_eq!(created1["item"]["audience"], "personal");
    assert_eq!(created1["item"]["owner_id"], USER_1);
    let (read_status, restored) = call_with_headers(
        &t,
        "GET",
        &format!("/me/items/{item_id}"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(read_status, StatusCode::OK);
    // Notes verifies this authoritative field before recovering a recorded receipt.
    assert_eq!(restored["item"]["owner_id"], USER_1);
    assert_eq!(restored["item"]["id"], item_id);
    let etag1 = created1["item"]["etag"].as_str().unwrap().to_string();
    let slug = created1["item"]["report_slug"].as_str().unwrap();
    let (status, preview) = call_with_headers(
        &t,
        "GET",
        &format!("/projects/annotations/reports/{slug}/datasets/primary"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["visual"]["template"], "bar-v1");
    assert_eq!(preview["visual"]["mapping"]["value"], json!(["y"]));
    assert_eq!(preview["visual"]["options"]["legend"], "true");

    // A pre-upgrade chart has valid stored metadata but no visual projection.
    sqlx::query(
        "DELETE FROM report_card_visuals WHERE project_slug='annotations' AND report_slug=$1",
    )
    .bind(slug)
    .execute(&t.state.stores.db.pool)
    .await
    .unwrap();
    let (status, legacy_preview) = call_with_headers(
        &t,
        "GET",
        &format!("/projects/annotations/reports/{slug}/datasets/primary"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(legacy_preview["visual"]["template"], "bar-v1");

    let (st2, created2) = call_with_headers(
        &t,
        "POST",
        "/me/projects/annotations/items",
        Some(USER_1),
        &[("idempotency-key", "req-abc")],
        Some(payload),
    )
    .await;
    assert_eq!(st2, StatusCode::OK);
    assert_eq!(created2["item"]["id"], item_id);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM report_card_visuals WHERE report_slug=$1"
        )
        .bind(slug)
        .fetch_one(&t.state.stores.db.pool)
        .await
        .unwrap(),
        1
    );

    // Other user cannot read, replace, patch, or delete user-1's item.
    let (st, _) = call_with_headers(
        &t,
        "GET",
        &format!("/me/items/{item_id}"),
        Some(USER_2),
        &[],
        None,
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Replace dataset without matching If-Match returns 409; with matching If-Match succeeds.
    let (st, _) = call_with_headers(
        &t,
        "PUT",
        &format!("/me/items/{item_id}/dataset"),
        Some(USER_1),
        &[("if-match", "\"wrong-etag\"")],
        Some(json!({ "rows": [{ "x": "C", "y": 30 }] })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (st, replaced) = call_with_headers(
        &t,
        "PUT",
        &format!("/me/items/{item_id}/dataset"),
        Some(USER_1),
        &[("if-match", &etag1)],
        Some(json!({ "rows": [{ "x": "C", "y": 30 }] })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(replaced["item"]["row_count"], 1);
    assert_ne!(replaced["item"]["etag"], etag1);
    let (status, preview) = call_with_headers(
        &t,
        "GET",
        &format!("/projects/annotations/reports/{slug}/datasets/primary"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["visual"]["template"], "bar-v1");
    assert_eq!(preview["rows"][0]["y"], 30);
    let before = t
        .state
        .stores
        .docs
        .load_records("annotations", "owner-chart-v1", 5000)
        .await
        .unwrap()
        .len();
    let (status, _) = call_with_headers(
        &t,
        "POST",
        "/me/projects/annotations/items",
        Some(USER_1),
        &[],
        Some(
            json!({"template_id":"unpublished-template","template_version":1,
            "mapping":{"category":"x","value":"y"},"rows":[{"x":"A","y":12}]}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        t.state
            .stores
            .docs
            .load_records("annotations", "owner-chart-v1", 5000)
            .await
            .unwrap()
            .len(),
        before
    );

    let (status, patched_config) = call_with_headers(
        &t,
        "PATCH",
        &format!("/me/items/{item_id}"),
        Some(USER_1),
        &[],
        Some(json!({"config":{"legend":false}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{patched_config}");
    let (status, preview) = call_with_headers(
        &t,
        "GET",
        &format!("/projects/annotations/reports/{slug}/datasets/primary"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(preview["visual"]["options"]["legend"], "false");

    // Visibility change to public updates only this item's audience.
    let (st, patched) = call_with_headers(
        &t,
        "PATCH",
        &format!("/me/items/{item_id}"),
        Some(USER_1),
        &[],
        Some(json!({ "audience": "public" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(patched["item"]["audience"], "public");

    // Delete warns if reference_count > 0 unless confirm=true.
    sqlx::query("UPDATE user_chart_items SET reference_count = 2 WHERE id = $1")
        .bind(&item_id)
        .execute(&t.state.stores.db.pool)
        .await
        .unwrap();
    let (st, warn) = call_with_headers(
        &t,
        "DELETE",
        &format!("/me/items/{item_id}"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(warn["requires_confirmation"], true);
    assert_eq!(warn["reference_count"], 2);

    let (st, del) = call_with_headers(
        &t,
        "DELETE",
        &format!("/me/items/{item_id}?confirm=true"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(del["deleted"], true);
}

#[tokio::test]
async fn making_one_personal_item_public_never_exposes_another_personal_item() {
    let t = TestApp::new().await;
    t.seed_cortex().await;
    let (status, value) = t
        .service(
            "PUT",
            "/projects/annotations/admin/project",
            json!({"name":{"en":"Annotations"}}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{value}");
    seed_owner_chart_template(&t).await;

    let (st1, created1) = call_with_headers(
        &t,
        "POST",
        "/me/projects/annotations/items",
        Some(USER_1),
        &[],
        Some(json!({
            "title": "Owner Chart One",
            "template_id": "bar-v1",
            "template_version": 1,
            "mapping": { "category": "x", "value": "y" },
            "rows": [{ "x": "PublicChartRow", "y": 111 }]
        })),
    )
    .await;
    assert_eq!(st1, StatusCode::CREATED);
    let id1 = created1["item"]["id"].as_str().unwrap().to_string();
    let report1 = created1["item"]["report_slug"]
        .as_str()
        .unwrap()
        .to_string();
    let dataset1 = created1["item"]["dataset_id"].as_str().unwrap().to_string();
    let embed1 = created1["item"]["embed_url"].as_str().unwrap().to_string();

    let (st2, created2) = call_with_headers(
        &t,
        "POST",
        "/me/projects/annotations/items",
        Some(USER_1),
        &[],
        Some(json!({
            "title": "Owner Chart Two",
            "template_id": "bar-v1",
            "template_version": 1,
            "mapping": { "category": "x", "value": "y" },
            "rows": [{ "x": "SecretChartRow", "y": 222 }]
        })),
    )
    .await;
    assert_eq!(st2, StatusCode::CREATED);
    let id2 = created2["item"]["id"].as_str().unwrap().to_string();
    let report2 = created2["item"]["report_slug"]
        .as_str()
        .unwrap()
        .to_string();
    let dataset2 = created2["item"]["dataset_id"].as_str().unwrap().to_string();
    let embed2 = created2["item"]["embed_url"].as_str().unwrap().to_string();

    // Before publishing item 1, user B cannot read either item through any route.
    for (report, dataset, embed) in [
        (&report1, &dataset1, &embed1),
        (&report2, &dataset2, &embed2),
    ] {
        let (st, _) = call_with_headers(
            &t,
            "GET",
            &format!("/projects/annotations/reports/{report}"),
            Some(USER_2),
            &[],
            None,
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        let (st, _) = call_with_headers(
            &t,
            "GET",
            &format!("/projects/annotations/reports/{report}/datasets/{dataset}"),
            Some(USER_2),
            &[],
            None,
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        let (st, _) = call_with_headers(&t, "GET", embed, None, &[], None).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
    }

    // User A makes item 1 public; item 2 remains personal.
    let (st, patched) = call_with_headers(
        &t,
        "PATCH",
        &format!("/me/items/{id1}"),
        Some(USER_1),
        &[],
        Some(json!({ "audience": "public" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(patched["item"]["audience"], "public");

    // User B can read item 1 via report view, dataset page, and embed descriptor.
    let (st, rep1_view) = call_with_headers(
        &t,
        "GET",
        &format!("/projects/annotations/reports/{report1}"),
        Some(USER_2),
        &[],
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rep1_view["datasets"][0]["can_view"], true);

    let (st, ds1_page) = call_with_headers(
        &t,
        "GET",
        &format!("/projects/annotations/reports/{report1}/datasets/{dataset1}"),
        Some(USER_2),
        &[],
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let ds1_text = ds1_page.to_string();
    assert!(ds1_text.contains("PublicChartRow"));
    assert!(!ds1_text.contains("SecretChartRow"));

    let (st, embed1_desc) = call_with_headers(&t, "GET", &embed1, Some(USER_2), &[], None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(embed1_desc["embed_url"]
        .as_str()
        .unwrap()
        .contains(&report1));

    // User B still cannot read item 2 through owner API, report view, dataset page, or embed.
    let (st, _) = call_with_headers(
        &t,
        "GET",
        &format!("/me/items/{id2}"),
        Some(USER_2),
        &[],
        None,
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = call_with_headers(
        &t,
        "GET",
        &format!("/projects/annotations/reports/{report2}"),
        Some(USER_2),
        &[],
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, _) = call_with_headers(
        &t,
        "GET",
        &format!("/projects/annotations/reports/{report2}/datasets/{dataset2}"),
        Some(USER_2),
        &[],
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, _) = call_with_headers(&t, "GET", &embed2, Some(USER_2), &[], None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Owner A can still read both items.
    let (st, owner_ds2) = call_with_headers(
        &t,
        "GET",
        &format!("/projects/annotations/reports/{report2}/datasets/{dataset2}"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(owner_ds2.to_string().contains("SecretChartRow"));
}

#[tokio::test]
async fn visual_write_failure_is_retryable_without_duplicate_or_partial_data_and_config() {
    let t = TestApp::new().await;
    t.seed_cortex().await;
    let (status, value) = t
        .service(
            "PUT",
            "/projects/annotations/admin/project",
            json!({"name":{"en":"Annotations"}}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{value}");
    seed_owner_chart_template(&t).await;
    let payload = json!({"title":"Retry chart","template_id":"bar-v1","template_version":1,
        "mapping":{"category":"x","value":"y"},"config":{"legend":true},
        "rows":[{"x":"A","y":10}]});
    let fail = "CREATE TRIGGER fail_visual BEFORE INSERT ON report_card_visuals BEGIN SELECT RAISE(ABORT, 'synthetic binding failure'); END";
    sqlx::query(fail)
        .execute(&t.state.stores.db.pool)
        .await
        .unwrap();
    let (status, _) = call_with_headers(
        &t,
        "POST",
        "/me/projects/annotations/items",
        Some(USER_1),
        &[("idempotency-key", "failed-projection")],
        Some(payload.clone()),
    )
    .await;
    assert!(status.is_server_error());
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM user_chart_items WHERE idempotency_key='failed-projection'"
        )
        .fetch_one(&t.state.stores.db.pool)
        .await
        .unwrap(),
        1
    );
    sqlx::query("DROP TRIGGER fail_visual")
        .execute(&t.state.stores.db.pool)
        .await
        .unwrap();
    let (status, created) = call_with_headers(
        &t,
        "POST",
        "/me/projects/annotations/items",
        Some(USER_1),
        &[("idempotency-key", "failed-projection")],
        Some(payload),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let id = created["item"]["id"].as_str().unwrap();
    let slug = created["item"]["report_slug"].as_str().unwrap();
    let etag = created["item"]["etag"].as_str().unwrap();
    let preview_path = format!("/projects/annotations/reports/{slug}/datasets/primary");
    sqlx::query(fail)
        .execute(&t.state.stores.db.pool)
        .await
        .unwrap();
    let replace = json!({"rows":[{"x":"B","y":99}]});
    let (status, _) = call_with_headers(
        &t,
        "PUT",
        &format!("/me/items/{id}/dataset"),
        Some(USER_1),
        &[("if-match", etag)],
        Some(replace.clone()),
    )
    .await;
    assert!(status.is_server_error());
    let (_, unchanged) = call_with_headers(
        &t,
        "GET",
        &format!("/me/items/{id}"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(unchanged["item"]["etag"], etag);
    assert_eq!(unchanged["rows"][0]["y"], 10);
    let (_, preview) = call_with_headers(&t, "GET", &preview_path, Some(USER_1), &[], None).await;
    assert_eq!(preview["rows"][0]["y"], 10);
    assert_eq!(preview["visual"]["template"], "bar-v1");
    let (status, _) = call_with_headers(
        &t,
        "PATCH",
        &format!("/me/items/{id}"),
        Some(USER_1),
        &[],
        Some(json!({"config":{"legend":false}})),
    )
    .await;
    assert!(status.is_server_error());
    let (_, unchanged) = call_with_headers(
        &t,
        "GET",
        &format!("/me/items/{id}"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(unchanged["config"]["legend"], true);
    assert_eq!(unchanged["item"]["etag"], etag);
    sqlx::query("DROP TRIGGER fail_visual")
        .execute(&t.state.stores.db.pool)
        .await
        .unwrap();
    let (status, replaced) = call_with_headers(
        &t,
        "PUT",
        &format!("/me/items/{id}/dataset"),
        Some(USER_1),
        &[("if-match", etag)],
        Some(replace),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{replaced}");
    let (status, _) = call_with_headers(
        &t,
        "PATCH",
        &format!("/me/items/{id}"),
        Some(USER_1),
        &[],
        Some(json!({"config":{"legend":false}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, preview) = call_with_headers(&t, "GET", &preview_path, Some(USER_1), &[], None).await;
    assert_eq!(preview["rows"][0]["y"], 99);
    assert_eq!(preview["visual"]["options"]["legend"], "false");
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM user_chart_items WHERE idempotency_key='failed-projection'"
        )
        .fetch_one(&t.state.stores.db.pool)
        .await
        .unwrap(),
        1
    );
}

#[tokio::test]
async fn owner_source_order_preserves_equal_categories_reopen_sort_filter_page_and_access() {
    use reports::dal::{calculations, catalog};
    use reports::domain::datasets::spec::{FilterSpec, SortSpec};
    let t = TestApp::new().await;
    t.seed_cortex().await;
    let (status, value) = t
        .service(
            "PUT",
            "/projects/annotations/admin/project",
            json!({"name":{"en":"Annotations"}}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{value}");
    seed_owner_chart_template(&t).await;
    let labels = [
        "Z", "A", "Z", "M", "A", "Q", "Z", "B", "R", "A", "C", "Z", "A", "N",
    ];
    let rows: Vec<Value> = labels
        .iter()
        .enumerate()
        .map(|(i, x)| json!({"x":x,"y":i+1}))
        .collect();
    let (status,created)=call_with_headers(&t,"POST","/me/projects/annotations/items",Some(USER_1),&[],
        Some(json!({"template_id":"bar-v1","template_version":1,"mapping":{"category":"x","value":"y"},"rows":rows}))).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let slug = created["item"]["report_slug"].as_str().unwrap();
    let path = format!("/projects/annotations/reports/{slug}/datasets/primary");
    let (_, preview) = call_with_headers(&t, "GET", &path, Some(USER_1), &[], None).await;
    assert_eq!(preview["rows"], json!(rows));
    let record = catalog::get_dataset(&t.state.stores.db, "annotations", slug, "primary")
        .await
        .unwrap()
        .unwrap();
    t.state
        .datasets
        .records_changed("annotations", record.spec.source.as_deref().unwrap())
        .await;
    let (_, reopened) = call_with_headers(&t, "GET", &path, Some(USER_1), &[], None).await;
    assert_eq!(reopened["rows"], json!(rows));
    let (_, page) = call_with_headers(
        &t,
        "GET",
        &format!("{path}?offset=3&limit=4"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(page["rows"], json!(&rows[3..7]));
    let mut calc = calculations::get(
        &t.state.stores.db,
        "annotations",
        &record.calculation_id,
        record.calculation_version,
    )
    .await
    .unwrap()
    .unwrap();
    calc.version += 1;
    calc.status = "draft".into();
    calc.definition.sort = vec![SortSpec {
        field: "x".into(),
        desc: false,
    }];
    calc.definition.filters = vec![FilterSpec {
        field: "x".into(),
        label: Default::default(),
        filter_type: "category".into(),
        scope: None,
    }];
    calculations::save_draft(&t.state.stores.db, &calc)
        .await
        .unwrap();
    calculations::publish(&t.state.stores.db, &calc)
        .await
        .unwrap();
    let mut sorted_record = record;
    sorted_record.calculation_version = calc.version;
    sorted_record.spec = calc.definition;
    catalog::upsert_dataset(&t.state.stores.db, &sorted_record)
        .await
        .unwrap();
    let (_, filtered) = call_with_headers(
        &t,
        "GET",
        &format!("{path}?f.x=Z&offset=1&limit=2"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(filtered["rows"], json!([rows[2], rows[6]]));
    let mut expected = rows.clone();
    expected.sort_by(|a, b| a["x"].as_str().unwrap().cmp(b["x"].as_str().unwrap()));
    let (_, sorted) = call_with_headers(
        &t,
        "GET",
        &format!("{path}?offset=2&limit=3"),
        Some(USER_1),
        &[],
        None,
    )
    .await;
    assert_eq!(sorted["rows"], json!(&expected[2..5]));
    let (status, foreign) = call_with_headers(&t, "GET", &path, Some(USER_2), &[], None).await;
    assert!(!status.is_success());
    assert!(foreign.get("rows").is_none());
}

#[tokio::test]
async fn annotations_destination_blocks_direct_bypass_and_legacy_edits_but_preserves_reads() {
    let t = TestApp::new().await;
    t.seed_cortex().await;
    seed_owner_chart_template(&t).await;
    let (status, value) = t
        .service(
            "PUT",
            "/projects/annotations/admin/project",
            json!({"name":{"en":"Annotations"}}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{value}");
    let input = json!({"source_app":"annotations","template_id":"bar-v1","template_version":1,"mapping":{"category":"x","value":"y"},"rows":[{"x":"A","y":10}]});
    let (status, _) = call_with_headers(
        &t,
        "POST",
        "/me/projects/cortex/items",
        Some(USER_1),
        &[],
        Some(input.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // source_app is content metadata, never authority to select a system project.
    for source in ["reports", "cortex", "custom"] {
        let mut spoofed = input.clone();
        spoofed["source_app"] = json!(source);
        let (status, _) = call_with_headers(
            &t,
            "POST",
            "/me/projects/cortex/items",
            Some(USER_1),
            &[],
            Some(spoofed),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let (status, first) = call_with_headers(
        &t,
        "POST",
        "/me/projects/annotations/items",
        Some(USER_1),
        &[("idempotency-key", "annotation-intent")],
        Some(input.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{first}");
    let (status, replay) = call_with_headers(
        &t,
        "POST",
        "/me/projects/annotations/items",
        Some(USER_1),
        &[("idempotency-key", "annotation-intent")],
        Some(input.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first["item"]["id"], replay["item"]["id"]);
    let (status, _) = call_with_headers(
        &t,
        "GET",
        &format!("/me/items/{}", first["item"]["id"].as_str().unwrap()),
        Some(USER_2),
        &[],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, legacy) = call_with_headers(
        &t,
        "POST",
        "/me/projects/cortex/items",
        Some(USER_1),
        &[("x-access-level", "1")],
        Some(input),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{legacy}");
    let uri = format!("/me/items/{}", legacy["item"]["id"].as_str().unwrap());
    // Even an older resource labeled as another app cannot bypass the destination policy.
    sqlx::query("UPDATE user_chart_items SET source_app='reports' WHERE id=$1")
        .bind(legacy["item"]["id"].as_str().unwrap())
        .execute(&t.state.stores.db.pool)
        .await
        .unwrap();
    let (status, _) = call_with_headers(
        &t,
        "PATCH",
        &uri,
        Some(USER_1),
        &[],
        Some(json!({"audience":"public"})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = call_with_headers(
        &t,
        "PUT",
        &format!("{uri}/dataset"),
        Some(USER_1),
        &[("if-match", legacy["item"]["etag"].as_str().unwrap())],
        Some(json!({"rows":[{"x":"A","y":99}]})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, read) = call_with_headers(&t, "GET", &uri, Some(USER_1), &[], None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(read["rows"][0]["y"], 10);
    let (status, changed) = call_with_headers(
        &t,
        "PATCH",
        &uri,
        Some(USER_1),
        &[
            ("x-access-level", "1"),
            ("if-match", read["item"]["etag"].as_str().unwrap()),
        ],
        Some(json!({"config":{"legend":false}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{changed}");
}
