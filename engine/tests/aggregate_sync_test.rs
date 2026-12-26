//! Behavioral integration tests for the Domain + Wilson -> Reports `aggregate_snapshot` pipeline.
mod common;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::Query;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use tower::ServiceExt;

use reports::core::config::Settings;
use reports::dal::domain_api::{
    DomainAggregateInputs, DomainCatalogSnapshotRow, DomainDailyCommitRow, DomainLanguageBytes,
    DomainProjectLanguageSnapshot, DomainSource, HttpDomain, StaticDomain,
};
use reports::dal::wilson_api::{
    HttpWilson, StaticWilson, WilsonAggregateInputs, WilsonCertification, WilsonExperience,
    WilsonSkillGroup, WilsonSource,
};
use reports::dal::{CacheStore, DocumentStore, LockState, Stores};
use reports::domain::aggregate_sync::{
    build_aggregate_snapshot_rows, spawn_scheduler, AggregateSyncResult, AGGREGATE_SCHEMA,
};
use reports::presentation::api::server::{router, serve_listener_until, AppState};

use common::*;

const PROJECT: &str = "domain";
const REPORT_ID: &str = "technical-aggregates";

#[derive(Deserialize)]
struct PageQuery {
    page: Option<usize>,
    limit: Option<usize>,
}

async fn setup_real_aggregate_catalog(app: &Router, state: &AppState) {
    setup_real_aggregate_catalog_for(app, state, PROJECT).await;
}

