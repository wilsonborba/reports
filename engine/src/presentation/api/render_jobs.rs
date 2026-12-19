use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

use super::identity::Caller;
use super::server::AppState;
use super::viewer::private;
use crate::core::error::ReportError;
use crate::domain::auth::ViewerScope;
use crate::domain::render_jobs::{self, CreateRenderJobInput};

fn require_trusted_service(scope: &ViewerScope) -> Result<(), ReportError> {
    if scope.is_super_admin() {
        Ok(())
    } else if !scope.is_authenticated() {
        Err(ReportError::Unauthorized)
    } else {
        Err(ReportError::Forbidden(
            "render_jobs require a trusted service key".into(),
        ))
    }
}

#[derive(Debug, Deserialize)]
pub struct DeleteRenderJobQuery {
    #[serde(default)]
    pub confirmed: bool,
}

#[derive(Debug, Deserialize)]
pub struct CleanupQuery {
    pub now_secs: Option<i64>,
}

#[utoipa::path(
    post,
    path = "/admin/render_jobs",
    summary = "Create a temporary validated question visual render job",
    responses(
        (status = 201, description = "Render job created", body = render_jobs::RenderJob),
        (status = 400, description = "Invalid input"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Forbidden"),
        (status = 409, description = "Template not published")
    ),
    tag = "RenderJobs"
)]
pub async fn create(
    State(state): State<Arc<AppState>>,
    Caller(scope): Caller,
    Json(body): Json<CreateRenderJobInput>,
) -> Result<Response, ReportError> {
    require_trusted_service(&scope)?;
    let job = render_jobs::create_job(&state.stores, body).await?;
    let mut resp = private(job);
    *resp.status_mut() = StatusCode::CREATED;
    Ok(resp)
}

#[utoipa::path(
    get,
    path = "/admin/render_jobs/{job_id}",
    summary = "Read a temporary question visual render job",
    responses(
        (status = 200, description = "Render job", body = render_jobs::RenderJob),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Forbidden"),
        (status = 404, description = "Not found or expired")
    ),
    tag = "RenderJobs"
)]
pub async fn get(
    State(state): State<Arc<AppState>>,
    Caller(scope): Caller,
    Path(job_id): Path<String>,
) -> Result<Response, ReportError> {
    require_trusted_service(&scope)?;
    let job = render_jobs::get_job(&state.stores, &job_id).await?;
    Ok(private(job))
}

#[utoipa::path(
    delete,
    path = "/admin/render_jobs/{job_id}",
    summary = "Delete a temporary render job after durable FSM save confirmation",
    params(("confirmed" = bool, Query, description = "Must be true after durable save")),
    responses(
        (status = 200, description = "Render job deleted", body = render_jobs::DeleteRenderJobOutcome),
        (status = 409, description = "Save confirmation required"),
        (status = 404, description = "Not found")
    ),
    tag = "RenderJobs"
)]
pub async fn delete(
    State(state): State<Arc<AppState>>,
    Caller(scope): Caller,
    Path(job_id): Path<String>,
    Query(q): Query<DeleteRenderJobQuery>,
) -> Result<Response, ReportError> {
    require_trusted_service(&scope)?;
    let out = render_jobs::delete_job(&state.stores, &job_id, q.confirmed).await?;
    Ok(private(out))
}

#[utoipa::path(
    post,
    path = "/admin/render_jobs/cleanup",
    summary = "Clean up expired temporary render jobs",
    responses((status = 200, description = "Cleanup outcome", body = render_jobs::CleanupOutcome)),
    tag = "RenderJobs"
)]
pub async fn cleanup(
    State(state): State<Arc<AppState>>,
    Caller(scope): Caller,
    Query(q): Query<CleanupQuery>,
) -> Result<Response, ReportError> {
    require_trusted_service(&scope)?;
    let out = render_jobs::cleanup_expired(&state.stores, q.now_secs).await?;
    Ok((StatusCode::OK, private(out)).into_response())
}

#[utoipa::path(post, path = "/render_jobs", request_body = crate::domain::user_render_jobs::CreateUserRenderJobInput,
    responses((status=201, description="Owner-scoped render job", body=crate::domain::user_render_jobs::UserRenderJobResponse),
    (status=400, description="Invalid template, source, filter, binding or size"),
    (status=401, description="User session required"),(status=403, description="Source access denied"),
    (status=404, description="Source is missing or hidden"),(status=422, description="Invalid or unknown request field"),
    (status=429, description="Four active jobs; Retry-After gives earliest expiry"),
    (status=503, description="Storage unavailable")), tag="RenderJobs")]
pub async fn create_owned(
    State(state): State<Arc<AppState>>,
    Caller(scope): Caller,
    Json(body): Json<crate::domain::user_render_jobs::CreateUserRenderJobInput>,
) -> Result<Response, ReportError> {
    let job = crate::domain::user_render_jobs::create(&state.stores, &state.datasets, &scope, body)
        .await?;
    let mut response = private(job);
    *response.status_mut() = StatusCode::CREATED;
    Ok(response)
}
#[utoipa::path(get, path="/render_jobs/{job_id}", responses((status=200, description="Owned job after source access check", body=crate::domain::user_render_jobs::UserRenderJobResponse),
    (status=400, description="Published template is unavailable"),(status=401, description="User session required"),
    (status=403, description="Source access revoked"),(status=404, description="Missing, hidden, expired or not owned"),
    (status=409, description="source_changed: prepare a new authorized snapshot"),
    (status=503, description="Storage unavailable")), tag="RenderJobs")]
pub async fn get_owned(
    State(state): State<Arc<AppState>>,
    Caller(scope): Caller,
    Path(id): Path<String>,
) -> Result<Response, ReportError> {
    Ok(private(
        crate::domain::user_render_jobs::get(&state.stores, &state.datasets, &scope, &id).await?,
    ))
}
#[utoipa::path(delete, path="/render_jobs/{job_id}", params(("confirmed"=bool,Query,description="Durable save confirmed")),
    responses((status=200, description="Owned job discarded", body=render_jobs::DeleteRenderJobOutcome),
    (status=401, description="User session required"),(status=404, description="Missing, expired or not owned"),(status=409, description="Save confirmation required"),(status=503, description="Storage unavailable")), tag="RenderJobs")]
pub async fn delete_owned(
    State(state): State<Arc<AppState>>,
    Caller(scope): Caller,
    Path(id): Path<String>,
    Query(query): Query<DeleteRenderJobQuery>,
) -> Result<Response, ReportError> {
    Ok(private(
        crate::domain::user_render_jobs::delete(&state.stores, &scope, &id, query.confirmed)
            .await?,
    ))
}
