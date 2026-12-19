use utoipa::OpenApi;

use super::{admin, embeds, public, server, viewer};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Reports API",
        version = "2.0.0",
        description = r#"# Reports API

Reports is the Asodya reporting product: project reports, statistics and dashboards. The Flutter
web app builds the PDF, Markdown and CSV ZIP exports in the browser from these responses.

## Request path

Browsers call the api_for_apps gateway. The gateway removes `/apps/reports/v1` and forwards
the rest to this engine on `127.0.0.1:8109`:

```
https://api.asodya.com/apps/reports/v1/projects/cortex/reports  ->  http://localhost:8109/projects/cortex/reports
```

## Stores

- PostgreSQL `asodya_reports`: projects, reports, datasets, versioned schemas, roles.
- CouchDB `reports_documents`: received records (idempotent by key).
- Redis: temporary cache of results. A Redis failure is a cache miss.

`scripts/migrate.sh` owns the database structure. The engine runs no migration at start;
it stops with a clear message when the schema is missing or outdated.

## Access

- Guest routes (`/catalog`, `/projects/{project}`, `/projects/{project}/reports`, ...) never read identity.
- Session routes get the real `x-uuid` from the gateway session. Super admin is
  `x-access-level: 1` together with `x-uuid`. Project admins come from `user_project_roles`.
- Visibility: `public`, `signed_in`, `restricted`. The effective value of a dataset is the stricter of
  its report and its own value. Guests get 401 (login may help); sessions get 403 (access limited).
- Local operator tools use the `x-reports-service-key` header.

## Languages

`?lang=en|pt-BR|th`, else `Accept-Language`, else English.

## Template-only rendering and limits

App-controlled statistics (such as Certifications quiz stats and Cortex `/telemetry/stats`) render directly through `reports_view` (`VisualChooser.buildTemplate`) using a published immutable template version from `GET /templates` or `GET /projects/{project}/templates`, with **no** Reports dataset, report, or catalog row created per quiz, attempt, view, or user.

### Example (Certifications score distribution)

1. Discover template: `GET /apps/reports/v1/projects/certifications/templates?kind=chart&lang=en`
2. Consumer backend authorizes the caller and computes the aggregate `DatasetPage` (`fields`, `rows`, `meta`).
3. Client binds slots (`bucket -> [score_band]`, `attempts -> [attempt_count]`) and calls `VisualChooser.buildTemplate`, which validates slot counts and `accepted_types` before drawing and shows `ChartFrameState.error` if validation fails.

### Limits