async fn setup_real_aggregate_catalog_for(app: &Router, state: &AppState, project: &str) {
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("scripts/catalog/aggregates.py");
    let out = std::process::Command::new("python3")
        .arg(script)
        .args(["--dump-json", "--data-tier", "real"])
        .output()
        .expect("run aggregates.py --dump-json --data-tier real");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bundle: Value = serde_json::from_slice(&out.stdout).unwrap();

    let call = |method: &str, path: String, body: Value| {
        let app = app.clone();
        let method = axum::http::Method::from_bytes(method.as_bytes()).unwrap();
        async move {
            let req = axum::http::Request::builder()
                .method(method)
                .uri(path)
                .header("x-reports-service-key", SERVICE_KEY)
                .header("content-type", "application/json")
                .body(axum::body::Body::from(body.to_string()))
                .unwrap();
            let resp = app.oneshot(req).await.unwrap();
            let status = resp.status();
            let bytes = axum::body::to_bytes(resp.into_body(), 4 * 1024 * 1024)
                .await
                .unwrap();
            let val: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            (status, val)
        }
    };

    let (s, b) = call(
        "PUT",
        format!("/projects/{project}/admin/project"),
        json!({"name": {"en": format!("Project {project}")}}),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    reports::dal::templates::ensure_aggregate_visual_templates(&state.stores.db)
        .await
        .unwrap();
    if reports::dal::templates::get_version(&state.stores.db, "annotations-chart-line", 2)
        .await
        .unwrap()
        .is_none()
    {
        let mut title = std::collections::HashMap::new();
        title.insert("en".to_string(), "Line with Annotations".to_string());
        let tpl = reports::dal::templates::VisualTemplateVersion {
            template_id: "annotations-chart-line".into(),
            version: 2,
            kind: "chart".into(),
            status: "draft".into(),
            visual: "line".into(),
            title,
            slots: vec![
                reports::dal::templates::TemplateSlot {
                    slot_name: "category".into(),
                    role: "dimension".into(),
                    is_required: true,
                    min_count: 1,
                    max_count: 1,
                    accepted_types: vec![
                        "string".into(),
                        "integer".into(),
                        "float".into(),
                        "date".into(),
                        "datetime".into(),
                    ],
                },
                reports::dal::templates::TemplateSlot {
                    slot_name: "value".into(),
                    role: "measure".into(),
                    is_required: true,
                    min_count: 1,
                    max_count: 1,
                    accepted_types: vec!["integer".into(), "float".into(), "percent".into()],
                },
            ],
            options: vec![],
            published_at: None,
        };
        reports::dal::templates::save_draft(&state.stores.db, &tpl)
            .await
            .unwrap();
        assert!(reports::dal::templates::publish(
            &state.stores.db,
            "annotations-chart-line",
            2
        )
        .await
        .unwrap());
    }

    let schema = &bundle["schema"];
    let (s, b) = call(
        "POST",
        format!("/projects/{project}/admin/schemas"),
        json!({"schema_name": schema["schema_name"], "fields": schema["fields"]}),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{b}");
    let (s, b) = call(
        "POST",
        format!(
            "/projects/{project}/admin/schemas/{}/versions/{}/publish",
            schema["schema_name"].as_str().unwrap(),
            schema["version"]
        ),
        json!({}),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");

    let report = &bundle["report"];
    let datasets = bundle["datasets"].as_array().unwrap();
    let (s, b) = call(
        "PUT",
        format!("/projects/{project}/admin/reports/{REPORT_ID}"),
        json!({
            "title": report["title"],
            "visibility": report["visibility"],
            "metadata": {"card_order": datasets.iter().map(|d| d["id"].clone()).collect::<Vec<_>>()}
        }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");

    for ds in datasets {
        let id = ds["id"].as_str().unwrap();
        let (s, b) = call(
            "POST",
            format!("/projects/{project}/admin/calculations"),
            json!({"calculation_id": id, "definition": ds["calculation"]}),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED, "{b}");
        let (s, b) = call(
            "POST",
            format!("/projects/{project}/admin/calculations/{id}/versions/1/publish"),
            json!({}),
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{b}");
        let (s, b) = call(
            "PUT",
            format!("/projects/{project}/admin/reports/{REPORT_ID}/datasets/{id}"),
            json!({
                "data_tier": "real",
                "visibility": "public",
                "calculation_id": id,
                "calculation_version": 1
            }),
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{b}");
        let (s, b) = call(
            "PUT",
            format!("/projects/{project}/admin/reports/{REPORT_ID}/datasets/{id}/visual"),
            ds["visual_binding"].clone(),
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{b}");
        let (s, b) = call(
            "PUT",
            format!("/projects/{project}/admin/reports/{REPORT_ID}/datasets/{id}/meta"),
            ds["meta"].clone(),
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{b}");
    }
}

fn sample_domain_inputs(repo_a_rust: i64, repo_a_py: i64) -> DomainAggregateInputs {
    DomainAggregateInputs {
        projects_by_status: BTreeMap::from([
            ("idea".into(), 1),
            ("on_development".into(), 1),
            ("released".into(), 1),
        ]),
        categories_distribution: BTreeMap::from([("AI".into(), 2), ("Platform".into(), 1)]),
        languages_distribution: BTreeMap::from([
            ("Python".into(), 1),
            ("Rust".into(), 1),
            ("Unknown".into(), 1),
        ]),
        project_languages: vec![
            DomainProjectLanguageSnapshot {
                slug: "repo-a".into(),
                status: "available".into(),
                total_bytes: Some(repo_a_rust + repo_a_py),
                items: vec![
                    DomainLanguageBytes {
                        language: "Rust".into(),
                        bytes: repo_a_rust,
                    },
                    DomainLanguageBytes {
                        language: "Python".into(),
                        bytes: repo_a_py,
                    },
                ],
                observed_at: Some("2026-12-02T09:15:00+00:00".into()),
            },
            DomainProjectLanguageSnapshot {
                slug: "repo-empty".into(),
                status: "empty".into(),
                total_bytes: Some(0),
                items: vec![DomainLanguageBytes {
                    language: "Rust".into(),
                    bytes: 0,
                }],
                observed_at: Some("2026-12-02T09:10:00+00:00".into()),
            },
            DomainProjectLanguageSnapshot {
                slug: "repo-unavail".into(),
                status: "unavailable".into(),
                total_bytes: None,
                items: vec![],
                observed_at: None,
            },
        ],
        project_count: 3,
        catalog_snapshot_rows: vec![
            DomainCatalogSnapshotRow {
                key: "projects".into(),
                value: 3,
                availability: "available".into(),
            },
            DomainCatalogSnapshotRow {
                key: "categories".into(),
                value: 2,
                availability: "available".into(),
            },
        ],
        homepage_commits_daily: vec![
            DomainDailyCommitRow {
                key: "2026-12-01".into(),
                value: 4,
                availability: "available".into(),
            },
            DomainDailyCommitRow {
                key: "2026-12-02".into(),
                value: 7,
                availability: "available".into(),
            },
        ],
        source_observed_at: Some("2026-12-02T09:15:00+00:00".into()),
    }
}

fn sample_wilson_inputs() -> WilsonAggregateInputs {
    WilsonAggregateInputs {
        skill_groups: vec![
            WilsonSkillGroup {
                items: vec!["Rust".into(), "Python".into(), "  ".into()],
            },
            WilsonSkillGroup {
                items: vec!["rust".into(), "SQL".into()],
            },
        ],
        certifications: vec![
            WilsonCertification {
                issuer: Some("AWS".into()),
                group_key: Some("professional".into()),
                is_visible: true,
            },
            WilsonCertification {
                issuer: Some("  ".into()),
                group_key: None,
                is_visible: true,
            },
            WilsonCertification {
                issuer: Some("HiddenVendor".into()),
                group_key: Some("hidden".into()),
                is_visible: false,
            },
        ],
        experiences: vec![
            WilsonExperience {
                role: Some("Senior Engineer".into()),
                company: Some("Asodya".into()),
                start_date: Some("2024-01-01".into()),
                end_date: Some("2024-12-01".into()),
            },
            WilsonExperience {
                role: Some("Senior Engineer".into()),
                company: Some("Previous".into()),
                start_date: Some("2025-01-01".into()),
                end_date: Some("2025-06-01".into()),
            },
        ],
    }
}

async fn get_json(app: &Router, path: &str, headers: &[(&str, &str)]) -> (StatusCode, Value) {
    let mut builder = axum::http::Request::builder().method("GET").uri(path);
    for (k, v) in headers {
        builder = builder.header(*k, *v);
    }
    let req = builder.body(axum::body::Body::empty()).unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn build_harness(
    domain: Arc<StaticDomain>,
    wilson: Arc<StaticWilson>,
) -> (
    tempfile::TempDir,
    Arc<reports::dal::Db>,
    Arc<reports::dal::MemoryDocuments>,
    Arc<reports::dal::MemoryCache>,
    Arc<AppState>,
    Router,
) {
    let dir = tempfile::tempdir().unwrap();
    let url = format!(
        "sqlite://{}?mode=rwc",
        dir.path().join("reports.db").display()
    );
    let db = Arc::new(reports::dal::Db::connect(&url).unwrap());
    db.create_sqlite_test_schema().await.unwrap();
    let docs = Arc::new(reports::dal::MemoryDocuments::default());
    let cache = Arc::new(reports::dal::MemoryCache::default());
    let stores = Stores {
        db: db.clone(),
        docs: docs.clone(),
        cache: cache.clone(),
        domain,
    };
    let settings = Settings {
        environment: "test".into(),
        service_api_key: SERVICE_KEY.into(),
        aggregate_sync_enabled: true,
        aggregate_sync_project: PROJECT.into(),
        aggregate_sync_interval_minutes: 60,
        ..Settings::default()
    };
    let state = AppState::new_with_wilson(stores, &settings, wilson);
    let app = router(state.clone());
    setup_real_aggregate_catalog(&app, &state).await;
    (dir, db, docs, cache, state, app)
}

#[tokio::test]
async fn http_readers_paginate_over_100_projects_and_decode_wilson() {
    let domain_router = Router::new()
        .route(
            "/landing",
            get(|| async {
                Json(json!({
                    "data": {
                        "projects_by_status": {"idea": 5, "on_development": 50, "released": 50},
                        "categories_distribution": {"Platform": 105},
                        "languages_distribution": {"Rust": 105}
                    }
                }))
            }),
        )
        .route(
            "/landing/catalog-snapshot",
            get(|| async {
                Json(json!({
                    "data": {
                        "rows": [
                            {"metric": "homepage_catalog_snapshot", "key": "Repository stars", "value": 105, "availability": "available"},
                            {"metric": "homepage_catalog_snapshot", "key": "Open issues", "value": 1, "availability": "available"}
                        ]
                    }
                }))
            }),
        )
        .route(
            "/landing/commits-over-time",
            get(|| async {
                Json(json!({
                    "data": {
                        "daily_commits": [
                            {"key": "2026-12-01", "value": 12, "availability": "available"},
                            {"key": "2026-12-02", "value": 8, "availability": "available"}
                        ]
                    }
                }))
            }),
        )
        .route(
            "/projects",
            get(|Query(q): Query<PageQuery>| async move {
                let page = q.page.unwrap_or(1);
                let limit = q.limit.unwrap_or(100);
                let start = (page - 1) * limit;
                let total = 105usize;
                let end = (start + limit).min(total);
                let items: Vec<Value> = (start..end)
                    .map(|idx| json!({"id": format!("id-{idx}"), "slug": format!("proj-{idx:03}"), "name": format!("Proj {idx}")}))
                    .collect();
                Json(json!({"data": {"items": items, "page": page, "limit": limit, "total": total}}))
            }),
        )
        .route(
            "/projects/:slug",
            get(|axum::extract::Path(slug): axum::extract::Path<String>| async move {
                let dist = match slug.as_str() {
                    "proj-102" => json!({"status": "unavailable", "total_bytes": null, "observed_at": null, "items": []}),
                    "proj-103" => json!({"status": "empty", "total_bytes": 0, "observed_at": "2026-12-02T09:12:00Z", "items": [{"language": "Rust", "bytes": 0, "share_percent": null}]}),
                    "proj-104" => json!({"status": "empty", "total_bytes": 0, "observed_at": null, "items": []}),
                    _ => json!({"status": "available", "total_bytes": 100, "observed_at": "2026-12-02T09:20:00Z", "items": [{"language": "Rust", "bytes": 100, "share_percent": 100.0}]}),
                };
                Json(json!({"data": {"slug": slug, "typed_statistics": {"language_distribution": dist}}}))
            }),
        );

    let wilson_router = Router::new()
        .route(
            "/skills",
            get(|| async { Json(json!({"data": [{"items": ["Rust", "rust", "Python"]}]})) }),
        )
        .route(
            "/certifications",
            get(|| async {
                Json(json!({
                    "data": [
                        {"issuer": "AWS", "group_key": "pro", "is_visible": true},
                        {"issuer": "Hidden", "group_key": "sec", "is_visible": false}
                    ]
                }))
            }),
        )
        .route(
            "/experiences",
            get(|| async {
                Json(json!({
                    "data": [
                        {"role": "Staff Engineer", "company": "Asodya", "startDate": "2024-01-01", "endDate": "2024-10-01"}
                    ]
                }))
            }),
        );

    let d_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let d_addr = d_listener.local_addr().unwrap();
    let w_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let w_addr = w_listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(d_listener, domain_router).await.unwrap() });
    tokio::spawn(async move { axum::serve(w_listener, wilson_router).await.unwrap() });

    let domain = HttpDomain::new(
        &format!("http://{d_addr}"),
        "https://api.example/domain",
        Duration::from_secs(3),
    )
    .unwrap();
    let wilson = HttpWilson::new(&format!("http://{w_addr}"), Duration::from_secs(3)).unwrap();

    let d_in = domain.aggregate_inputs().await.unwrap();
    assert_eq!(d_in.project_count, 105);
    assert_eq!(d_in.project_languages.len(), 105);
    assert_eq!(d_in.project_languages.last().unwrap().status, "empty");
    assert_eq!(d_in.catalog_snapshot_rows.len(), 2);
    assert_eq!(d_in.homepage_commits_daily.len(), 2);

    let w_in = wilson.aggregate_inputs().await.unwrap();
    assert_eq!(w_in.skill_groups.len(), 1);
    assert_eq!(w_in.certifications.len(), 2);
    assert_eq!(w_in.experiences.len(), 1);
}

#[tokio::test]
async fn pagination_and_language_state_regressions_fail_closed() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    async fn serve_projects(
        payloads: Arc<dyn Fn(usize) -> Value + Send + Sync>,
    ) -> (HttpDomain, tokio::task::JoinHandle<()>) {
        let app = Router::new().route(
            "/projects",
            get(move |Query(q): Query<PageQuery>| {
                let payloads = payloads.clone();
                async move { Json(payloads(q.page.unwrap_or(1))) }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = HttpDomain::new(
            &format!("http://{addr}"),
            "https://api.example/domain",
            Duration::from_secs(2),
        )
        .unwrap();
        (client, handle)
    }

    // 1. Missing total
    let (client, h) = serve_projects(Arc::new(
        |page| json!({"data": {"items": [{"id": "1", "slug": "p1"}], "page": page, "limit": 2}}),
    ))
    .await;
    assert!(
        client.collect_paginated_slugs(2, 10).await.is_err(),
        "missing total must fail"
    );
    h.abort();

    // 2. total=0 with non-empty items
    let (client, h) = serve_projects(Arc::new(|page| json!({"data": {"items": [{"id": "1", "slug": "p1"}], "page": page, "limit": 2, "total": 0}}))).await;
    assert!(
        client.collect_paginated_slugs(2, 10).await.is_err(),
        "non-empty items on total=0 must fail"
    );
    h.abort();

    // 3. Total changes mid-pagination (page 1 says total=3, page 2 says total=4)
    let (client, h) = serve_projects(Arc::new(|page| match page {
        1 => json!({"data": {"items": [{"id": "1", "slug": "p1"}, {"id": "2", "slug": "p2"}], "page": 1, "limit": 2, "total": 3}}),
        _ => json!({"data": {"items": [{"id": "3", "slug": "p3"}], "page": page, "limit": 2, "total": 4}}),
    })).await;
    assert!(
        client.collect_paginated_slugs(2, 10).await.is_err(),
        "mid-pagination total shift must fail"
    );
    h.abort();

    // 4. Duplicate identity across pages
    let (client, h) = serve_projects(Arc::new(|page| {
        json!({
            "data": {"items": [{"id": "1", "slug": "p1"}], "page": page, "limit": 1, "total": 2}
        })
    }))
    .await;
    assert!(
        client.collect_paginated_slugs(1, 10).await.is_err(),
        "duplicate project identity must fail"
    );
    h.abort();

    // 5. Truncated/capped pagination (max_pages=2 cannot complete total=5 with limit=2)
    let (client, h) = serve_projects(Arc::new(|page| {
        let a = (page - 1) * 2;
        json!({"data": {
            "items": [{"id": format!("id-{a}"), "slug": format!("p-{a}")}, {"id": format!("id-{}", a+1), "slug": format!("p-{}", a+1)}],
            "page": page, "limit": 2, "total": 5
        }})
    })).await;
    assert!(
        client.collect_paginated_slugs(2, 2).await.is_err(),
        "page cap exhaustion without full total must fail"
    );
    h.abort();

    // 6. Valid multi-page pagination succeeds when exact unique count == total
    let seen_calls = Arc::new(AtomicUsize::new(0));
    let calls_ref = seen_calls.clone();
    let (client, h) = serve_projects(Arc::new(move |page| {
        calls_ref.fetch_add(1, Ordering::SeqCst);
        match page {
            1 => json!({"data": {"items": [{"id": "1", "slug": "p1"}, {"id": "2", "slug": "p2"}], "page": 1, "limit": 2, "total": 3}}),
            _ => json!({"data": {"items": [{"id": "3", "slug": "p3"}], "page": 2, "limit": 2, "total": 3}}),
        }
    })).await;
    let slugs = client.collect_paginated_slugs(2, 10).await.unwrap();
    assert_eq!(slugs, vec!["p1", "p2", "p3"]);
    assert_eq!(seen_calls.load(Ordering::SeqCst), 2);
    h.abort();

    // 7. Contradictory empty status with broken total_bytes or positive item bytes fails HTTP aggregate read
    let bad_domain = Router::new()
        .route("/landing", get(|| async { Json(json!({"data": {"projects_by_status": {}, "categories_distribution": {}, "languages_distribution": {}}})) }))
        .route("/projects", get(|| async { Json(json!({"data": {"items": [{"id": "1", "slug": "bad"}], "page": 1, "limit": 100, "total": 1}})) }))
        .route("/projects/:slug", get(|| async {
            Json(json!({"data": {"slug": "bad", "typed_statistics": {"language_distribution": {
                "status": "empty", "total_bytes": "broken", "items": [{"language": "Rust", "bytes": 10}]
            }}}}))
        }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let h = tokio::spawn(async move { axum::serve(listener, bad_domain).await.unwrap() });
    let client = HttpDomain::new(
        &format!("http://{addr}"),
        "https://api.example/domain",
        Duration::from_secs(2),
    )
    .unwrap();
    assert!(
        client.aggregate_inputs().await.is_err(),
        "malformed language_distribution must not become empty"
    );
    h.abort();
}

#[tokio::test]
async fn run_deadline_cancels_slow_upstream_and_releases_lock() {
    struct SlowDomain;
    #[async_trait::async_trait]
    impl DomainSource for SlowDomain {
        async fn list_projects(
            &self,
        ) -> Result<Vec<reports::dal::domain_api::DomainProject>, reports::core::error::ReportError>
        {
            Ok(vec![])
        }
        async fn project_detail(
            &self,
            _slug: &str,
        ) -> Result<reports::dal::domain_api::DomainProjectDetail, reports::core::error::ReportError>
        {
            Ok(Default::default())
        }
        async fn aggregate_inputs(
            &self,
        ) -> Result<DomainAggregateInputs, reports::core::error::ReportError> {
            tokio::time::sleep(Duration::from_secs(5)).await;
            Ok(DomainAggregateInputs::default())
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let url = format!(
        "sqlite://{}?mode=rwc",
        dir.path().join("reports.db").display()
    );
    let db = Arc::new(reports::dal::Db::connect(&url).unwrap());
    db.create_sqlite_test_schema().await.unwrap();
    let docs = Arc::new(reports::dal::MemoryDocuments::default());
    let cache = Arc::new(reports::dal::MemoryCache::default());
    let wilson = Arc::new(StaticWilson::default());
    *wilson.inputs.lock().unwrap() = Some(sample_wilson_inputs());
    let stores = Stores {
        db: db.clone(),
        docs: docs.clone(),
        cache: cache.clone(),
        domain: Arc::new(SlowDomain),
    };
    let settings = Settings {
        environment: "test".into(),
        service_api_key: SERVICE_KEY.into(),
        aggregate_sync_enabled: true,
        aggregate_sync_project: PROJECT.into(),
        aggregate_sync_run_timeout_secs: 1,
        ..Settings::default()
    };
    let state = AppState::new_with_wilson(stores, &settings, wilson);
    let app = router(state.clone());
    setup_real_aggregate_catalog(&app, &state).await;

    let started = std::time::Instant::now();
    let err = state
        .aggregate_sync
        .sync_project(PROJECT)
        .await
        .unwrap_err();
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "overall deadline must cancel slow upstream promptly"
    );
    assert!(err.to_string().contains("deadline"), "{err}");
    assert_eq!(
        cache
            .try_lock(&format!("aggregate_sync:{PROJECT}"), "probe", 10)
            .await,
        LockState::Acquired
    );
}

#[tokio::test]
async fn sync_publishes_all_eight_cards_idempotently_updates_and_preserves_last_good_on_failure() {
    let domain = Arc::new(StaticDomain::default());
    let wilson = Arc::new(StaticWilson::default());
    *domain.aggregates.lock().unwrap() = Some(sample_domain_inputs(600, 400));
    *wilson.inputs.lock().unwrap() = Some(sample_wilson_inputs());
    let (_dir, _db, docs, cache, state, app) = build_harness(domain.clone(), wilson.clone()).await;

    // 1. Initial publish produces coherent generation across all 8 cards.
    let first = state.aggregate_sync.sync_project(PROJECT).await.unwrap();
    let first_id = match first {
        AggregateSyncResult::Published {
            snapshot_id,
            counts,
            ..
        } => {
            assert_eq!(
                counts.wilson_visible_certifications, 2,
                "hidden cert excluded"
            );
            snapshot_id
        }
        other => panic!("expected Published, got {other:?}"),
    };

    let (s, showcase) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{showcase}");
    assert_eq!(showcase["data_tier"], json!("real"));
    assert_eq!(showcase["cards"].as_array().unwrap().len(), 11);

    let (s, commits_card) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}/cards/homepage-commit-activity"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{commits_card}");
    assert_eq!(commits_card["rows"].as_array().unwrap().len(), 2);

    let (s, snapshot_card) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}/cards/catalog-snapshot"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{snapshot_card}");
    assert_eq!(snapshot_card["rows"].as_array().unwrap().len(), 2);

    let (s, roles_card) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}/cards/role-durations"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{roles_card}");
    let role_row = roles_card["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "Senior Engineer · Asodya")
        .unwrap();
    assert_eq!(role_row["count"], json!(12.0));

    let (s, skills_card) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}/cards/skill-frequency"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{skills_card}");
    let rust_row = skills_card["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "Rust")
        .unwrap();
    assert_eq!(rust_row["count"], json!(2.0), "casefolded skills grouped");

    let (s, issuer_card) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}/cards/issuer-counts"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{issuer_card}");
    let issuer_rows = issuer_card["rows"].as_array().unwrap();
    assert!(!issuer_rows.iter().any(|r| r["key"] == "HiddenVendor"));
    assert!(issuer_rows
        .iter()
        .any(|r| r["key"] == "Other" && r["count"] == json!(1.0)));

    let (s, share_card) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}/cards/language-bytes-share"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{share_card}");
    let rust_share = share_card["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "Rust")
        .unwrap();
    assert_eq!(rust_share["percentage"], json!(60.0));

    // 2. Equal rerun is strictly idempotent (zero duplicate records).
    let before_docs = docs
        .load_records(PROJECT, AGGREGATE_SCHEMA, 5000)
        .await
        .unwrap()
        .len();
    let second = state.aggregate_sync.sync_project(PROJECT).await.unwrap();
    assert!(
        matches!(second, AggregateSyncResult::Unchanged { .. }),
        "{second:?}"
    );
    let after_docs = docs
        .load_records(PROJECT, AGGREGATE_SCHEMA, 5000)
        .await
        .unwrap()
        .len();
    assert_eq!(
        before_docs, after_docs,
        "idempotent sync writes zero duplicates"
    );

    // 3. Producer change advances generation and updates public card values cleanly.
    *domain.aggregates.lock().unwrap() = Some(sample_domain_inputs(250, 750));
    let updated = state.aggregate_sync.sync_project(PROJECT).await.unwrap();
    let updated_id = match updated {
        AggregateSyncResult::Published { snapshot_id, .. } => snapshot_id,
        other => panic!("expected Published update, got {other:?}"),
    };
    assert_ne!(updated_id, first_id);
    let (s, share_card_2) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}/cards/language-bytes-share"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let rust_share_2 = share_card_2["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "Rust")
        .unwrap();
    assert_eq!(rust_share_2["percentage"], json!(25.0));

    // 4. Partial upstream failure retains last good generation and reports sanitized freshness failure.
    *wilson.inputs.lock().unwrap() = None;
    let err = state
        .aggregate_sync
        .sync_project(PROJECT)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("timeout"), "{err}");
    let (s, ops) = get_json(
        &app,
        "/admin/operations",
        &[("x-reports-service-key", SERVICE_KEY)],
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{ops}");
    assert_eq!(ops["aggregate_sync"]["last_status"], json!("failed"));
    assert_eq!(ops["aggregate_sync"]["stale"], json!(true));
    assert_eq!(ops["aggregate_sync"]["last_snapshot_id"], json!(updated_id));
    assert_eq!(
        ops["aggregate_sync"]["source_observed_at"],
        json!("2026-12-02T09:15:00+00:00")
    );
    assert!(ops["aggregate_sync"]["last_error"]
        .as_str()
        .unwrap()
        .contains("source_unavailable"));

    let (s, share_retained) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}/cards/language-bytes-share"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let rust_retained = share_retained["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "Rust")
        .unwrap();
    assert_eq!(
        rust_retained["percentage"],
        json!(25.0),
        "last complete snapshot preserved on failure"
    );

    // 5. Distributed lock prevents overlapping sync execution.
    assert_eq!(
        cache
            .try_lock(&format!("aggregate_sync:{PROJECT}"), "other-worker", 60)
            .await,
        LockState::Acquired
    );
    let busy = state.aggregate_sync.sync_project(PROJECT).await.unwrap();
    assert!(
        matches!(busy, AggregateSyncResult::SkippedBusy { .. }),
        "{busy:?}"
    );
    cache
        .unlock(&format!("aggregate_sync:{PROJECT}"), "other-worker")
        .await;

    // 6. Valid empty sources write a complete empty snapshot (clearing prior stale data).
    *domain.aggregates.lock().unwrap() = Some(DomainAggregateInputs::default());
    *wilson.inputs.lock().unwrap() = Some(WilsonAggregateInputs::default());
    let empty_res = state.aggregate_sync.sync_project(PROJECT).await.unwrap();
    assert!(
        matches!(empty_res, AggregateSyncResult::Published { .. }),
        "{empty_res:?}"
    );
    let (s, empty_skills) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}/cards/skill-frequency"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        empty_skills["rows"],
        json!([]),
        "valid complete empty generation supersedes prior snapshot"
    );
    let (s, ops_empty) = get_json(
        &app,
        "/admin/operations",
        &[("x-reports-service-key", SERVICE_KEY)],
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        ops_empty["aggregate_sync"]["source_observed_at"],
        Value::Null,
        "missing upstream observed_at must not be fabricated from sync wall clock"
    );

    // 7. RBAC gate on POST /projects/{project}/admin/aggregates/sync refuses non-admin caller.
    let req = axum::http::Request::builder()
        .method("POST")
        .uri(format!("/projects/{PROJECT}/admin/aggregates/sync"))
        .header("x-uuid", ALICE)
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn cache_unavailable_and_lost_lease_refuse_completion() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct LeaseLossCache {
        inner: Arc<reports::dal::MemoryCache>,
        renew_calls: AtomicUsize,
        fail_on_renew: usize,
        fail_state: LockState,
    }

    #[async_trait::async_trait]
    impl CacheStore for LeaseLossCache {
        async fn get(&self, key: &str) -> Option<String> {
            self.inner.get(key).await
        }
        async fn set(&self, key: &str, value: &str, ttl_secs: u64) {
            self.inner.set(key, value, ttl_secs).await;
        }
        async fn delete(&self, key: &str) {
            self.inner.delete(key).await;
        }
        async fn tag(&self, tag: &str, key: &str, ttl_secs: u64) {
            self.inner.tag(tag, key, ttl_secs).await;
        }
        async fn invalidate_tag(&self, tag: &str) -> usize {
            self.inner.invalidate_tag(tag).await
        }
        async fn try_lock(&self, key: &str, token: &str, ttl_secs: u64) -> LockState {
            self.inner.try_lock(key, token, ttl_secs).await
        }
        async fn renew_lock(&self, key: &str, token: &str, ttl_secs: u64) -> LockState {
            let n = self.renew_calls.fetch_add(1, Ordering::SeqCst) + 1;
            if n >= self.fail_on_renew {
                self.fail_state
            } else {
                self.inner.renew_lock(key, token, ttl_secs).await
            }
        }
        async fn unlock(&self, key: &str, token: &str) {
            self.inner.unlock(key, token).await;
        }
        async fn health(&self) -> bool {
            self.inner.health().await
        }
    }

    // 1. Redis offline refuses sync with zero upstream calls and zero writes.
    let domain = Arc::new(StaticDomain::default());
    let wilson = Arc::new(StaticWilson::default());
    *domain.aggregates.lock().unwrap() = Some(sample_domain_inputs(500, 500));
    *wilson.inputs.lock().unwrap() = Some(sample_wilson_inputs());
    let (_dir, _db, docs, cache, state, _app) = build_harness(domain.clone(), wilson.clone()).await;

    cache.offline.store(true, Ordering::SeqCst);
    let err = state
        .aggregate_sync
        .sync_project(PROJECT)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("unavailable"), "{err}");
    assert_eq!(domain.aggregate_calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        docs.load_records(PROJECT, AGGREGATE_SCHEMA, 500)
            .await
            .unwrap()
            .len(),
        0
    );
    cache.offline.store(false, Ordering::SeqCst);

    // 2. Lease lost right before completion marker leaves zero completed snapshots and preserves prior generation.
    let first = state.aggregate_sync.sync_project(PROJECT).await.unwrap();
    assert!(matches!(first, AggregateSyncResult::Published { .. }));
    let baseline_docs = docs
        .load_records(PROJECT, AGGREGATE_SCHEMA, 5000)
        .await
        .unwrap();

    let dir2 = tempfile::tempdir().unwrap();
    let url2 = format!("sqlite://{}?mode=rwc", dir2.path().join("r2.db").display());
    let db2 = Arc::new(reports::dal::Db::connect(&url2).unwrap());
    db2.create_sqlite_test_schema().await.unwrap();
    let docs2 = Arc::new(reports::dal::MemoryDocuments::default());
    let mem2 = Arc::new(reports::dal::MemoryCache::default());
    // Fail on the 4th renew_lock call (right before completion_marker ingest after batch chunk 1 succeeds).
    let fenced_cache = Arc::new(LeaseLossCache {
        inner: mem2.clone(),
        renew_calls: AtomicUsize::new(0),
        fail_on_renew: 4,
        fail_state: LockState::Busy,
    });
    let stores2 = Stores {
        db: db2.clone(),
        docs: docs2.clone(),
        cache: fenced_cache,
        domain: domain.clone(),
    };
    let settings2 = Settings {
        environment: "test".into(),
        service_api_key: SERVICE_KEY.into(),
        aggregate_sync_enabled: true,
        aggregate_sync_project: PROJECT.into(),
        ..Settings::default()
    };
    let state2 = AppState::new_with_wilson(stores2, &settings2, wilson.clone());
    let app2 = router(state2.clone());
    setup_real_aggregate_catalog(&app2, &state2).await;

    let fence_err = state2
        .aggregate_sync
        .sync_project(PROJECT)
        .await
        .unwrap_err();
    assert!(fence_err.to_string().contains("lock"), "{fence_err}");
    let after_fence = docs2
        .load_records(PROJECT, AGGREGATE_SCHEMA, 5000)
        .await
        .unwrap();
    assert!(
        after_fence
            .iter()
            .all(|d| d.payload.get("snapshot_complete").and_then(Value::as_bool) == Some(false)),
        "no completion marker may be written after lease loss"
    );
    assert!(!baseline_docs.is_empty());
}

