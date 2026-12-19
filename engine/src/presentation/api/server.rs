use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Serialize;
use tower_http::trace::TraceLayer;
use utoipa::{OpenApi, ToSchema};

use super::{admin, docs::ApiDoc, embeds, public, viewer};
use crate::core::config::Settings;
use crate::core::error::ReportError;
use crate::dal::domain_api::HttpDomain;
use crate::dal::wilson_api::{HttpWilson, WilsonSource};
use crate::dal::{CouchDocuments, Db, RedisCache, Stores};
use crate::domain::aggregate_sync::{spawn_scheduler, AggregateSyncService};
use crate::domain::auth::ServiceKeyRing;
use crate::domain::datasets::service::CacheCounters;
use crate::domain::datasets::DatasetService;

pub struct AppState {
    pub stores: Stores,
    pub datasets: Arc<DatasetService>,
    pub wilson: Arc<dyn WilsonSource>,
    pub aggregate_sync: Arc<AggregateSyncService>,
    pub keys: ServiceKeyRing,
    pub settings: Settings,
    pub shutdown_tx: Arc<tokio::sync::watch::Sender<bool>>,
    pub shutdown: tokio::sync::watch::Receiver<bool>,
}

impl AppState {
    pub fn new(stores: Stores, settings: &Settings) -> Arc<Self> {
        let wilson: Arc<dyn WilsonSource> = Arc::new(
            HttpWilson::new(
                &settings.wilson_api_url,
                std::time::Duration::from_millis(settings.aggregate_source_timeout_ms),
            )
            .expect("Wilson HTTP client"),
        );
        Self::new_with_wilson(stores, settings, wilson)
    }

    pub fn new_with_wilson(
        stores: Stores,
        settings: &Settings,
        wilson: Arc<dyn WilsonSource>,
    ) -> Arc<Self> {
        let (shutdown_tx, _) = tokio::sync::watch::channel(false);
        Self::new_with_wilson_and_shutdown(stores, settings, wilson, Arc::new(shutdown_tx))
    }

    pub fn new_with_wilson_and_shutdown(
        stores: Stores,
        settings: &Settings,
        wilson: Arc<dyn WilsonSource>,
        shutdown_tx: Arc<tokio::sync::watch::Sender<bool>>,
    ) -> Arc<Self> {
        let datasets = Arc::new(DatasetService::new(stores.clone(), settings));
        let aggregate_sync = Arc::new(AggregateSyncService::new(
            datasets.clone(),
            wilson.clone(),
            settings,
        ));
        let shutdown = shutdown_tx.subscribe();
        Arc::new(Self {
            datasets,
            wilson,
            aggregate_sync,
            keys: ServiceKeyRing::new(&settings.service_api_key, &settings.api_keys),
            settings: settings.clone(),
            stores,
            shutdown_tx,
            shutdown,
        })
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    /// ok, degraded (Redis down: no cache) or down (PostgreSQL or CouchDB down)
    pub status: &'static str,
    pub version: &'static str,
    pub postgres: bool,
    pub couchdb: bool,
    pub redis: bool,
    pub cache: CacheCounters,
}

async fn health_of(state: &AppState) -> HealthResponse {
    let (postgres, couchdb, redis) = tokio::join!(
        state.stores.db.health(),
        state.stores.docs.health(),
        state.stores.cache.health()
    );
    HealthResponse {
        status: if !(postgres && couchdb) {
            "down"
        } else if !redis {
            "degraded"
        } else {
            "ok"
        },
        version: env!("CARGO_PKG_VERSION"),
        postgres,
        couchdb,
        redis,
        cache: state.datasets.counters(),
    }
}

#[utoipa::path(
    get,
    path = "/health",
    summary = "Liveness and store status",
    description = "Always 200 while the process runs. Example: `curl https://api.asodya.com/apps/reports/v1/health`",
    responses((status = 200, description = "Store status", body = HealthResponse)),
    tag = "Health"
)]
pub async fn health(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    Json(health_of(&state).await)
}

