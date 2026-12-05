mod common;

use axum::http::StatusCode;
use common::*;
use reports::dal::catalog::{self, DatasetRecord, ReportMetadata, ReportRecord};
use reports::dal::grants::Grant;
use reports::domain::auth::{Audience, ControlAuthority, Viewer, ViewerScope, Visibility};
use reports::domain::datasets::spec::{DataTier, I18nText};
use reports::domain::reports::{Access, dataset_access, report_access};
use serde_json::json;

const USER_A: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const USER_B: &str = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";

#[tokio::test]
async fn personal_ownership_isolation_and_control_authority() {
    let t = TestApp::new().await;
    t.seed_cortex().await;
    let stores = &t.state.stores;

    let rep_a = ReportRecord {
        project: "cortex".into(),
        slug: "user-a-personal".into(),
        title: I18nText::from([("en".into(), "User A Personal".into())]),
        description: I18nText::default(),
        metadata: ReportMetadata::default(),
        visibility: "restricted".into(),
        discoverable: false,
        updated_at: String::new(),
        source_app: "annotations".into(),
        owner_id: USER_A.into(),
        control_authority: "user_owned".into(),
        audience: "personal".into(),
    };
    catalog::upsert_report(&stores.db, &rep_a).await.unwrap();
    let loaded_a = catalog::get_report(&stores.db, "cortex", "user-a-personal")
        .await
        .unwrap()
        .unwrap();

    let ds_a = DatasetRecord {
        project: "cortex".into(),
        report_slug: "user-a-personal".into(),
        dataset_id: "d1".into(),
        data_tier: DataTier::Real,
        calculation_id: "calc-1".into(),
        calculation_version: 1,
        spec: Default::default(),
        visibility: "restricted".into(),
        discoverable: false,
        source_app: "annotations".into(),
        owner_id: USER_A.into(),
        control_authority: "user_owned".into(),
        audience: "personal".into(),
    };

    let scope_a = ViewerScope::resolve(
        &stores.db,
        Viewer::User {
            uuid: USER_A.into(),
            super_admin: false,
        },
    )
    .await
    .unwrap();
    let scope_b = ViewerScope::resolve(
        &stores.db,
        Viewer::User {
            uuid: USER_B.into(),
            super_admin: false,
        },
    )
    .await
    .unwrap();
    let scope_admin = ViewerScope::resolve(
        &stores.db,
        Viewer::User {
            uuid: "cccccccc-cccc-4ccc-8ccc-cccccccccccc".into(),
            super_admin: true,
        },
    )
    .await
    .unwrap();

    let acc_a = report_access(&scope_a, &loaded_a);
    assert_eq!(acc_a, Access::Readable);
    assert_eq!(
        dataset_access(&scope_a, &loaded_a, acc_a, &ds_a),
        Access::Readable
    );

    let acc_b = report_access(&scope_b, &loaded_a);
    assert_eq!(acc_b, Access::Hidden);
    assert_eq!(
        dataset_access(&scope_b, &loaded_a, acc_b, &ds_a),
        Access::Hidden
    );

    assert_eq!(report_access(&scope_admin, &loaded_a), Access::Readable);

    // App-controlled data: User A can view it if owner, but CANNOT publish it.
    assert!(scope_a.can_publish_owned("cortex", USER_A, ControlAuthority::UserOwned));
    assert!(!scope_a.can_publish_owned("cortex", USER_A, ControlAuthority::AppControlled));
    assert!(scope_admin.can_publish_owned("cortex", USER_A, ControlAuthority::AppControlled));
}

