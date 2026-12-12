use axum::{
    extract::Query,
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use reports::dal::{CouchDocuments, DocumentStore};
use serde_json::{json, Value};
use std::collections::HashMap;
const OWNER: &str = "00000000-0000-4000-8000-000000000073";

#[tokio::test]
async fn admission_uses_bounded_primary_index_metadata_without_loading_rows() {
    let app=Router::new().route("/test/_all_docs",get(|Query(query):Query<HashMap<String,String>>|async move {
        assert_eq!(query["limit"],"4");assert_eq!(query["include_docs"],"false");
        assert_eq!(query["startkey"],json!(format!("render-user:{OWNER}:{:020}:",101)).to_string());
        Json(json!({"rows":[{"id":format!("render-user:{OWNER}:{:020}:job",200),"value":{"rev":"1-a"}}]}))
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let docs = CouchDocuments::new(&format!("http://{address}"), "test", None, None).unwrap();
    assert_eq!(
        docs.active_owned_render_expiries(OWNER, 100, 4)
            .await
            .unwrap(),
        vec![200]
    );
    server.abort();
}

#[tokio::test]
async fn owned_delete_keeps_owner_selector_and_revision_compare_under_race() {
    let app = Router::new()
        .route(
            "/test/_find",
            post(|Json(query): Json<Value>| async move {
                assert_eq!(query["selector"]["owner_user_uuid"], OWNER);
                assert_eq!(query["selector"]["job_id"], "job");
                Json(json!({"docs":[{"_id":"owned-job","_rev":"7-original"}]}))
            }),
        )
        .route(
            "/test/owned-job",
            delete(|Query(query): Query<HashMap<String, String>>| async move {
                assert_eq!(query["rev"], "7-original");
                (StatusCode::CONFLICT, Json(json!({"error":"conflict"})))
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let docs = CouchDocuments::new(&format!("http://{address}"), "test", None, None).unwrap();
    assert!(!docs.delete_owned_render_job("job", OWNER).await.unwrap());
    server.abort();
}