#[utoipa::path(
    get,
    path = "/ready",
    summary = "Readiness",
    description = "200 when PostgreSQL and CouchDB answer. Redis down gives `degraded` but stays ready, because Redis is only a cache.",
    responses((status = 200, description = "Ready", body = HealthResponse), (status = 503, description = "Not ready", body = HealthResponse)),
    tag = "Health"
)]
pub async fn ready(State(state): State<Arc<AppState>>) -> (StatusCode, Json<HealthResponse>) {
    let h = health_of(&state).await;
    let code = if h.postgres && h.couchdb {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (code, Json(h))
}

/// Admin routes. `with_reads` adds the GET routes, only under `/admin/projects/...`:
/// under `/projects/*` the gateway treats every GET as public.
fn admin_routes(with_reads: bool) -> Router<Arc<AppState>> {
    let schemas = if with_reads {
        get(admin::list_schemas).post(admin::post_schema)
    } else {
        post(admin::post_schema)
    };
    let grants = if with_reads {
        get(admin::list_grants).post(admin::post_grant)
    } else {
        post(admin::post_grant)
    };
    let calcs = if with_reads {
        get(admin::list_calculations).post(admin::post_calculation)
    } else {
        post(admin::post_calculation)
    };
    let snapshots = if with_reads {
        get(admin::list_snapshots).post(admin::post_snapshot)
    } else {
        post(admin::post_snapshot)
    };
    let mut router = Router::new()
        .route("/calculations", calcs)
        .route(
            "/calculations/:calculation/versions/:version/validate",
            post(admin::validate_calculation),
        )
        .route(
            "/calculations/:calculation/versions/:version/publish",
            post(admin::publish_calculation),
        )
        .route(
            "/calculations/:calculation/versions/:version/retire",
            post(admin::retire_calculation),
        )
        .route("/reports/:report/datasets/:dataset/snapshots", snapshots)
        .route(
            "/reports/:report/datasets/:dataset/meta",
            get(admin::get_dataset_meta).put(admin::put_dataset_meta),
        )
        .route(
            "/reports/:report/datasets/:dataset/visual",
            put(admin::put_card_visual),
        )
        .route("/templates", post(admin::post_template))
        .route(
            "/templates/:template/versions/:version/publish",
            post(admin::publish_template),
        )
        .route("/grants", grants)
        .route("/grants/:grant", axum::routing::delete(admin::delete_grant))
        .route(
            "/roles/:user",
            put(admin::put_role).delete(admin::delete_role),
        );
    if with_reads {
        router = router.route("/roles", get(admin::list_roles));
    }
    router
        .route("/project", put(admin::put_project))
        .route("/theme", put(admin::put_theme))
        .route(
            "/reports/:report",
            put(admin::put_report).delete(admin::delete_report),
        )
        .route(
            "/reports/:report/datasets/:dataset",
            put(admin::put_dataset).delete(admin::delete_dataset),
        )
        .route("/schemas", schemas)
        .route(
            "/schemas/:schema/versions/:version/publish",
            post(admin::publish_schema),
        )
        .route(
            "/schemas/:schema/versions/:version/retire",
            post(admin::retire_schema),
        )
        .route("/ingest/:schema", post(admin::ingest_records))
        .route("/aggregates/sync", post(admin::sync_project_aggregates))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VersionMessage {
    pub code: &'static str,
    pub text: &'static str,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VersionData {
    pub app_id: &'static str,
    pub version: &'static str,
    pub deployed_at: &'static str,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VersionResponse {
    pub message: VersionMessage,
    pub data: VersionData,
}

#[utoipa::path(
    get,
    path = "/version",
    summary = "Service version and deployment timestamp",
    description = "Returns the package version and ICT (+07:00) deployment timestamp without querying any store.",
    responses((status = 200, description = "Version info", body = VersionResponse)),
    tag = "Health"
)]
pub async fn version() -> (StatusCode, Json<VersionResponse>) {
    (
        StatusCode::OK,
        Json(VersionResponse {
            message: VersionMessage {
                code: "version_retrieved",
                text: "Reports backend version retrieved.",
            },
            data: VersionData {
                app_id: "reports",
                version: env!("CARGO_PKG_VERSION"),
                deployed_at: env!("REPORTS_DEPLOYED_AT"),
            },
        }),
    )
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/logs/stream", get(super::logs::stream))
        .route("/openapi.json", get(|| async { Json(ApiDoc::openapi()) }))
        .route("/", get(|| async { Json(serde_json::json!({"service": "reports", "openapi": "/openapi.json"})) }))
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/version", get(version))
        // Guest routes (gateway public rule).
        .route("/catalog", get(public::list_projects))
        .route("/templates", get(public::list_templates))
        .route("/projects", get(public::list_projects))
        .route("/projects/:project", get(public::project_detail))
        .route("/projects/:project/templates", get(public::list_project_templates))
        .route("/projects/:project/theme", get(public::project_theme))
        .route("/projects/:project/reports", get(public::list_reports))
        .route("/projects/:project/stats", get(public::project_stats))
        .route("/projects/:project/showcase/:report", get(public::showcase))
        .route("/projects/:project/showcase/:report/cards/:card", get(public::showcase_card))
        .route("/projects/:project/showcase/:report/cards/:dataset/embed", get(embeds::descriptor))
        .route("/projects/:project/showcase/:report/cards/:dataset/thumbnail.png", get(embeds::thumbnail))
        .route("/stats", get(public::global_stats))
        // Session routes (gateway session rule).
        .route("/me", get(viewer::me))
        .route("/projects/:project/items", post(super::owner::create_item))
        .route(
            "/items/:id",
            get(super::owner::get_item)
                .patch(super::owner::patch_item)
                .delete(super::owner::delete_item),
        )
        .route(
            "/items/:id/dataset",
            axum::routing::put(super::owner::replace_dataset),
        )
        .route("/projects/:project/reports/:report", get(viewer::report_view))
        .route("/projects/:project/reports/:report/datasets/:dataset", get(viewer::dataset_page))
        .route("/projects/:project/reports/:report/cards/:dataset", get(viewer::dataset_page))
        .route(
            "/projects/:project/reports/:report/cards/:dataset/embed",
            get(embeds::viewer_descriptor),
        )
        .route(
            "/projects/:project/reports/:report/cards/:dataset/snapshots",
            post(embeds::capture_snapshot),
        )
        .route(
            "/projects/:project/reports/:report/cards/:dataset/snapshots/:snapshot",
            get(embeds::snapshot_meta),
        )
        .route(
            "/projects/:project/reports/:report/cards/:dataset/snapshots/:snapshot/content",
            get(embeds::snapshot_content),
        )
        // Admin routes (both prefixes; the engine checks the role on every call).
        .nest("/projects/:project/admin", admin_routes(false))
        .nest("/admin/projects/:project", admin_routes(true))
        .route("/admin/fixtures/:manifest", axum::routing::delete(admin::delete_fixture))
        .route("/admin/operations", get(admin::operations))
        .route("/render_jobs", post(super::render_jobs::create_owned))
        .route(
            "/render_jobs/:job_id",
            get(super::render_jobs::get_owned).delete(super::render_jobs::delete_owned),
        )
        .route("/admin/render_jobs", post(super::render_jobs::create))
        .route(
            "/admin/render_jobs/cleanup",
            post(super::render_jobs::cleanup),
        )
        .route(
            "/admin/render_jobs/:job_id",
            get(super::render_jobs::get).delete(super::render_jobs::delete),
        )
        // The request log keeps the path only: a query can hold a login artifact.
        .layer(TraceLayer::new_for_http().make_span_with(|req: &axum::http::Request<axum::body::Body>| {
            tracing::debug_span!("request", method = %req.method(), path = %req.uri().path())
        }))
        .layer(axum::middleware::from_fn(super::logs::request_log))
        .with_state(state)
}

