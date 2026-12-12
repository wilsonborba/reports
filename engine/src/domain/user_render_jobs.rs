//! User-owned temporary jobs. The source remains the authority for access and rows.
use super::auth::ViewerScope;
use super::datasets::{DatasetService, FieldInfo, FilterParam};
use super::owner::DEFAULT_MAX_UPLOAD_RECORDS;
use super::render_jobs::{self, CreateRenderJobInput, DeleteRenderJobOutcome, RenderJob};
use crate::core::error::ReportError;
use crate::dal::{render_job_lock, templates, Stores};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use utoipa::ToSchema;

pub const MAX_ACTIVE_JOBS: usize = 4;
pub const MAX_USER_TTL_SECONDS: i64 = 900;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RenderJobSource {
    pub project: String,
    pub report: String,
    pub dataset: String,
    /// Complete existing f.<field>, f.<field>.from and f.<field>.to query keys.
    #[serde(default)]
    pub filters: BTreeMap<String, String>,
    /// en, pt-BR or th; English when omitted.
    pub lang: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateUserRenderJobInput {
    pub template_id: String,
    pub template_version: i64,
    pub source: RenderJobSource,
    pub mapping: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub config: Value,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub scale: Option<u8>,
    /// User jobs expire within 1 to 900 seconds.
    pub ttl_seconds: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UserRenderJobResponse {
    #[serde(flatten)]
    pub job: RenderJob,
    /// Authoritative captured field labels, types, units and missing-data semantics.
    pub fields: Vec<FieldInfo>,
}

fn response(job: RenderJob, fields: Vec<FieldInfo>) -> Result<UserRenderJobResponse, ReportError> {
    let response = UserRenderJobResponse { job, fields };
    let size = serde_json::to_vec(&response)
        .map_err(|_| ReportError::Internal("Render response could not be encoded".into()))?
        .len();
    if size > super::owner::DEFAULT_MAX_UPLOAD_BYTES {
        return Err(invalid(
            "source_too_large: complete render response exceeds 1 MiB; narrow its filters",
        ));
    }
    Ok(response)
}

fn owner(scope: &ViewerScope) -> Result<String, ReportError> {
    let value = scope.user_uuid().ok_or(ReportError::Unauthorized)?;
    uuid::Uuid::parse_str(value)
        .map(|uuid| uuid.to_string())
        .map_err(|_| ReportError::Unauthorized)
}
fn missing() -> ReportError {
    ReportError::not_found("render job")
}
fn invalid(message: &str) -> ReportError {
    ReportError::BadRequest(message.into())
}

impl RenderJobSource {
    fn validate(&self) -> Result<(), ReportError> {
        if [&self.project, &self.report, &self.dataset]
            .iter()
            .any(|value| !super::catalog::valid_slug(value))
        {
            return Err(invalid(
                "invalid_source: use existing project, report and dataset identifiers",
            ));
        }
        if self
            .lang
            .as_deref()
            .is_some_and(|lang| !["en", "pt-BR", "th"].contains(&lang))
        {
            return Err(invalid("invalid_source: language must be en, pt-BR or th"));
        }
        if self.filters.len() > 32
            || self.filters.iter().any(|(key, value)| {
                !key.starts_with("f.")
                    || key.len() <= 2
                    || key.len() > 128
                    || value.len() > 2048
                    || key.chars().any(char::is_control)
                    || value.chars().any(char::is_control)
            })
        {
            return Err(invalid(
                "invalid_filters: use at most 32 bounded f.<field> query filters",
            ));
        }
        Ok(())
    }
    fn language(&self) -> &str {
        self.lang.as_deref().unwrap_or("en")
    }
    fn parsed_filters(&self) -> Vec<FilterParam> {
        FilterParam::parse_query(
            &self
                .filters
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect::<HashMap<_, _>>(),
        )
    }
}

async fn template(
    stores: &Stores,
    id: &str,
    version: i64,
) -> Result<crate::dal::VisualTemplateVersion, ReportError> {
    templates::get_version(&stores.db, id, version)
        .await?
        .filter(|template| template.status == "published")
        .ok_or_else(|| invalid("invalid_template: choose a published template version"))
}

fn validate_binding(
    tpl: &crate::dal::VisualTemplateVersion,
    fields: &[FieldInfo],
    input: &CreateUserRenderJobInput,
) -> Result<(), ReportError> {
    for (name, names) in &input.mapping {
        let slot = tpl
            .slots
            .iter()
            .find(|slot| slot.slot_name == *name)
            .ok_or_else(|| invalid("invalid_mapping: unknown template slot"))?;
        let mut seen = std::collections::BTreeSet::new();
        for name in names {
            let field = fields
                .iter()
                .find(|field| field.name == *name)
                .ok_or_else(|| invalid("invalid_mapping: unknown source field"))?;
            if !seen.insert(name)
                || (!slot.accepted_types.is_empty()
                    && !slot.accepted_types.contains(&field.field_type))
            {
                return Err(invalid(
                    "invalid_mapping: duplicate or incompatible source field",
                ));
            }
        }
    }
    if !input.config.is_null() && !input.config.is_object() {
        return Err(invalid("invalid_config: options must be an object"));
    }
    for (name, value) in input.config.as_object().into_iter().flatten() {
        let option = tpl
            .options
            .iter()
            .find(|option| option.option_name == *name)
            .ok_or_else(|| invalid("invalid_config: unknown template option"))?;
        let valid = match option.value_type.as_str() {
            "bool" => value.is_boolean(),
            "int" => value.as_i64().is_some(),
            "float" => value.as_f64().is_some_and(f64::is_finite),
            "text" | "enum" => value.is_string(),
            _ => false,
        };
        let text = value
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| value.to_string());
        if !valid
            || text.len() > 2048
            || (!option.allowed_values.is_empty() && !option.allowed_values.contains(&text))
        {
            return Err(invalid("invalid_config: unsupported template option value"));
        }
    }
    Ok(())
}

pub async fn create(
    stores: &Stores,
    datasets: &DatasetService,
    scope: &ViewerScope,
    input: CreateUserRenderJobInput,
) -> Result<UserRenderJobResponse, ReportError> {
    let owner = owner(scope)?;
    input.source.validate()?;
    let ttl = input.ttl_seconds.unwrap_or(MAX_USER_TTL_SECONDS);
    if !(1..=MAX_USER_TTL_SECONDS).contains(&ttl) {
        return Err(invalid(
            "invalid_ttl: user render jobs expire within 1 to 900 seconds",
        ));
    }
    let source = input.source.clone();
    let page = super::reports::dataset_page(
        datasets,
        &source.project,
        &source.report,
        &source.dataset,
        &source.parsed_filters(),
        source.language(),
        0,
        DEFAULT_MAX_UPLOAD_RECORDS,
        scope,
    )
    .await?;
    if page.total_rows != page.rows.len() || page.rows.len() > DEFAULT_MAX_UPLOAD_RECORDS {
        return Err(invalid("source_too_large: the complete filtered dataset must fit 1000 rows; narrow its filters"));
    }
    let tpl = template(stores, &input.template_id, input.template_version).await?;
    validate_binding(&tpl, &page.descriptor.fields, &input)?;
    let fields = page.descriptor.fields.clone();
    let rows = page
        .rows
        .into_iter()
        .map(|row| {
            serde_json::to_value(row)
                .map_err(|_| ReportError::Internal("Source row could not be encoded".into()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut job = render_jobs::validated_job(
        stores,
        CreateRenderJobInput {
            template_id: input.template_id,
            template_version: input.template_version,
            mapping: input.mapping,
            config: input.config,
            rows,
            originating_scope: Some("certifications".into()),
            width: input.width,
            height: input.height,
            scale: input.scale,
            ttl_seconds: Some(ttl),
        },
    )
    .await?;
    // The PostgreSQL transaction lock also serializes separate engine processes.
    let _lock = render_job_lock::acquire(&stores.db, &owner).await?;
    let now = Utc::now().timestamp();
    let active = stores
        .docs
        .active_owned_render_expiries(&owner, now, MAX_ACTIVE_JOBS)
        .await?;
    if active.len() >= MAX_ACTIVE_JOBS {
        let retry_after_secs = active
            .iter()
            .copied()
            .min()
            .unwrap_or(now + MAX_USER_TTL_SECONDS)
            .saturating_sub(now)
            .max(1) as u64;
        return Err(ReportError::RenderJobLimit { retry_after_secs });
    }
    job.created_at = now;
    job.expires_at = now + ttl;
    let response = response(job, fields)?;
    let job = &response.job;
    let mut doc = serde_json::to_value(job)
        .map_err(|_| ReportError::Internal("Render job could not be encoded".into()))?;
    doc["_id"] = json!(format!(
        "render-user:{owner}:{:020}:{}",
        job.expires_at, job.job_id
    ));
    doc["type"] = json!("render_job");
    doc["owner_user_uuid"] = json!(owner);
    doc["source"] = serde_json::to_value(source)
        .map_err(|_| ReportError::Internal("Render source could not be encoded".into()))?;
    doc["source_snapshot_sha256"] = json!(snapshot_digest(&job.rows, &response.fields)?);
    stores.docs.put_render_job(&doc).await?;
    Ok(response)
}

async fn owned(
    stores: &Stores,
    scope: &ViewerScope,
    id: &str,
) -> Result<(RenderJob, RenderJobSource, String), ReportError> {
    let owner = owner(scope)?;
    if uuid::Uuid::parse_str(id).is_err() {
        return Err(missing());
    }
    let doc = stores.docs.get_render_job(id).await?.ok_or_else(missing)?;
    if doc["owner_user_uuid"].as_str() != Some(owner.as_str()) {
        return Err(missing());
    }
    let job: RenderJob = serde_json::from_value(doc.clone()).map_err(|_| missing())?;
    if job.expires_at <= Utc::now().timestamp() {
        return Err(missing());
    }
    let source = serde_json::from_value(doc["source"].clone()).map_err(|_| missing())?;
    Ok((
        job,
        source,
        doc["source_snapshot_sha256"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    ))
}

pub async fn get(
    stores: &Stores,
    datasets: &DatasetService,
    scope: &ViewerScope,
    id: &str,
) -> Result<UserRenderJobResponse, ReportError> {
    let (job, source, snapshot) = owned(stores, scope, id).await?;
    // Run the same authorization and filter logic. Never substitute live rows.
    let current = super::reports::dataset_page(
        datasets,
        &source.project,
        &source.report,
        &source.dataset,
        &source.parsed_filters(),
        source.language(),
        0,
        DEFAULT_MAX_UPLOAD_RECORDS,
        scope,
    )
    .await?;
    let rows = current
        .rows
        .into_iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ReportError::Internal("Source rows could not be encoded".into()))?;
    let current_digest =
        snapshot_digest(&rows, &current.descriptor.fields).map_err(|error| match error {
            ReportError::BadRequest(_) => ReportError::RenderSourceChanged,
            other => other,
        })?;
    if current.total_rows != rows.len() || current_digest != snapshot {
        return Err(ReportError::RenderSourceChanged);
    }
    template(stores, &job.template_id, job.template_version).await?;
    response(job, current.descriptor.fields)
}

pub async fn delete(
    stores: &Stores,
    scope: &ViewerScope,
    id: &str,
    confirmed: bool,
) -> Result<DeleteRenderJobOutcome, ReportError> {
    owned(stores, scope, id).await?;
    if !confirmed {
        return Err(ReportError::Conflict(
            "save_confirmation_required: pass confirmed=true after durable FSM save".into(),
        ));
    }
    if !stores
        .docs
        .delete_owned_render_job(id, &owner(scope)?)
        .await?
    {
        return Err(missing());
    }
    Ok(DeleteRenderJobOutcome {
        deleted: true,
        job_id: id.to_owned(),
    })
}

/// Order does not grant access. Compare complete row multisets, preserving duplicates.
fn snapshot_digest(rows: &[Value], fields: &[FieldInfo]) -> Result<String, ReportError> {
    let mut rows = rows
        .iter()
        .map(serde_json::to_string)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ReportError::Internal("Source snapshot could not be encoded".into()))?;
    let mut fields = fields
        .iter()
        .map(serde_json::to_string)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| ReportError::Internal("Source fields could not be encoded".into()))?;
    if rows.iter().map(String::len).sum::<usize>() > super::owner::DEFAULT_MAX_UPLOAD_BYTES
        || fields.iter().map(String::len).sum::<usize>() > super::owner::DEFAULT_MAX_UPLOAD_BYTES
    {
        return Err(invalid(
            "source_too_large: source rows or field metadata exceed the render limit",
        ));
    }
    rows.sort();
    fields.sort();
    let bytes = serde_json::to_vec(&(rows, fields))
        .map_err(|_| ReportError::Internal("Source snapshot could not be encoded".into()))?;
    Ok(hex::encode(Sha256::digest(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_comparison_ignores_order_but_preserves_duplicate_rows() {
        let a = json!({"x":1});
        let b = json!({"x":2});
        assert_eq!(
            snapshot_digest(&[a.clone(), b.clone()], &[]).unwrap(),
            snapshot_digest(&[b.clone(), a.clone()], &[]).unwrap()
        );
        assert_ne!(
            snapshot_digest(&[a.clone(), b.clone()], &[]).unwrap(),
            snapshot_digest(&[a.clone(), a, b], &[]).unwrap()
        );
    }
}