- Published template versions are immutable (`409 Conflict` on overwrite).
- Slot field counts must satisfy `min_count` (when `is_required`) and `max_count`, and field types must match `accepted_types`.
- Card preview limits: `hbar` 10 rows, `table` 8 rows, `map` 8 list items; full table page size is 50 rows.
"#
    ),
    paths(
        server::health,
        server::ready,
        server::version,
        super::logs::stream,
        public::list_projects,
        public::list_templates,
        public::list_project_templates,
        public::project_detail,
        public::project_theme,
        public::list_reports,
        public::global_stats,
        public::project_stats,
        public::showcase,
        public::showcase_card,
        embeds::descriptor,
        embeds::thumbnail,
        embeds::viewer_descriptor,
        embeds::capture_snapshot,
        embeds::snapshot_meta,
        embeds::snapshot_content,
        viewer::me,
        viewer::report_view,
        viewer::dataset_page,
        admin::put_project,
        admin::put_theme,
        admin::put_report,
        admin::delete_report,
        admin::put_dataset,
        admin::delete_dataset,
        admin::list_schemas,
        admin::post_schema,
        admin::publish_schema,
        admin::retire_schema,
        admin::ingest_records,
        admin::post_calculation,
        admin::validate_calculation,
        admin::publish_calculation,
        admin::retire_calculation,
        admin::list_calculations,
        admin::post_snapshot,
        admin::list_snapshots,
        admin::delete_fixture,
        admin::operations,
        admin::sync_project_aggregates,
        admin::put_role,
        admin::delete_role,
        admin::list_roles,
        admin::post_grant,
        admin::list_grants,
        admin::delete_grant,
        super::render_jobs::create_owned,
        super::render_jobs::get_owned,
        super::render_jobs::delete_owned,
        super::render_jobs::create,
        super::render_jobs::get,
        super::render_jobs::delete,
        super::render_jobs::cleanup,
    ),
    components(schemas(
        crate::domain::models::ProjectSummary,
        crate::domain::models::ReportSummary,
        crate::domain::models::ReportView,
        crate::domain::models::ReportPeriod,
        crate::domain::models::Paged<crate::domain::models::ProjectSummary>,
        crate::domain::models::Paged<crate::domain::models::ReportSummary>,
        crate::domain::datasets::DatasetDescriptor,
        crate::domain::datasets::DatasetPage,
        crate::domain::datasets::FieldInfo,
        crate::domain::datasets::FilterInfo,
        crate::domain::datasets::FilterOption,
        crate::domain::datasets::spec::DataTier,
        crate::domain::auth::Visibility,
        crate::domain::themes::ProjectTheme,
        crate::domain::themes::ThemeTokens,
        crate::domain::stats::ProjectStats,
        crate::domain::stats::GlobalStats,
        crate::domain::stats::ReportCount,
        crate::domain::stats::DayCount,
        crate::domain::guardrail::SchemaField,
        crate::domain::guardrail::ValidationError,
        crate::domain::guardrail::ValidationViolationType,
        crate::domain::ingest::SchemaDraftRequest,
        crate::domain::ingest::IngestRequest,
        crate::domain::ingest::IngestRecord,
        crate::domain::ingest::IngestResponse,
        crate::dal::InsertOutcome,
        crate::dal::SchemaVersion,
        crate::dal::ProjectRecord,
        crate::dal::ReportRecord,
        crate::dal::ReportMetadata,
        crate::dal::PeriodSource,
        admin::ProjectBody,
        admin::ReportBody,
        admin::DatasetBody,
        admin::RoleBody,
        admin::FixtureRemoval,
        admin::OperationsView,
        admin::AggregateSyncResponse,
        crate::domain::aggregate_sync::AggregateSyncStatus,
        crate::domain::aggregate_sync::AggregateSourceCounts,
        crate::domain::aggregate_sync::AggregateSyncResult,
        crate::domain::embeds::ViewerEmbedDescriptor,
        crate::domain::embeds::EmbedPlaceholder,
        crate::domain::embeds::CardSnapshotMeta,
        crate::domain::embeds::CardSnapshotContent,
        crate::dal::TemplateSlot,
        crate::dal::TemplateOption,
        crate::dal::VisualTemplateVersion,
        crate::dal::TemplateDiscoveryItem,
        crate::dal::CardVisualBinding,
        crate::domain::user_render_jobs::UserRenderJobResponse,
        crate::domain::user_render_jobs::CreateUserRenderJobInput,
        crate::domain::user_render_jobs::RenderJobSource,
        crate::domain::render_jobs::CreateRenderJobInput,
        crate::domain::render_jobs::RenderJob,
        crate::domain::render_jobs::CleanupOutcome,
        crate::domain::render_jobs::DeleteRenderJobOutcome,
        crate::domain::datasets::service::LoadedCollection,
        admin::GrantBody,
        crate::dal::Grant,
        crate::dal::CalculationVersion,
        crate::dal::InputRef,
        crate::domain::calculations::CalculationDraftRequest,
        crate::domain::datasets::service::Lineage,
        crate::domain::datasets::service::Watermark,
        crate::dal::domain_api::DomainProject,
        crate::dal::domain_api::DomainProjectDetail,
        crate::dal::domain_api::DomainLink,
        crate::dal::domain_api::DomainCategory,
        crate::dal::domain_api::DomainStatistic,
        crate::dal::domain_api::DomainCollaborator,
        crate::domain::composition::DomainDetails,
        crate::domain::composition::DomainStatus,
        crate::dal::ProjectRole,
        crate::domain::reports::ShowcaseView,
        crate::domain::models::AccessSummary,
        crate::domain::reports::ShowcaseCard,
        crate::domain::reports::Skeleton,
        viewer::MeResponse,
        server::HealthResponse,
        server::VersionResponse,
        server::VersionMessage,
        server::VersionData,
        crate::domain::datasets::service::CacheCounters,
    )),
    tags(
        (name = "Projects", description = "Selected Asodya projects, themes and statistics"),
        (name = "Reports", description = "Reports and dataset rows with the access rules applied"),
        (name = "Session", description = "The signed-in caller"),
        (name = "Admin", description = "Catalog writes, versioned schemas and record ingestion"),
        (name = "Health", description = "Liveness and readiness"),
    )
)]
pub struct ApiDoc;