/// Opens the production stores and checks them. Nothing is migrated or created here.
pub async fn production_stores(settings: &Settings) -> Result<Stores, ReportError> {
    let db = Db::connect(&settings.database_url)?;
    db.check_schema().await?;
    let docs = CouchDocuments::new(
        &settings.couchdb_url,
        &settings.couchdb_database,
        settings.couchdb_user.clone(),
        settings.couchdb_password.clone(),
    )?;
    use crate::dal::DocumentStore;
    docs.check_ready().await?;
    let cache = RedisCache::new(&settings.redis_url, &settings.redis_namespace)
        .map_err(|e| ReportError::Internal(format!("Redis configuration: {e}")))?;
    let domain = HttpDomain::new(
        &settings.domain_api_url,
        &settings.domain_public_url,
        std::time::Duration::from_millis(settings.domain_timeout_ms),
    )?;
    Ok(Stores {
        db: Arc::new(db),
        docs: Arc::new(docs),
        cache: Arc::new(cache),
        domain: Arc::new(domain),
    })
}

#[cfg(unix)]
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}

#[cfg(not(unix))]
async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

/// Serves on an already-bound listener, broadcasts shutdown at signal onset, and joins the scheduler on every exit path.
pub async fn serve_listener_until<F>(
    stores: Stores,
    settings: Settings,
    wilson: Arc<dyn WilsonSource>,
    listener: tokio::net::TcpListener,
    signal: F,
) -> anyhow::Result<()>
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    let shutdown_tx = Arc::new(tokio::sync::watch::channel(false).0);
    let state =
        AppState::new_with_wilson_and_shutdown(stores, &settings, wilson, shutdown_tx.clone());
    tracing::info!("service keys: {}", state.keys.names().join(", "));

    let sync_handle =
        if settings.aggregate_sync_enabled && !settings.aggregate_sync_project.trim().is_empty() {
            tracing::info!(
                project = %settings.aggregate_sync_project.trim(),
                interval_minutes = settings.aggregate_sync_interval_minutes,
                "starting automated Domain+Wilson aggregate snapshot scheduler"
            );
            Some(spawn_scheduler(
                state.aggregate_sync.clone(),
                settings.aggregate_sync_project.trim().to_string(),
                settings.aggregate_sync_interval_minutes,
                shutdown_tx.subscribe(),
            ))
        } else {
            None
        };

    let tx_on_signal = shutdown_tx.clone();
    let graceful_signal = async move {
        signal.await;
        tracing::info!("shutdown signal received; cancelling active aggregate sync work");
        let _ = tx_on_signal.send(true);
    };

    let serve_res = axum::serve(listener, router(state))
        .with_graceful_shutdown(graceful_signal)
        .await;

    // Guarantee cooperative shutdown broadcast and scheduler join on every exit path (normal or error).
    let _ = shutdown_tx.send(true);
    if let Some(handle) = sync_handle {
        let _ = handle.await;
    }
    serve_res?;
    Ok(())
}