#[tokio::test]
async fn http_personal_cache_isolation_and_route_visibility_change_invalidation() {
    let t = TestApp::new().await;
    t.seed_cortex().await;
    t.ingest(json!([
        event("a", "ollama", "qwen", 100, 10, true),
        event("b", "openai", "gpt", 50, 30, false)
    ]))
    .await;

    // Create a Personal report and dataset owned by USER_A through the HTTP admin routes.
    let (st, _) = t
        .service(
            "PUT",
            "/projects/cortex/admin/reports/personal-a",
            json!({
                "title": { "en": "Personal A" },
                "visibility": "restricted",
                "audience": "personal",
                "owner_id": USER_A,
                "discoverable": false
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = t
        .service(
            "PUT",
            "/projects/cortex/admin/reports/personal-a/datasets/latency-by-model",
            json!({
                "data_tier": "real",
                "calculation_id": "latency-by-model",
                "calculation_version": 1,
                "visibility": "restricted",
                "audience": "personal",
                "owner_id": USER_A,
                "discoverable": false
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);

    // 1. User A requests their Personal report and dataset via HTTP (filling the cache).
    let (st_a_rep, rep_a, _) = t
        .call(
            "GET",
            "/projects/cortex/reports/personal-a",
            &[("x-uuid", USER_A)],
            None,
        )
        .await;
    assert_eq!(st_a_rep, StatusCode::OK);
    assert!(rep_a.to_string().contains("personal-a"));

    let (st_a_ds, ds_a, _) = t
        .call(
            "GET",
            "/projects/cortex/reports/personal-a/datasets/latency-by-model",
            &[("x-uuid", USER_A)],
            None,
        )
        .await;
    assert_eq!(st_a_ds, StatusCode::OK);
    assert!(!ds_a["rows"].as_array().unwrap().is_empty());

    // User B requests the exact same HTTP paths and gets 404 (never receives A's Personal data or A's cache).
    let (st_b_rep, _, _) = t
        .call(
            "GET",
            "/projects/cortex/reports/personal-a",
            &[("x-uuid", USER_B)],
            None,
        )
        .await;
    assert_eq!(st_b_rep, StatusCode::NOT_FOUND);

    let (st_b_ds, _, _) = t
        .call(
            "GET",
            "/projects/cortex/reports/personal-a/datasets/latency-by-model",
            &[("x-uuid", USER_B)],
            None,
        )
        .await;
    assert_eq!(st_b_ds, StatusCode::NOT_FOUND);

    // 2. Visibility change through the real route takes effect on the very next request (including caches).
    let (st, _) = t
        .service(
            "PUT",
            "/projects/cortex/admin/reports/personal-a",
            json!({
                "title": { "en": "Personal A" },
                "visibility": "public",
                "audience": "public",
                "owner_id": USER_A,
                "discoverable": true
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = t
        .service(
            "PUT",
            "/projects/cortex/admin/reports/personal-a/datasets/latency-by-model",
            json!({
                "data_tier": "real",
                "calculation_id": "latency-by-model",
                "calculation_version": 1,
                "visibility": "public",
                "audience": "public",
                "owner_id": USER_A,
                "discoverable": true
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);

    // Very next request: User B can now read both the report and dataset (and fills public cache).
    let (st_b_rep_pub, _, _) = t
        .call(
            "GET",
            "/projects/cortex/reports/personal-a",
            &[("x-uuid", USER_B)],
            None,
        )
        .await;
    assert_eq!(st_b_rep_pub, StatusCode::OK);
    let (st_b_ds_pub, ds_b_pub, _) = t
        .call(
            "GET",
            "/projects/cortex/reports/personal-a/datasets/latency-by-model",
            &[("x-uuid", USER_B)],
            None,
        )
        .await;
    assert_eq!(st_b_ds_pub, StatusCode::OK);
    assert!(!ds_b_pub["rows"].as_array().unwrap().is_empty());

    // Change visibility back to Personal via the real route: very next request refuses User B even though public was cached.
    let (st, _) = t
        .service(
            "PUT",
            "/projects/cortex/admin/reports/personal-a",
            json!({
                "title": { "en": "Personal A" },
                "visibility": "restricted",
                "audience": "personal",
                "owner_id": USER_A,
                "discoverable": false
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);

    let (st_b_after, _, _) = t
        .call(
            "GET",
            "/projects/cortex/reports/personal-a/datasets/latency-by-model",
            &[("x-uuid", USER_B)],
            None,
        )
        .await;
    assert_eq!(st_b_after, StatusCode::NOT_FOUND);

    // User A still reads their own Personal dataset.
    let (st_a_after, _, _) = t
        .call(
            "GET",
            "/projects/cortex/reports/personal-a/datasets/latency-by-model",
            &[("x-uuid", USER_A)],
            None,
        )
        .await;
    assert_eq!(st_a_after, StatusCode::OK);
}

#[test]
fn legacy_visibility_backfill_keeps_public_signed_in_and_granted_access() {
    let public_audience = Audience::from_visibility(Visibility::Public);
    let signed_in_audience = Audience::from_visibility(Visibility::SignedIn);
    let restricted_audience = Audience::from_visibility(Visibility::Restricted);
    assert_eq!(public_audience, Audience::Public);
    assert_eq!(signed_in_audience, Audience::Asodya);
    assert_eq!(restricted_audience, Audience::Personal);

    let guest = ViewerScope::guest();
    let viewer = ViewerScope {
        viewer: Viewer::User {
            uuid: USER_A.into(),
            super_admin: false,
        },
        admin_projects: Vec::new(),
        grants: Vec::new(),
    };
    let grantee = ViewerScope {
        viewer: Viewer::User {
            uuid: USER_A.into(),
            super_admin: false,
        },
        admin_projects: Vec::new(),
        grants: vec![Grant {
            id: "legacy-report-grant".into(),
            user_uuid: USER_A.into(),
            resource_type: "report".into(),
            project: "legacy".into(),
            report: "restricted".into(),
            card_id: None,
            granted_by: None,
            created_at: String::new(),
        }],
    };
    let outsider = ViewerScope {
        viewer: Viewer::User {
            uuid: USER_B.into(),
            super_admin: false,
        },
        admin_projects: Vec::new(),
        grants: Vec::new(),
    };

    assert!(guest.can_read_owned(
        "legacy",
        "public",
        None,
        "",
        Visibility::Public,
        public_audience
    ));
    assert!(!guest.can_read_owned(
        "legacy",
        "signed",
        None,
        "",
        Visibility::SignedIn,
        signed_in_audience
    ));
    assert!(viewer.can_read_owned(
        "legacy",
        "signed",
        None,
        "",
        Visibility::SignedIn,
        signed_in_audience
    ));
    assert!(!guest.can_read_owned(
        "legacy",
        "restricted",
        None,
        "",
        Visibility::Restricted,
        restricted_audience
    ));
    assert!(grantee.can_read_owned(
        "legacy",
        "restricted",
        None,
        "",
        Visibility::Restricted,
        restricted_audience
    ));
    assert!(!outsider.can_read_owned(
        "legacy",
        "restricted",
        None,
        "",
        Visibility::Restricted,
        restricted_audience
    ));

    let report = ReportRecord {
        project: "legacy".into(),
        slug: "restricted".into(),
        title: I18nText::default(),
        description: I18nText::default(),
        metadata: ReportMetadata::default(),
        visibility: "restricted".into(),
        discoverable: false,
        updated_at: String::new(),
        source_app: "legacy".into(),
        owner_id: String::new(),
        control_authority: "app_controlled".into(),
        audience: restricted_audience.as_str().into(),
    };
    let card = |id: &str| DatasetRecord {
        project: "legacy".into(),
        report_slug: "restricted".into(),
        dataset_id: id.into(),
        data_tier: DataTier::Real,
        calculation_id: "legacy-calculation".into(),
        calculation_version: 1,
        spec: Default::default(),
        visibility: "restricted".into(),
        discoverable: false,
        source_app: "legacy".into(),
        owner_id: String::new(),
        control_authority: "app_controlled".into(),
        audience: restricted_audience.as_str().into(),
    };
    let card_grantee = ViewerScope {
        grants: vec![Grant {
            id: "legacy-card-grant".into(),
            user_uuid: USER_A.into(),
            resource_type: "card".into(),
            project: "legacy".into(),
            report: "restricted".into(),
            card_id: Some("d1".into()),
            granted_by: None,
            created_at: String::new(),
        }],
        ..grantee.clone()
    };
    let report_level = report_access(&card_grantee, &report);
    assert_eq!(report_level, Access::Readable);
    assert_eq!(
        dataset_access(&card_grantee, &report, report_level, &card("d1")),
        Access::Readable
    );
    assert_eq!(
        dataset_access(&card_grantee, &report, report_level, &card("d2")),
        Access::Hidden
    );

    let report_grantee = ViewerScope {
        grants: vec![Grant {
            id: "legacy-report-grant".into(),
            user_uuid: USER_A.into(),
            resource_type: "report".into(),
            project: "legacy".into(),
            report: "restricted".into(),
            card_id: None,
            granted_by: None,
            created_at: String::new(),
        }],
        ..grantee
    };
    let report_level = report_access(&report_grantee, &report);
    assert_eq!(report_level, Access::Readable);
    assert_eq!(
        dataset_access(&report_grantee, &report, report_level, &card("d2")),
        Access::Readable
    );
    let outsider_level = report_access(&outsider, &report);
    assert_eq!(outsider_level, Access::Hidden);
    assert_eq!(
        dataset_access(&outsider, &report, outsider_level, &card("d1")),
        Access::Hidden
    );
}