#[tokio::test]
async fn scheduler_shutdown_and_dropped_sender_exit_and_settle_cleanly() {
    struct BlockingDomain;
    #[async_trait::async_trait]
    impl DomainSource for BlockingDomain {
        async fn list_projects(
            &self,
        ) -> Result<Vec<reports::dal::domain_api::DomainProject>, reports::core::error::ReportError>
        {
            Ok(vec![])
        }
        async fn project_detail(
            &self,
            _slug: &str,
        ) -> Result<reports::dal::domain_api::DomainProjectDetail, reports::core::error::ReportError>
        {
            Ok(Default::default())
        }
        async fn aggregate_inputs(
            &self,
        ) -> Result<DomainAggregateInputs, reports::core::error::ReportError> {
            tokio::time::sleep(Duration::from_secs(30)).await;
            Ok(DomainAggregateInputs::default())
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let url = format!("sqlite://{}?mode=rwc", dir.path().join("r.db").display());
    let db = Arc::new(reports::dal::Db::connect(&url).unwrap());
    db.create_sqlite_test_schema().await.unwrap();
    let docs = Arc::new(reports::dal::MemoryDocuments::default());
    let cache = Arc::new(reports::dal::MemoryCache::default());
    let wilson = Arc::new(StaticWilson::default());
    *wilson.inputs.lock().unwrap() = Some(sample_wilson_inputs());
    let stores = Stores {
        db: db.clone(),
        docs: docs.clone(),
        cache: cache.clone(),
        domain: Arc::new(BlockingDomain),
    };
    let settings = Settings {
        environment: "test".into(),
        service_api_key: SERVICE_KEY.into(),
        aggregate_sync_enabled: true,
        aggregate_sync_project: PROJECT.into(),
        aggregate_sync_run_timeout_secs: 60,
        ..Settings::default()
    };
    let state = AppState::new_with_wilson(stores, &settings, wilson);
    let app = router(state.clone());
    setup_real_aggregate_catalog(&app, &state).await;

    // 1. Explicit shutdown during active blocking cycle stops cleanly and releases lock.
    let (tx, rx) = tokio::sync::watch::channel(false);
    let handle = spawn_scheduler(state.aggregate_sync.clone(), PROJECT.into(), 60, rx);
    tokio::time::sleep(Duration::from_millis(80)).await;
    tx.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(2), handle)
        .await
        .expect("scheduler must exit promptly on shutdown")
        .unwrap();
    assert!(!state.aggregate_sync.status().running);
    assert_eq!(
        cache
            .try_lock(&format!("aggregate_sync:{PROJECT}"), "probe", 10)
            .await,
        LockState::Acquired
    );
    cache
        .unlock(&format!("aggregate_sync:{PROJECT}"), "probe")
        .await;
    assert_eq!(
        docs.load_records(PROJECT, AGGREGATE_SCHEMA, 100)
            .await
            .unwrap()
            .len(),
        0
    );

    // 2. Dropping watch sender with false value must exit cleanly instead of busy spinning.
    let (tx2, rx2) = tokio::sync::watch::channel(false);
    let handle2 = spawn_scheduler(state.aggregate_sync.clone(), PROJECT.into(), 60, rx2);
    tokio::time::sleep(Duration::from_millis(80)).await;
    drop(tx2);
    tokio::time::timeout(Duration::from_secs(2), handle2)
        .await
        .expect("scheduler must exit promptly when watch sender is dropped")
        .unwrap();
    assert!(!state.aggregate_sync.status().running);
}

#[tokio::test]
async fn metric_identity_coverage_and_redacted_error_truth() {
    // 1. Whitespace-colliding keys rejected cleanly.
    let mut bad_dom = sample_domain_inputs(100, 100);
    bad_dom.categories_distribution = BTreeMap::from([("AI".into(), 1), (" AI ".into(), 2)]);
    assert!(build_aggregate_snapshot_rows(&bad_dom, &sample_wilson_inputs()).is_err());

    // 2. Mismatched project_count vs language coverage or status sums rejected cleanly.
    let mut mismatch = sample_domain_inputs(100, 100);
    mismatch.project_count = 99;
    assert!(build_aggregate_snapshot_rows(&mismatch, &sample_wilson_inputs()).is_err());

    // 3. Unicode casefold ("Straße" + "STRASSE") folds to a single skill count == 2.
    let dom = sample_domain_inputs(100, 100);
    let wil = WilsonAggregateInputs {
        skill_groups: vec![WilsonSkillGroup {
            items: vec!["Straße".into(), "STRASSE".into()],
        }],
        certifications: vec![],
        experiences: vec![],
    };
    let (rows, _) = build_aggregate_snapshot_rows(&dom, &wil).unwrap();
    let skill_rows: Vec<_> = rows
        .iter()
        .filter(|r| r.metric == "skill_frequency")
        .collect();
    assert_eq!(skill_rows.len(), 1);
    assert_eq!(skill_rows[0].value, 2);

    // 4. Secret/URL shaped error is redacted in status diagnostics and preserves old source_observed_at.
    struct SecretErrorDomain;
    #[async_trait::async_trait]
    impl DomainSource for SecretErrorDomain {
        async fn list_projects(
            &self,
        ) -> Result<Vec<reports::dal::domain_api::DomainProject>, reports::core::error::ReportError>
        {
            Ok(vec![])
        }
        async fn project_detail(
            &self,
            _slug: &str,
        ) -> Result<reports::dal::domain_api::DomainProjectDetail, reports::core::error::ReportError>
        {
            Ok(Default::default())
        }
        async fn aggregate_inputs(
            &self,
        ) -> Result<DomainAggregateInputs, reports::core::error::ReportError> {
            Err(reports::core::error::ReportError::Unavailable(
                "https://admin:supersecret@domain.internal/landing token=abc".into(),
            ))
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let url = format!("sqlite://{}?mode=rwc", dir.path().join("r.db").display());
    let db = Arc::new(reports::dal::Db::connect(&url).unwrap());
    db.create_sqlite_test_schema().await.unwrap();
    let stores = Stores {
        db,
        docs: Arc::new(reports::dal::MemoryDocuments::default()),
        cache: Arc::new(reports::dal::MemoryCache::default()),
        domain: Arc::new(SecretErrorDomain),
    };
    let settings = Settings {
        environment: "test".into(),
        service_api_key: SERVICE_KEY.into(),
        aggregate_sync_project: PROJECT.into(),
        ..Settings::default()
    };
    let state = AppState::new_with_wilson(stores, &settings, Arc::new(StaticWilson::default()));
    let app = router(state.clone());
    setup_real_aggregate_catalog(&app, &state).await;
    let _ = state
        .aggregate_sync
        .sync_project(PROJECT)
        .await
        .unwrap_err();
    let err_msg = state.aggregate_sync.status().last_error.unwrap();
    assert!(!err_msg.contains("supersecret"), "{err_msg}");
    assert!(!err_msg.contains("token=abc"), "{err_msg}");
    assert!(err_msg.contains("redacted_detail"), "{err_msg}");
}

#[tokio::test]
async fn project_admin_status_is_isolated_between_projects() {
    let domain = Arc::new(StaticDomain::default());
    let wilson = Arc::new(StaticWilson::default());
    *domain.aggregates.lock().unwrap() = Some(sample_domain_inputs(600, 400));
    *wilson.inputs.lock().unwrap() = Some(sample_wilson_inputs());
    let (_dir, _db, _docs, cache, state, app) = build_harness(domain.clone(), wilson.clone()).await;

    // Complete a run on project B (`domain`).
    let b_res = state.aggregate_sync.sync_project(PROJECT).await.unwrap();
    assert!(matches!(b_res, AggregateSyncResult::Published { .. }));

    // Provision project A (`proj-a`) with published aggregate_snapshot schema v1 and make ALICE admin ONLY of `proj-a`.
    setup_real_aggregate_catalog_for(&app, &state, "proj-a").await;
    let req = axum::http::Request::builder()
        .method("PUT")
        .uri(format!("/projects/proj-a/admin/roles/{ALICE}"))
        .header("x-reports-service-key", SERVICE_KEY)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(
            json!({"is_project_admin": true}).to_string(),
        ))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Hold lock on `proj-a` externally and call A's sync endpoint as A-only admin ALICE.
    assert_eq!(
        cache.try_lock("aggregate_sync:proj-a", "other", 60).await,
        LockState::Acquired
    );
    let req = axum::http::Request::builder()
        .method("POST")
        .uri("/projects/proj-a/admin/aggregates/sync")
        .header("x-uuid", ALICE)
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = serde_json::from_slice(
        &axum::body::to_bytes(resp.into_body(), 1024 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(body["outcome"], json!("skipped_busy"));
    assert_eq!(body["status"]["project"], json!("proj-a"));
    assert_eq!(body["status"]["last_status"], json!("skipped_busy"));
    assert_eq!(body["status"]["last_snapshot_id"], Value::Null);
    assert_eq!(body["status"]["last_snapshot_order"], Value::Null);
    assert_eq!(body["status"]["last_lineage_digest"], Value::Null);
    assert_eq!(body["status"]["last_source_counts"], Value::Null);
    assert_eq!(body["status"]["last_success_at"], Value::Null);
    assert_eq!(body["status"]["source_observed_at"], Value::Null);
    cache.unlock("aggregate_sync:proj-a", "other").await;

    // Failed A run passes schema preflight, hits upstream Wilson failure (503), and never inherits project B's history.
    let wilson_calls_before = wilson.calls.load(std::sync::atomic::Ordering::SeqCst);
    *wilson.inputs.lock().unwrap() = None;
    let fail_req = axum::http::Request::builder()
        .method("POST")
        .uri("/projects/proj-a/admin/aggregates/sync")
        .header("x-uuid", ALICE)
        .body(axum::body::Body::empty())
        .unwrap();
    let fail_resp = app.clone().oneshot(fail_req).await.unwrap();
    assert_eq!(fail_resp.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(
        wilson.calls.load(std::sync::atomic::Ordering::SeqCst) > wilson_calls_before,
        "upstream failure phase must actually invoke upstream source"
    );
    let a_status = state.aggregate_sync.status_for_project("proj-a");
    assert_eq!(a_status.project.as_deref(), Some("proj-a"));
    assert_eq!(a_status.last_status, "failed");
    assert!(a_status.last_snapshot_id.is_none());
    assert!(a_status.last_source_counts.is_none());

    // Super-admin operations endpoint rejects A-only admin ALICE cleanly.
    let (ops_status, _) = get_json(&app, "/admin/operations", &[("x-uuid", ALICE)]).await;
    assert_eq!(ops_status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn server_shutdown_signal_cancels_active_http_and_scheduler_sync() {
    use std::sync::atomic::{AtomicBool, Ordering};

    struct SlowDomain {
        entered_tx: Arc<tokio::sync::watch::Sender<bool>>,
        aborted_on_drop: Arc<AtomicBool>,
    }
    #[async_trait::async_trait]
    impl DomainSource for SlowDomain {
        async fn list_projects(
            &self,
        ) -> Result<Vec<reports::dal::domain_api::DomainProject>, reports::core::error::ReportError>
        {
            Ok(vec![])
        }
        async fn project_detail(
            &self,
            _slug: &str,
        ) -> Result<reports::dal::domain_api::DomainProjectDetail, reports::core::error::ReportError>
        {
            Ok(Default::default())
        }
        async fn aggregate_inputs(
            &self,
        ) -> Result<DomainAggregateInputs, reports::core::error::ReportError> {
            struct CancelGuard {
                completed: bool,
                aborted: Arc<AtomicBool>,
            }
            impl Drop for CancelGuard {
                fn drop(&mut self) {
                    if !self.completed {
                        self.aborted.store(true, Ordering::SeqCst);
                    }
                }
            }
            let mut guard = CancelGuard {
                completed: false,
                aborted: self.aborted_on_drop.clone(),
            };
            let _ = self.entered_tx.send(true);
            tokio::time::sleep(Duration::from_secs(30)).await;
            guard.completed = true;
            Ok(DomainAggregateInputs::default())
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let url = format!("sqlite://{}?mode=rwc", dir.path().join("r.db").display());
    let db = Arc::new(reports::dal::Db::connect(&url).unwrap());
    db.create_sqlite_test_schema().await.unwrap();
    let docs = Arc::new(reports::dal::MemoryDocuments::default());
    let cache = Arc::new(reports::dal::MemoryCache::default());
    let wilson = Arc::new(StaticWilson::default());
    *wilson.inputs.lock().unwrap() = Some(sample_wilson_inputs());
    let (entered_tx, mut entered_rx) = tokio::sync::watch::channel(false);
    let sched_aborted = Arc::new(AtomicBool::new(false));
    let stores = Stores {
        db: db.clone(),
        docs: docs.clone(),
        cache: cache.clone(),
        domain: Arc::new(SlowDomain {
            entered_tx: Arc::new(entered_tx),
            aborted_on_drop: sched_aborted.clone(),
        }),
    };
    let settings = Settings {
        environment: "test".into(),
        service_api_key: SERVICE_KEY.into(),
        aggregate_sync_enabled: true,
        aggregate_sync_project: PROJECT.into(),
        aggregate_sync_run_timeout_secs: 60,
        ..Settings::default()
    };

    // Provision project and published schema so active sync reaches SlowDomain.
    let setup_state = AppState::new_with_wilson(stores.clone(), &settings, wilson.clone());
    setup_real_aggregate_catalog(&router(setup_state.clone()), &setup_state).await;
    drop(setup_state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let notify = Arc::new(tokio::sync::Notify::new());
    let notify_sig = notify.clone();

    // Phase A: Active background scheduler enters SlowDomain::aggregate_inputs and cancels cleanly at signal onset.
    let server_task = tokio::spawn(serve_listener_until(
        stores.clone(),
        settings.clone(),
        wilson.clone(),
        listener,
        async move {
            notify_sig.notified().await;
        },
    ));
    tokio::time::timeout(Duration::from_secs(3), async {
        while !*entered_rx.borrow() {
            entered_rx.changed().await.unwrap();
        }
    })
    .await
    .expect("scheduler must enter SlowDomain before shutdown");
    notify.notify_one();
    tokio::time::timeout(Duration::from_secs(3), server_task)
        .await
        .expect("scheduler serve_listener_until must finish promptly after shutdown signal")
        .unwrap()
        .unwrap();
    assert!(
        sched_aborted.load(Ordering::SeqCst),
        "scheduler SlowDomain::aggregate_inputs future must be cancelled mid-flight by shutdown"
    );
    assert_eq!(
        cache
            .try_lock(&format!("aggregate_sync:{PROJECT}"), "probe-a", 10)
            .await,
        LockState::Acquired
    );
    cache
        .unlock(&format!("aggregate_sync:{PROJECT}"), "probe-a")
        .await;
    assert_eq!(
        docs.load_records(PROJECT, AGGREGATE_SCHEMA, 100)
            .await
            .unwrap()
            .len(),
        0
    );

    // Phase B: Active HTTP sync enters SlowDomain::aggregate_inputs and returns redacted 503 contract promptly at signal onset.
    let (http_entered_tx, mut http_entered_rx) = tokio::sync::watch::channel(false);
    let http_aborted = Arc::new(AtomicBool::new(false));
    let stores_http = Stores {
        db: db.clone(),
        docs: docs.clone(),
        cache: cache.clone(),
        domain: Arc::new(SlowDomain {
            entered_tx: Arc::new(http_entered_tx),
            aborted_on_drop: http_aborted.clone(),
        }),
    };
    let mut http_settings = settings;
    http_settings.aggregate_sync_enabled = false;
    let listener2 = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr2 = listener2.local_addr().unwrap();
    let notify2 = Arc::new(tokio::sync::Notify::new());
    let notify_sig2 = notify2.clone();

    let server_task2 = tokio::spawn(serve_listener_until(
        stores_http,
        http_settings.clone(),
        wilson.clone(),
        listener2,
        async move {
            notify_sig2.notified().await;
        },
    ));

    let client = reqwest::Client::new();
    let http_task = tokio::spawn(async move {
        client
            .post(format!(
                "http://{addr2}/projects/{PROJECT}/admin/aggregates/sync"
            ))
            .header("x-reports-service-key", SERVICE_KEY)
            .send()
            .await
    });

    tokio::time::timeout(Duration::from_secs(3), async {
        while !*http_entered_rx.borrow() {
            http_entered_rx.changed().await.unwrap();
        }
    })
    .await
    .expect("HTTP /admin/aggregates/sync must enter SlowDomain before shutdown");
    notify2.notify_one();

    let http_resp = tokio::time::timeout(Duration::from_secs(3), http_task)
        .await
        .expect("in-flight HTTP sync must finish promptly at signal onset")
        .unwrap()
        .expect("HTTP sync must return a complete HTTP response before closing");
    assert_eq!(http_resp.status(), reqwest::StatusCode::SERVICE_UNAVAILABLE);
    let err_body = http_resp.text().await.unwrap();
    let err_json: Value = serde_json::from_str(&err_body)
        .unwrap_or_else(|e| panic!("expected JSON 503 error response, got {err_body}: {e}"));
    assert_eq!(err_json["status"], 503);
    assert_eq!(err_json["code"], "storage_unavailable");
    assert_eq!(err_json["error"], "A storage service is unavailable");

    tokio::time::timeout(Duration::from_secs(3), server_task2)
        .await
        .expect("serve_listener_until must finish promptly after HTTP drain")
        .unwrap()
        .unwrap();
    assert!(
        http_aborted.load(Ordering::SeqCst),
        "HTTP SlowDomain::aggregate_inputs future must be cancelled mid-flight by shutdown"
    );
    assert_eq!(
        cache
            .try_lock(&format!("aggregate_sync:{PROJECT}"), "probe-b", 10)
            .await,
        LockState::Acquired
    );
    cache
        .unlock(&format!("aggregate_sync:{PROJECT}"), "probe-b")
        .await;
    assert_eq!(
        docs.load_records(PROJECT, AGGREGATE_SCHEMA, 100)
            .await
            .unwrap()
            .len(),
        0
    );

    // Phase C: Inspect internal per-project settlement status for an active HTTP sync cancelled by shutdown.
    let (c_entered_tx, mut c_entered_rx) = tokio::sync::watch::channel(false);
    let c_aborted = Arc::new(AtomicBool::new(false));
    let stores_c = Stores {
        db,
        docs: docs.clone(),
        cache: cache.clone(),
        domain: Arc::new(SlowDomain {
            entered_tx: Arc::new(c_entered_tx),
            aborted_on_drop: c_aborted.clone(),
        }),
    };
    let shutdown_c_tx = Arc::new(tokio::sync::watch::channel(false).0);
    let cancel_state = AppState::new_with_wilson_and_shutdown(
        stores_c,
        &http_settings,
        wilson,
        shutdown_c_tx.clone(),
    );
    let app_c = router(cancel_state.clone());
    let req_c = axum::http::Request::builder()
        .method("POST")
        .uri(format!("/projects/{PROJECT}/admin/aggregates/sync"))
        .header("x-reports-service-key", SERVICE_KEY)
        .body(axum::body::Body::empty())
        .unwrap();
    let http_c_task = tokio::spawn(async move { app_c.oneshot(req_c).await.unwrap() });

    tokio::time::timeout(Duration::from_secs(3), async {
        while !*c_entered_rx.borrow() {
            c_entered_rx.changed().await.unwrap();
        }
    })
    .await
    .expect("HTTP sync must enter SlowDomain before shutdown settlement check");
    let _ = shutdown_c_tx.send(true);

    let resp_c = tokio::time::timeout(Duration::from_secs(3), http_c_task)
        .await
        .expect("in-flight cancelled HTTP sync must settle promptly")
        .unwrap();
    assert_eq!(resp_c.status(), StatusCode::SERVICE_UNAVAILABLE);
    let bytes_c = axum::body::to_bytes(resp_c.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let json_c: Value = serde_json::from_slice(&bytes_c)
        .unwrap_or_else(|e| panic!("expected JSON 503 error body: {e}"));
    assert_eq!(json_c["status"], 503);
    assert_eq!(json_c["code"], "storage_unavailable");
    assert_eq!(json_c["error"], "A storage service is unavailable");
    assert!(
        c_aborted.load(Ordering::SeqCst),
        "Phase C SlowDomain::aggregate_inputs future must be cancelled mid-flight by shutdown"
    );

    let settled = cancel_state.aggregate_sync.status_for_project(PROJECT);
    assert!(!settled.running);
    assert_eq!(settled.last_status, "failed");
    assert_eq!(
        settled.last_error.as_deref(),
        Some("source_unavailable: aggregate sync cancelled during shutdown")
    );
    assert_eq!(
        cache
            .try_lock(&format!("aggregate_sync:{PROJECT}"), "probe-c", 10)
            .await,
        LockState::Acquired
    );
    cache
        .unlock(&format!("aggregate_sync:{PROJECT}"), "probe-c")
        .await;
    assert_eq!(
        docs.load_records(PROJECT, AGGREGATE_SCHEMA, 100)
            .await
            .unwrap()
            .len(),
        0
    );
}

#[tokio::test]
async fn dataset_service_serves_last_good_on_transient_store_failure_and_clears_on_definition_change()
{
    use std::sync::atomic::{AtomicBool, Ordering};

    struct ToggleFailDocuments {
        inner: Arc<reports::dal::MemoryDocuments>,
        fail_load: AtomicBool,
    }

    #[async_trait::async_trait]
    impl DocumentStore for ToggleFailDocuments {
        async fn insert_records(
            &self,
            records: &[reports::dal::RecordDoc],
        ) -> Result<reports::dal::InsertOutcome, reports::core::error::ReportError> {
            self.inner.insert_records(records).await
        }
        async fn load_records(
            &self,
            project: &str,
            schema_name: &str,
            max: usize,
        ) -> Result<Vec<reports::dal::RecordDoc>, reports::core::error::ReportError> {
            if self.fail_load.load(Ordering::SeqCst) {
                return Err(reports::core::error::ReportError::Unavailable(
                    "transient document store outage".into(),
                ));
            }
            self.inner.load_records(project, schema_name, max).await
        }
        async fn put_snapshot(&self, snapshot: &Value) -> Result<(), reports::core::error::ReportError> {
            self.inner.put_snapshot(snapshot).await
        }
        async fn get_snapshot(
            &self,
            id: &str,
        ) -> Result<Option<Value>, reports::core::error::ReportError> {
            self.inner.get_snapshot(id).await
        }
        async fn put_render_job(&self, job: &Value) -> Result<(), reports::core::error::ReportError> {
            self.inner.put_render_job(job).await
        }
        async fn active_owned_render_expiries(
            &self,
            owner: &str,
            now: i64,
            limit: usize,
        ) -> Result<Vec<i64>, reports::core::error::ReportError> {
            self.inner.active_owned_render_expiries(owner, now, limit).await
        }
        async fn get_render_job(
            &self,
            job_id: &str,
        ) -> Result<Option<Value>, reports::core::error::ReportError> {
            self.inner.get_render_job(job_id).await
        }
        async fn delete_render_job(
            &self,
            job_id: &str,
        ) -> Result<bool, reports::core::error::ReportError> {
            self.inner.delete_render_job(job_id).await
        }
        async fn delete_owned_render_job(
            &self,
            job_id: &str,
            owner: &str,
        ) -> Result<bool, reports::core::error::ReportError> {
            self.inner.delete_owned_render_job(job_id, owner).await
        }
        async fn cleanup_expired_render_jobs(
            &self,
            now_secs: i64,
        ) -> Result<usize, reports::core::error::ReportError> {
            self.inner.cleanup_expired_render_jobs(now_secs).await
        }
        async fn list_snapshots(
            &self,
            project: &str,
            report: &str,
            dataset: &str,
            max: usize,
        ) -> Result<Vec<Value>, reports::core::error::ReportError> {
            self.inner
                .list_snapshots(project, report, dataset, max)
                .await
        }
        async fn delete_fixture_records(
            &self,
            fixture: &str,
        ) -> Result<usize, reports::core::error::ReportError> {
            self.inner.delete_fixture_records(fixture).await
        }
        async fn check_ready(&self) -> Result<(), reports::core::error::ReportError> {
            self.inner.check_ready().await
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let url = format!(
        "sqlite://{}?mode=rwc",
        dir.path().join("last_good.db").display()
    );
    let db = Arc::new(reports::dal::Db::connect(&url).unwrap());
    db.create_sqlite_test_schema().await.unwrap();
    let docs = Arc::new(ToggleFailDocuments {
        inner: Arc::new(reports::dal::MemoryDocuments::default()),
        fail_load: AtomicBool::new(false),
    });
    let cache = Arc::new(reports::dal::MemoryCache::default());
    let domain = Arc::new(StaticDomain::default());
    let wilson = Arc::new(StaticWilson::default());
    *domain.aggregates.lock().unwrap() = Some(sample_domain_inputs(600, 400));
    *wilson.inputs.lock().unwrap() = Some(sample_wilson_inputs());
    let stores = Stores {
        db,
        docs: docs.clone(),
        cache,
        domain,
    };
    let settings = Settings {
        environment: "test".into(),
        service_api_key: SERVICE_KEY.into(),
        aggregate_sync_enabled: true,
        aggregate_sync_project: PROJECT.into(),
        ..Settings::default()
    };
    let state = AppState::new_with_wilson(stores, &settings, wilson);
    let app = router(state.clone());
    setup_real_aggregate_catalog(&app, &state).await;

    let sync_res = state.aggregate_sync.sync_project(PROJECT).await.unwrap();
    assert!(matches!(sync_res, AggregateSyncResult::Published { .. }));

    // Cold read populates result cache and last_good fallback.
    let (s, card1) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}/cards/skill-frequency"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{card1}");
    assert!(!card1["rows"].as_array().unwrap().is_empty());

    // Invalidate primary result cache via records_changed while document store is failing.
    docs.fail_load.store(true, Ordering::SeqCst);
    state
        .datasets
        .records_changed(PROJECT, AGGREGATE_SCHEMA)
        .await;
    let (s, card2) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}/cards/skill-frequency"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{card2}");
    assert_eq!(card2["rows"], card1["rows"]);

    // definition_changed clears last_good too, so subsequent failing load surfaces error instead of stale shape.
    state
        .datasets
        .definition_changed(PROJECT, REPORT_ID, "skill-frequency")
        .await;
    state
        .datasets
        .records_changed(PROJECT, AGGREGATE_SCHEMA)
        .await;
    let (s, _err_card) = get_json(
        &app,
        &format!("/projects/{PROJECT}/showcase/{REPORT_ID}/cards/skill-frequency"),
        &[],
    )
    .await;
    assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
}
