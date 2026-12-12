mod common;
use axum::http::StatusCode;
use common::*;
use reports::dal::DocumentStore;
use serde_json::{json, Value};

async fn setup() -> TestApp {
    let t = TestApp::new().await;
    t.seed_cortex().await;
    assert_eq!(
        t.ingest(json!([
            event("row-a", "alpha", "m1", 10, 50, true),
            event("row-b", "beta", "m2", 20, 70, true)
        ]))
        .await
        .0,
        StatusCode::CREATED
    );
    let (status, body) = t.service("POST", "/projects/cortex/admin/templates", json!({
        "template_id":"user-bar","version":1,"kind":"chart","visual":"bar","title":{"en":"Bar"},
        "slots":[
            {"slot_name":"category","role":"dimension","is_required":true,"min_count":1,"max_count":1,"accepted_types":["string"]},
            {"slot_name":"value","role":"measure","is_required":true,"min_count":1,"max_count":1,"accepted_types":["float"]}
        ]
    })).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(
        t.service(
            "POST",
            "/projects/cortex/admin/templates/user-bar/versions/1/publish",
            json!({})
        )
        .await
        .0,
        StatusCode::OK
    );
    t
}
fn input() -> Value {
    json!({
        "template_id":"user-bar","template_version":1,
        "source":{"project":"cortex","report":"token-usage","dataset":"tokens-by-provider"},
        "mapping":{"category":["provider"],"value":["tokens"]},"config":{},"ttl_seconds":300
    })
}
async fn create(t: &TestApp, user: &str) -> (StatusCode, Value) {
    let (status, body, _) = t
        .call(
            "POST",
            "/me/render_jobs",
            &[("x-uuid", user)],
            Some(input()),
        )
        .await;
    (status, body)
}