pub async fn run_server(settings: Settings) -> anyhow::Result<()> {
    if settings.is_production() && settings.service_api_key.is_empty() {
        anyhow::bail!(
            "REPORTS_SERVICE_API_KEY is required when APP_ENV is '{}'",
            settings.environment
        );
    }
    let stores = production_stores(&settings)
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let addr: SocketAddr = format!("{}:{}", settings.server_host, settings.server_port).parse()?;
    // Bind the listening socket before starting the background scheduler so bind failure never leaves a scheduler task.
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Reports engine listening on http://{addr} (OpenAPI at /openapi.json)");
    let wilson: Arc<dyn WilsonSource> = Arc::new(
        HttpWilson::new(
            &settings.wilson_api_url,
            std::time::Duration::from_millis(settings.aggregate_source_timeout_ms),
        )
        .map_err(|e| anyhow::anyhow!("{e}"))?,
    );
    serve_listener_until(stores, settings, wilson, listener, shutdown_signal()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn version_endpoint_returns_rule29_envelope_and_ict_timestamp() {
        let (status, Json(body)) = version().await;
        assert_eq!(status, StatusCode::OK);
        let value = serde_json::to_value(body).expect("serialize version response");
        assert_eq!(value["message"]["code"], "version_retrieved");
        assert_eq!(
            value["message"]["text"],
            "Reports backend version retrieved."
        );
        assert_eq!(value["data"]["app_id"], "reports");
        assert_eq!(value["data"]["version"], env!("CARGO_PKG_VERSION"));
        let deployed_at = value["data"]["deployed_at"]
            .as_str()
            .expect("deployed_at string");
        assert!(
            deployed_at.ends_with("+07:00"),
            "expected +07:00 offset, got {deployed_at}"
        );
        chrono::DateTime::parse_from_rfc3339(deployed_at).expect("valid RFC 3339 deployed_at");
    }
}
