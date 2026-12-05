mod common;

use common::TestApp;
use reports::{
    core::error::ReportError,
    dal::{sql::Db, templates},
};

#[tokio::test]
async fn conflicting_template_preflight_does_not_publish_earlier_missing_templates() {
    let app = TestApp::new().await;
    let db: &Db = &app.state.stores.db;
    let mut conflicting = templates::comparison_catalog_templates()
        .into_iter()
        .find(|template| template.template_id == "stacked_bar")
        .unwrap();
    conflicting.visual = "bar".into();
    templates::save_draft(db, &conflicting).await.unwrap();
    assert!(templates::publish(db, "stacked_bar", 1).await.unwrap());

    let result = templates::ensure_aggregate_visual_templates(db).await;

    assert!(matches!(result, Err(ReportError::Conflict(_))));
    assert!(templates::get_version(db, "horizontal_bar", 1)
        .await
        .unwrap()
        .is_none());
    let retained = templates::get_version(db, "stacked_bar", 1)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(retained.visual, "bar");
}