#[tokio::test]
async fn user_jobs_preserve_captured_rows_and_hide_other_users_and_legacy_jobs() {
    let t = setup().await;
    let (status, job) = create(&t, ALICE).await;
    assert_eq!(status, StatusCode::CREATED, "{job}");
    assert_eq!(job["rows"].as_array().unwrap().len(), 2);
    assert!(job.get("owner_user_uuid").is_none());
    let fields = job["fields"].as_array().unwrap();
    assert!(fields
        .iter()
        .any(|field| field["name"] == "provider" && field["type"] == "string"));
    assert!(serde_json::to_vec(&job).unwrap().len() <= 1_048_576);
    let id = job["job_id"].as_str().unwrap();
    let path = format!("/me/render_jobs/{id}");
    let (status, read, headers) = t.call("GET", &path, &[("x-uuid", ALICE)], None).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read, job);
    assert_eq!(headers["cache-control"], "private, no-store");
    assert_eq!(
        t.get(&path, &[("x-uuid", BOB)]).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        t.get("/me/render_jobs/unknown", &[("x-uuid", BOB)]).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        t.call(
            "DELETE",
            &format!("{path}?confirmed=true"),
            &[("x-uuid", BOB)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        t.call("DELETE", &path, &[("x-uuid", ALICE)], None).await.0,
        StatusCode::CONFLICT
    );
    let (status, legacy) = t.service("POST", "/render_jobs", json!({"template_id":"user-bar","template_version":1,"mapping":{"category":["provider"],"value":["tokens"]},"rows":[{"provider":"manual","tokens":1.0}]})).await;
    assert_eq!(status, StatusCode::CREATED, "{legacy}");
    let legacy_path = format!("/me/render_jobs/{}", legacy["job_id"].as_str().unwrap());
    assert_eq!(
        t.get(&legacy_path, &[("x-uuid", ALICE)]).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        t.call(
            "DELETE",
            &format!("{legacy_path}?confirmed=true"),
            &[("x-uuid", ALICE)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        t.get(
            &format!("/render_jobs/{id}"),
            &[("x-reports-service-key", SERVICE_KEY)]
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert!(!t.docs.delete_owned_render_job(id, BOB).await.unwrap());
    assert_eq!(
        t.call(
            "DELETE",
            &format!("/render_jobs/{id}?confirmed=true"),
            &[("x-reports-service-key", SERVICE_KEY)],
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        t.call(
            "DELETE",
            &format!("{path}?confirmed=true"),
            &[("x-uuid", ALICE)],
            None
        )
        .await
        .0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn anonymous_service_only_and_forged_authority_cannot_create_user_jobs() {
    let t = setup().await;
    for headers in [
        vec![],
        vec![("x-access-level", "1")],
        vec![("x-reports-service-key", SERVICE_KEY)],
        vec![("x-reports-service-key", SERVICE_KEY), ("x-uuid", ALICE)],
    ] {
        assert_eq!(
            t.call("POST", "/me/render_jobs", &headers, Some(input()))
                .await
                .0,
            StatusCode::UNAUTHORIZED
        );
    }
    for (change, nested) in [
        ("rows", false),
        ("owner_user_uuid", false),
        ("offset", true),
        ("row_indices", true),
    ] {
        let mut body = input();
        if nested {
            body["source"][change] = json!(1);
        } else {
            body[change] = json!("untrusted");
        }
        assert_eq!(
            t.call("POST", "/me/render_jobs", &[("x-uuid", ALICE)], Some(body))
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    for source in [
        json!({"project":"cortex","report":"token-usage","dataset":"tokens-by-provider","filters":{"owner":"someone"}}),
        json!({"project":"cortex","report":"token-usage","dataset":"tokens-by-provider","lang":"xx"}),
    ] {
        let mut body = input();
        body["source"] = source;
        assert_eq!(
            t.call("POST", "/me/render_jobs", &[("x-uuid", ALICE)], Some(body))
                .await
                .0,
            StatusCode::BAD_REQUEST
        );
    }
    let mut body = input();
    body["ttl_seconds"] = json!(901);
    assert_eq!(
        t.call("POST", "/me/render_jobs", &[("x-uuid", ALICE)], Some(body))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn source_revocation_blocks_read_and_create_but_owner_can_discard() {
    let t = setup().await;
    let (status, job) = create(&t, ALICE).await;
    assert_eq!(status, StatusCode::CREATED, "{job}");
    let path = format!("/me/render_jobs/{}", job["job_id"].as_str().unwrap());
    assert_eq!(
        t.service(
            "PUT",
            "/projects/cortex/admin/reports/token-usage/datasets/tokens-by-provider",
            dataset("tokens-by-provider", "restricted")
        )
        .await
        .0,
        StatusCode::OK
    );
    let denied = t
        .get(
            "/projects/cortex/reports/token-usage/datasets/tokens-by-provider",
            &[("x-uuid", ALICE)],
        )
        .await
        .0;
    assert!(matches!(
        denied,
        StatusCode::FORBIDDEN | StatusCode::NOT_FOUND
    ));
    assert_eq!(t.get(&path, &[("x-uuid", ALICE)]).await.0, denied);
    assert_eq!(create(&t, ALICE).await.0, denied);
    assert_eq!(
        t.call(
            "POST",
            "/me/render_jobs",
            &[("x-uuid", BOB), ("x-project-admin", "true")],
            Some(input())
        )
        .await
        .0,
        denied
    );
    assert_eq!(
        t.call(
            "DELETE",
            &format!("{path}?confirmed=true"),
            &[("x-uuid", ALICE)],
            None
        )
        .await
        .0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn changed_authorized_rows_and_field_scope_require_a_fresh_job() {
    let t = setup().await;
    let (_, job) = create(&t, ALICE).await;
    let path = format!("/me/render_jobs/{}", job["job_id"].as_str().unwrap());
    assert_eq!(
        t.ingest(json!([event("row-c", "gamma", "m3", 30, 90, true)]))
            .await
            .0,
        StatusCode::CREATED
    );
    let (status, body) = t.get(&path, &[("x-uuid", ALICE)]).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "source_changed");
    let (_, new_job) = create(&t, ALICE).await;
    let mut changed = definition("tokens-by-provider");
    changed["fields"][0]["label"] = json!({"en":"Revised field scope"});
    let version = t
        .publish_calculation("cortex", "tokens-by-provider", changed)
        .await;
    let mut binding = dataset("tokens-by-provider", "public");
    binding["calculation_version"] = json!(version);
    assert_eq!(
        t.service(
            "PUT",
            "/projects/cortex/admin/reports/token-usage/datasets/tokens-by-provider",
            binding
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        t.get(
            &format!("/me/render_jobs/{}", new_job["job_id"].as_str().unwrap()),
            &[("x-uuid", ALICE)]
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn concurrent_admission_is_per_user_and_discard_frees_capacity() {
    let t = setup().await;
    let results = futures_util::future::join_all((0..9).map(|_| create(&t, ALICE))).await;
    assert_eq!(
        results
            .iter()
            .filter(|(status, _)| *status == StatusCode::CREATED)
            .count(),
        4,
        "{results:?}"
    );
    assert_eq!(
        results
            .iter()
            .filter(|(status, _)| *status == StatusCode::TOO_MANY_REQUESTS)
            .count(),
        5,
        "{results:?}"
    );
    let (status, body, headers) = t
        .call(
            "POST",
            "/me/render_jobs",
            &[("x-uuid", ALICE)],
            Some(input()),
        )
        .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["code"], "render_job_limit");
    assert!(
        headers["retry-after"]
            .to_str()
            .unwrap()
            .parse::<u64>()
            .unwrap()
            > 0
    );
    assert_eq!(create(&t, BOB).await.0, StatusCode::CREATED);
    let id = results
        .iter()
        .find(|(status, _)| *status == StatusCode::CREATED)
        .unwrap()
        .1["job_id"]
        .as_str()
        .unwrap();
    assert_eq!(
        t.call(
            "DELETE",
            &format!("/me/render_jobs/{id}?confirmed=true"),
            &[("x-uuid", ALICE)],
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(create(&t, ALICE).await.0, StatusCode::CREATED);
}

#[tokio::test]
async fn expiry_and_cleanup_are_safe_and_published_templates_are_public() {
    let t = setup().await;
    let (_, job) = create(&t, ALICE).await;
    for headers in [vec![], vec![("x-uuid", ALICE)], vec![("x-uuid", BOB)]] {
        let (status, catalog) = t.get("/templates", &headers).await;
        assert_eq!(status, StatusCode::OK);
        assert!(catalog["templates"]
            .as_array()
            .unwrap()
            .iter()
            .any(|template| template["template_id"] == "user-bar"));
    }
    assert_eq!(
        t.call(
            "POST",
            "/render_jobs/cleanup",
            &[("x-uuid", ALICE)],
            Some(json!({}))
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    let id = job["job_id"].as_str().unwrap();
    t.docs.delete_render_job(id).await.unwrap();
    let mut expired = job.clone();
    expired["owner_user_uuid"] = json!(ALICE);
    expired["expires_at"] = json!(1);
    expired["type"] = json!("render_job");
    expired["source"] = input()["source"].clone();
    t.docs.put_render_job(&expired).await.unwrap();
    assert_eq!(
        t.get(&format!("/me/render_jobs/{id}"), &[("x-uuid", ALICE)])
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        t.get(&format!("/me/render_jobs/{id}"), &[("x-uuid", BOB)])
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    let (status, cleaned) = t
        .service("POST", "/render_jobs/cleanup?now_secs=2", json!({}))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cleaned["cleaned"], 1);
}

/// Explicit test-only localhost service for linked consumer integration.
#[tokio::test]
#[ignore = "manager starts an isolated linked-app fixture explicitly"]
async fn serve_linked_fixture() {
    let address: std::net::SocketAddr = std::env::var("REPORTS_RENDER_FIXTURE_ADDR")
        .expect("set an explicit localhost test address")
        .parse()
        .unwrap();
    assert!(
        address.ip().is_loopback() && address.port() != 8109,
        "fixture must be isolated from the production listener"
    );
    let fixture = setup().await;
    let listener = tokio::net::TcpListener::bind(address).await.unwrap();
    eprintln!("REPORTS_FIXTURE_READY addr={} alice={} bob={} source=cortex/token-usage/tokens-by-provider template=user-bar@1",listener.local_addr().unwrap(),ALICE,BOB);
    // Keep the temporary SQLite directory alive for the entire HTTP service.
    axum::serve(listener, fixture.app.clone()).await.unwrap();
    drop(fixture);
}

#[tokio::test]
async fn row_and_byte_bounds_reject_truncation_without_partial_jobs() {
    let t = setup().await;
    let mut empty = input();
    empty["source"]["filters"] = json!({"f.provider":"absent"});
    assert_eq!(
        t.call("POST", "/me/render_jobs", &[("x-uuid", ALICE)], Some(empty))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    for first in (0..1000).step_by(100) {
        let records = (first..first + 100)
            .map(|i| event(&format!("many-{i}"), &format!("p-{i}"), "m", 1, 1, true))
            .collect::<Vec<_>>();
        assert_eq!(t.ingest(json!(records)).await.0, StatusCode::CREATED);
    }
    let (status, error) = create(&t, ALICE).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{error}");
    assert!(error["error"]
        .as_str()
        .unwrap()
        .contains("complete filtered dataset"));
    assert!(t
        .docs
        .active_owned_render_expiries(ALICE, chrono::Utc::now().timestamp(), 4)
        .await
        .unwrap()
        .is_empty());
    let mut selected = input();
    selected["source"]["filters"] = json!({"f.provider":"p-1"});
    let (status, job, _) = t
        .call(
            "POST",
            "/me/render_jobs",
            &[("x-uuid", ALICE)],
            Some(selected),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{job}");
    assert_eq!(job["rows"].as_array().unwrap().len(), 1);
    let t = setup().await;
    let (_, prior) = create(&t, ALICE).await;
    for first in (0..600).step_by(100) {
        let records = (first..first + 100)
            .map(|i| {
                event(
                    &format!("large-{i}"),
                    &format!("p-{i}-{}", "x".repeat(1900)),
                    "m",
                    1,
                    1,
                    true,
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(t.ingest(json!(records)).await.0, StatusCode::CREATED);
    }
    let old_path = format!("/me/render_jobs/{}", prior["job_id"].as_str().unwrap());
    let (status, error) = t.get(&old_path, &[("x-uuid", ALICE)]).await;
    assert_eq!(status, StatusCode::CONFLICT, "{error}");
    assert_eq!(error["code"], "source_changed");
    assert_eq!(
        t.call(
            "DELETE",
            &format!("{old_path}?confirmed=true"),
            &[("x-uuid", ALICE)],
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    let (status, error) = create(&t, ALICE).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{error}");
    assert!(error["error"].as_str().unwrap().contains("bytes"));
    assert!(t
        .docs
        .active_owned_render_expiries(ALICE, chrono::Utc::now().timestamp(), 4)
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn unpublished_templates_and_invalid_bindings_never_create_a_job() {
    let t = setup().await;
    for (field, value) in [
        ("mapping", json!({"unknown":["provider"]})),
        ("mapping", json!({"category":["tokens"],"value":["tokens"]})),
        ("mapping", json!({"category":["provider"]})),
        ("config", json!({"unknown":true})),
    ] {
        let mut body = input();
        body[field] = value;
        assert_eq!(
            t.call("POST", "/me/render_jobs", &[("x-uuid", ALICE)], Some(body))
                .await
                .0,
            StatusCode::BAD_REQUEST
        );
    }
    let (_, job) = create(&t, ALICE).await;
    sqlx::query("UPDATE visual_template_versions SET status = 'retired' WHERE template_id = 'user-bar' AND version = 1")
        .execute(&t.db.pool).await.unwrap();
    assert_eq!(create(&t, BOB).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(
        t.get(
            &format!("/me/render_jobs/{}", job["job_id"].as_str().unwrap()),
            &[("x-uuid", ALICE)]
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert!(t
        .docs
        .active_owned_render_expiries(BOB, chrono::Utc::now().timestamp(), 4)
        .await
        .unwrap()
        .is_empty());
}
