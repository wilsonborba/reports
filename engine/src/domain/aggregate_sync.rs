//! Coherent Domain + Wilson -> Reports `aggregate_snapshot` v1 collector, writer,
//! scheduler integration, concurrency lock, and honest freshness diagnostics.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use chrono::{DateTime, Datelike, Utc};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::sync::{watch, Mutex};
use utoipa::ToSchema;

use crate::core::config::Settings;
use crate::core::error::ReportError;
use crate::dal::domain_api::DomainAggregateInputs;
use crate::dal::wilson_api::{WilsonAggregateInputs, WilsonSource};
use crate::dal::{catalog, schemas, LockState};
use crate::domain::datasets::DatasetService;
use crate::domain::ingest::{self, IngestRecord, IngestRequest, MAX_BATCH};

pub const AGGREGATE_SCHEMA: &str = "aggregate_snapshot";
pub const AGGREGATE_SCHEMA_VERSION: i64 = 1;
const SAFE_JSON_INTEGER_MAX: i64 = (1i64 << 53) - 1;
const LOCK_TTL_SECS: u64 = 120;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct AggregateRow {
    pub metric: String,
    pub group_key: String,
    pub key: String,
    pub availability: String,
    pub value: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub denominator: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct AggregateSourceCounts {
    pub domain_projects: usize,
    pub domain_language_rows: usize,
    pub wilson_skill_groups: usize,
    pub wilson_visible_certifications: usize,
    pub emitted_rows: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AggregateSyncStatus {
    pub enabled: bool,
    pub project: Option<String>,
    pub interval_minutes: u64,
    pub running: bool,
    pub last_attempt_at: Option<String>,
    pub last_success_at: Option<String>,
    pub source_observed_at: Option<String>,
    pub last_status: String,
    pub last_snapshot_id: Option<String>,
    pub last_snapshot_order: Option<i64>,
    pub last_lineage_digest: Option<String>,
    pub last_source_counts: Option<AggregateSourceCounts>,
    pub last_error: Option<String>,
    pub stale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum AggregateSyncResult {
    Published {
        snapshot_id: String,
        snapshot_order: i64,
        lineage_digest: String,
        records_written: usize,
        counts: AggregateSourceCounts,
    },
    Unchanged {
        snapshot_id: Option<String>,
        snapshot_order: Option<i64>,
        lineage_digest: String,
        counts: AggregateSourceCounts,
    },
    SkippedBusy {
        reason: String,
    },
}

#[derive(Debug, Clone)]
struct SyncStatusRecord {
    enabled: bool,
    project: Option<String>,
    interval_minutes: u64,
    running: bool,
    last_attempt_at: Option<String>,
    last_success_at: Option<DateTime<Utc>>,
    source_observed_at: Option<String>,
    last_status: String,
    last_snapshot_id: Option<String>,
    last_snapshot_order: Option<i64>,
    last_lineage_digest: Option<String>,
    last_source_counts: Option<AggregateSourceCounts>,
    last_error: Option<String>,
}

impl SyncStatusRecord {
    fn from_settings(settings: &Settings) -> Self {
        let project = if settings.aggregate_sync_project.trim().is_empty() {
            None
        } else {
            Some(settings.aggregate_sync_project.trim().to_string())
        };
        Self {
            enabled: settings.aggregate_sync_enabled,
            project,
            interval_minutes: settings.aggregate_sync_interval_minutes.max(1),
            running: false,
            last_attempt_at: None,
            last_success_at: None,
            source_observed_at: None,
            last_status: "never_run".to_string(),
            last_snapshot_id: None,
            last_snapshot_order: None,
            last_lineage_digest: None,
            last_source_counts: None,
            last_error: None,
        }
    }

    fn snapshot(&self, now: DateTime<Utc>) -> AggregateSyncStatus {
        let stale = match self.last_success_at {
            None => true,
            Some(last_ok) => {
                self.last_status == "failed"
                    || now.signed_duration_since(last_ok).num_seconds()
                        > (self.interval_minutes as i64).saturating_mul(60)
            }
        };
        AggregateSyncStatus {
            enabled: self.enabled,
            project: self.project.clone(),
            interval_minutes: self.interval_minutes,
            running: self.running,
            last_attempt_at: self.last_attempt_at.clone(),
            last_success_at: self.last_success_at.map(|ts| ts.to_rfc3339()),
            source_observed_at: self.source_observed_at.clone(),
            last_status: self.last_status.clone(),
            last_snapshot_id: self.last_snapshot_id.clone(),
            last_snapshot_order: self.last_snapshot_order,
            last_lineage_digest: self.last_lineage_digest.clone(),
            last_source_counts: self.last_source_counts.clone(),
            last_error: self.last_error.clone(),
            stale,
        }
    }
}

fn push_map_metric(
    rows: &mut Vec<AggregateRow>,
    metric: &str,
    map: &BTreeMap<String, i64>,
) -> Result<(), ReportError> {
    let mut seen_keys = BTreeSet::new();
    for (raw_key, value) in map {
        let key = raw_key.trim();
        if key.is_empty() {
            return Err(ReportError::BadRequest(format!(
                "aggregate metric {metric} contains an empty category key"
            )));
        }
        if !seen_keys.insert(key.to_string()) {
            return Err(ReportError::BadRequest(format!(
                "aggregate metric {metric} contains colliding normalized key '{key}'"
            )));
        }
        if *value < 0 {
            return Err(ReportError::BadRequest(format!(
                "aggregate metric {metric} has negative count for {key}"
            )));
        }
        rows.push(AggregateRow {
            metric: metric.to_string(),
            group_key: String::new(),
            key: key.to_string(),
            availability: "available".to_string(),
            value: *value,
            denominator: None,
        });
    }
    Ok(())
}

fn checked_map_sum(metric: &str, map: &BTreeMap<String, i64>) -> Result<i64, ReportError> {
    let mut total = 0i64;
    for value in map.values() {
        total = total.checked_add(*value).ok_or_else(|| {
            ReportError::BadRequest(format!("aggregate metric {metric} count overflow"))
        })?;
    }
    Ok(total)
}

fn parse_year_month(raw: Option<&str>) -> Option<(i32, i32)> {
    let clean = raw?.trim().to_ascii_lowercase();
    if clean.is_empty() {
        return None;
    }
    if clean.contains('-') {
        let iso_parts: Vec<&str> = clean.split('-').collect();
        if iso_parts.len() >= 2 {
            if let (Ok(year), Ok(month)) =
                (iso_parts[0].parse::<i32>(), iso_parts[1].parse::<i32>())
            {
                if (1..=12).contains(&month) {
                    return Some((year, month));
                }
            }
        }
    }
    let parts: Vec<&str> = clean.split_whitespace().collect();
    if parts.len() >= 2 {
        let prefix: String = parts[0].chars().take(3).collect();
        let month = match prefix.as_str() {
            "jan" => Some(1),
            "feb" | "fev" => Some(2),
            "mar" => Some(3),
            "apr" | "abr" => Some(4),
            "may" | "mai" => Some(5),
            "jun" => Some(6),
            "jul" => Some(7),
            "aug" | "ago" => Some(8),
            "sep" | "set" => Some(9),
            "oct" | "out" => Some(10),
            "nov" => Some(11),
            "dec" | "dez" => Some(12),
            _ => None,
        }?;
        let year: i32 = parts[1].parse().ok()?;
        Some((year, month))
    } else if parts.len() == 1 {
        let year: i32 = parts[0].parse().ok()?;
        Some((year, 1))
    } else {
        None
    }
}

fn compute_role_months(
    start_raw: Option<&str>,
    end_raw: Option<&str>,
    reference_year: i32,
    reference_month: i32,
) -> i64 {
    let Some((start_year, start_month)) = parse_year_month(start_raw) else {
        return 0;
    };
    let (end_year, end_month) =
        parse_year_month(end_raw).unwrap_or((reference_year, reference_month));
    let months = (end_year - start_year) * 12 + (end_month - start_month) + 1;
    i64::from(months.max(1))
}

/// Validates and deterministically assembles Domain + Wilson inputs into `aggregate_snapshot` v1 rows.
pub fn build_aggregate_snapshot_rows(
    domain: &DomainAggregateInputs,
    wilson: &WilsonAggregateInputs,
) -> Result<(Vec<AggregateRow>, AggregateSourceCounts), ReportError> {
    let mut rows = Vec::new();
    push_map_metric(&mut rows, "projects_by_status", &domain.projects_by_status)?;
    push_map_metric(
        &mut rows,
        "categories_distribution",
        &domain.categories_distribution,
    )?;
    push_map_metric(
        &mut rows,
        "languages_distribution",
        &domain.languages_distribution,
    )?;

    let mut seen_slugs = BTreeSet::new();
    let mut domain_language_rows = 0usize;
    for proj in &domain.project_languages {
        let slug = proj.slug.trim();
        if slug.is_empty() || !seen_slugs.insert(slug.to_string()) {
            return Err(ReportError::BadRequest(format!(
                "duplicate or empty Domain project slug '{}' in language breakdown",
                proj.slug
            )));
        }
        match proj.status.as_str() {
            "unavailable" => {
                if proj.total_bytes.is_some()
                    || !proj.items.is_empty()
                    || proj.observed_at.is_some()
                {
                    return Err(ReportError::BadRequest(format!(
                        "unavailable language snapshot for '{slug}' must not carry bytes, denominator, or observed_at"
                    )));
                }
                rows.push(AggregateRow {
                    metric: "project_language_bytes".to_string(),
                    group_key: slug.to_string(),
                    key: String::new(),
                    availability: "unavailable".to_string(),
                    value: 0,
                    denominator: None,
                });
                domain_language_rows += 1;
            }
            "empty" => {
                if proj.total_bytes != Some(0) {
                    return Err(ReportError::BadRequest(format!(
                        "empty language snapshot for '{slug}' requires denominator=0"
                    )));
                }
                let mut seen_langs = BTreeSet::new();
                for item in &proj.items {
                    let lang = item.language.trim();
                    if lang.is_empty() || !seen_langs.insert(lang.to_string()) {
                        return Err(ReportError::BadRequest(format!(
                            "duplicate or empty language '{}' in '{slug}'",
                            item.language
                        )));
                    }
                    if item.bytes != 0 {
                        return Err(ReportError::BadRequest(format!(
                            "empty language snapshot for '{slug}' cannot have non-zero bytes for '{lang}'"
                        )));
                    }
                }
                rows.push(AggregateRow {
                    metric: "project_language_bytes".to_string(),
                    group_key: slug.to_string(),
                    key: String::new(),
                    availability: "empty".to_string(),
                    value: 0,
                    denominator: Some(0),
                });
                domain_language_rows += 1;
            }
            "available" => {
                let total_bytes = proj.total_bytes.filter(|b| *b > 0).ok_or_else(|| {
                    ReportError::BadRequest(format!(
                        "available language snapshot for '{slug}' requires positive denominator"
                    ))
                })?;
                if proj.items.is_empty() {
                    return Err(ReportError::BadRequest(format!(
                        "available language snapshot for '{slug}' cannot have empty language rows"
                    )));
                }
                let mut seen_langs = BTreeSet::new();
                let mut sum_bytes = 0i64;
                for item in &proj.items {
                    let lang = item.language.trim();
                    if lang.is_empty() || !seen_langs.insert(lang.to_string()) {
                        return Err(ReportError::BadRequest(format!(
                            "duplicate or empty language '{}' in '{slug}'",
                            item.language
                        )));
                    }
                    if item.bytes < 0 {
                        return Err(ReportError::BadRequest(format!(
                            "negative byte count in '{slug}' for '{lang}'"
                        )));
                    }
                    sum_bytes = sum_bytes.checked_add(item.bytes).ok_or_else(|| {
                        ReportError::BadRequest(format!("byte overflow in '{slug}'"))
                    })?;
                    rows.push(AggregateRow {
                        metric: "project_language_bytes".to_string(),
                        group_key: slug.to_string(),
                        key: lang.to_string(),
                        availability: "available".to_string(),
                        value: item.bytes,
                        denominator: Some(total_bytes),
                    });
                    domain_language_rows += 1;
                }
                if sum_bytes != total_bytes {
                    return Err(ReportError::BadRequest(format!(
                        "language byte sum ({sum_bytes}) does not equal denominator ({total_bytes}) for '{slug}'"
                    )));
                }
            }
            other => {
                return Err(ReportError::BadRequest(format!(
                    "unsupported language snapshot status '{other}' for '{slug}'"
                )))
            }
        }
    }

    // Wilson skills: Unicode C+F case-folded grouping preserving first display casing, matching wilson_borba_api.
    let mut skills: BTreeMap<String, (String, i64)> = BTreeMap::new();
    for group in &wilson.skill_groups {
        for raw_name in &group.items {
            let trimmed = raw_name.trim();
            if trimmed.is_empty() {
                continue;
            }
            let folded = super::unicode_casefold::casefold(trimmed);
            let entry = skills
                .entry(folded)
                .or_insert_with(|| (trimmed.to_string(), 0));
            entry.1 += 1;
        }
    }
    let mut skill_counts: BTreeMap<String, i64> = BTreeMap::new();
    for (_folded, (label, count)) in skills {
        skill_counts.insert(label, count);
    }
    push_map_metric(&mut rows, "skill_frequency", &skill_counts)?;

    // Wilson visible certifications only: hidden records are excluded cleanly.
    let mut issuers: BTreeMap<String, i64> = BTreeMap::new();
    let mut cert_types: BTreeMap<String, i64> = BTreeMap::new();
    let mut visible_certs = 0usize;
    for cert in wilson.certifications.iter().filter(|c| c.is_visible) {
        visible_certs += 1;
        let issuer = cert
            .issuer
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Other")
            .to_string();
        *issuers.entry(issuer).or_insert(0) += 1;

        let ctype = cert
            .group_key
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("others")
            .to_string();
        *cert_types.entry(ctype).or_insert(0) += 1;
    }
    push_map_metric(&mut rows, "issuer_counts", &issuers)?;
    push_map_metric(&mut rows, "certification_type_counts", &cert_types)?;

    // Wilson role durations from experiences (inclusive month count).
    let today = Utc::now().date_naive();
    let mut role_totals: BTreeMap<String, i64> = BTreeMap::new();
    for exp in &wilson.experiences {
        let role = exp.role.as_deref().map(str::trim).unwrap_or("");
        let company = exp.company.as_deref().map(str::trim).unwrap_or("");
        let label = match (role.is_empty(), company.is_empty()) {
            (false, false) => format!("{role} \u{00b7} {company}"),
            (false, true) => role.to_string(),
            (true, false) => company.to_string(),
            (true, true) => continue,
        };
        let months = compute_role_months(
            exp.start_date.as_deref(),
            exp.end_date.as_deref(),
            today.year(),
            today.month() as i32,
        );
        if months > 0 {
            *role_totals.entry(label).or_insert(0) += months;
        }
    }
    push_map_metric(&mut rows, "role_durations", &role_totals)?;

    // Domain homepage catalog snapshot and 28-day daily commits series.
    let mut seen_catalog_keys = BTreeSet::new();
    for entry in &domain.catalog_snapshot_rows {
        let key = entry.key.trim();
        if key.is_empty() || !seen_catalog_keys.insert(key.to_string()) || entry.value < 0 {
            continue;
        }
        rows.push(AggregateRow {
            metric: "homepage_catalog_snapshot".to_string(),
            group_key: String::new(),
            key: key.to_string(),
            availability: entry.availability.clone(),
            value: entry.value,
            denominator: None,
        });
    }
    let mut seen_commit_days = BTreeSet::new();
    for entry in &domain.homepage_commits_daily {
        let key = entry.key.trim();
        if key.is_empty() || !seen_commit_days.insert(key.to_string()) || entry.value < 0 {
            continue;
        }
        rows.push(AggregateRow {
            metric: "homepage_commits_daily".to_string(),
            group_key: String::new(),
            key: key.to_string(),
            availability: entry.availability.clone(),
            value: entry.value,
            denominator: None,
        });
    }

    // Enforce exact producer coverage and count consistency before publishing any records.
    if domain.project_languages.len() != domain.project_count {
        return Err(ReportError::BadRequest(format!(
            "domain language coverage mismatch: {} language snapshots for {} projects",
            domain.project_languages.len(),
            domain.project_count
        )));
    }
    let expected_projects = i64::try_from(domain.project_count)
        .map_err(|_| ReportError::BadRequest("domain project count out of range".into()))?;
    let status_sum = checked_map_sum("projects_by_status", &domain.projects_by_status)?;
    if status_sum != expected_projects {
        return Err(ReportError::BadRequest(format!(
            "domain projects_by_status sum ({status_sum}) differs from project_count ({expected_projects})"
        )));
    }
    let language_sum = checked_map_sum("languages_distribution", &domain.languages_distribution)?;
    if language_sum != expected_projects {
        return Err(ReportError::BadRequest(format!(
            "domain languages_distribution sum ({language_sum}) differs from project_count ({expected_projects})"
        )));
    }

    rows.sort();
    let counts = AggregateSourceCounts {
        domain_projects: domain.project_count,
        domain_language_rows,
        wilson_skill_groups: wilson.skill_groups.len(),
        wilson_visible_certifications: visible_certs,
        emitted_rows: rows.len(),
    };
    Ok((rows, counts))
}

pub fn snapshot_content_digest(rows: &[AggregateRow]) -> String {
    let mut sorted = rows.to_vec();
    sorted.sort();
    let bytes = serde_json::to_vec(&sorted).unwrap_or_default();
    hex::encode(Sha256::digest(bytes))
}

fn natural_record_key(snapshot_id: &str, metric: &str, group_key: &str, key: &str) -> String {
    let raw = format!("{metric}\u{1f}{group_key}\u{1f}{key}");
    let digest = hex::encode(Sha256::digest(raw.as_bytes()));
    format!("v1:{snapshot_id}:{digest}")
}

fn to_ingest_record(
    snapshot_id: &str,
    snapshot_order: i64,
    event_time: &str,
    row: &AggregateRow,
) -> IngestRecord {
    let mut payload = json!({
        "snapshot_id": snapshot_id,
        "snapshot_order": snapshot_order,
        "snapshot_complete": false,
        "availability": row.availability,
        "metric": row.metric,
        "group_key": row.group_key,
        "key": row.key,
        "value": row.value,
    });
    if let Some(den) = row.denominator {
        payload["denominator"] = json!(den);
    }
    IngestRecord {
        idempotency_key: Some(natural_record_key(
            snapshot_id,
            &row.metric,
            &row.group_key,
            &row.key,
        )),
        event_time: Some(event_time.to_string()),
        payload,
    }
}

fn completion_marker(snapshot_id: &str, snapshot_order: i64, event_time: &str) -> IngestRecord {
    IngestRecord {
        idempotency_key: Some(format!("v1:{snapshot_id}:complete")),
        event_time: Some(event_time.to_string()),
        payload: json!({
            "snapshot_id": snapshot_id,
            "snapshot_order": snapshot_order,
            "snapshot_complete": true,
            "availability": "complete",
            "metric": "snapshot",
            "group_key": "",
            "key": "",
            "value": 0,
        }),
    }
}

fn find_latest_completed_digest(
    records: &[crate::dal::RecordDoc],
) -> Option<(i64, String, String)> {
    let (order, snapshot_id) = records
        .iter()
        .filter(|doc| {
            doc.payload
                .get("snapshot_complete")
                .and_then(Value::as_bool)
                == Some(true)
        })
        .filter_map(|doc| {
            let order = doc.payload.get("snapshot_order")?.as_i64()?;
            let id = doc.payload.get("snapshot_id")?.as_str()?.to_string();
            Some((order, id))
        })
        .max()?;

    let latest_rows: Vec<AggregateRow> = records
        .iter()
        .filter(|doc| {
            doc.payload
                .get("snapshot_complete")
                .and_then(Value::as_bool)
                == Some(false)
                && doc.payload.get("snapshot_order").and_then(Value::as_i64) == Some(order)
                && doc.payload.get("snapshot_id").and_then(Value::as_str)
                    == Some(snapshot_id.as_str())
        })
        .filter_map(|doc| {
            Some(AggregateRow {
                metric: doc.payload.get("metric")?.as_str()?.to_string(),
                group_key: doc.payload.get("group_key")?.as_str()?.to_string(),
                key: doc.payload.get("key")?.as_str()?.to_string(),
                availability: doc.payload.get("availability")?.as_str()?.to_string(),
                value: doc.payload.get("value")?.as_i64()?,
                denominator: doc.payload.get("denominator").and_then(Value::as_i64),
            })
        })
        .collect();
    let digest = snapshot_content_digest(&latest_rows);
    Some((order, snapshot_id, digest))
}

fn redact_sensitive(msg: &str) -> String {
    let lower = msg.to_lowercase();
    if lower.contains("://")
        || lower.contains("password")
        || lower.contains("secret")
        || lower.contains("token")
        || lower.contains("authorization")
        || lower.contains("api_key")
        || lower.contains("bearer ")
        || msg.contains('@')
    {
        "redacted_detail".to_string()
    } else {
        msg.chars().take(160).collect()
    }
}

pub(crate) fn sanitize_error(err: &ReportError) -> String {
    match err {
        ReportError::Unavailable(msg) => format!("source_unavailable: {}", redact_sensitive(msg)),
        ReportError::Database(_) => "database_error".to_string(),
        ReportError::NotFound(msg) => format!("not_found: {}", redact_sensitive(msg)),
        ReportError::BadRequest(msg) => format!("invalid_input: {}", redact_sensitive(msg)),
        ReportError::Validation { message, .. } => {
            format!("schema_validation: {}", redact_sensitive(message))
        }
        ReportError::Conflict(msg) => format!("conflict: {}", redact_sensitive(msg)),
        ReportError::Unauthorized => "unauthorized".to_string(),
        ReportError::Forbidden(_) => "forbidden".to_string(),
        ReportError::Internal(_) => "internal_error".to_string(),
        ReportError::RenderJobLimit { .. } => "render_job_limit".to_string(),
        ReportError::RenderSourceChanged => "source_changed".to_string(),
    }
}

struct AbortOnDrop(Option<tokio::task::JoinHandle<()>>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            handle.abort();
        }
    }
}

struct SyncRunGuard<'a> {
    service: &'a AggregateSyncService,
    project: String,
    settled: bool,
}

impl<'a> SyncRunGuard<'a> {
    fn new(service: &'a AggregateSyncService, project: &str) -> Self {
        Self {
            service,
            project: project.to_string(),
            settled: false,
        }
    }

    fn mark_settled(&mut self) {
        self.settled = true;
    }
}

impl Drop for SyncRunGuard<'_> {
    fn drop(&mut self) {
        if !self.settled {
            let mut map = self.service.project_statuses.write().unwrap();
            let entry = map.entry(self.project.clone()).or_insert_with(|| {
                SyncStatusRecord::initial_for_project(
                    self.service.enabled,
                    Some(self.project.clone()),
                    self.service.interval_minutes,
                )
            });
            entry.running = false;
            if entry.last_status == "running" {
                entry.last_status = "failed".to_string();
                entry.last_error =
                    Some("cancelled: aggregate sync interrupted before settlement".into());
            }
            *self.service.status.write().unwrap() = entry.clone();
        }
    }
}

impl SyncStatusRecord {
    fn initial_for_project(enabled: bool, project: Option<String>, interval_minutes: u64) -> Self {
        Self {
            enabled,
            project,
            interval_minutes: interval_minutes.max(1),
            running: false,
            last_attempt_at: None,
            last_success_at: None,
            source_observed_at: None,
            last_status: "never_run".to_string(),
            last_snapshot_id: None,
            last_snapshot_order: None,
            last_lineage_digest: None,
            last_source_counts: None,
            last_error: None,
        }
    }
}

fn shutdown_requested(shutdown: Option<&watch::Receiver<bool>>) -> bool {
    match shutdown {
        Some(rx) => *rx.borrow() || rx.has_changed().is_err(),
        None => false,
    }
}

async fn wait_shutdown(shutdown: Option<&mut watch::Receiver<bool>>) {
    match shutdown {
        Some(rx) => {
            if *rx.borrow() {
                return;
            }
            let _ = rx.changed().await;
        }
        None => std::future::pending::<()>().await,
    }
}

pub struct AggregateSyncService {
    datasets: Arc<DatasetService>,
    wilson: Arc<dyn WilsonSource>,
    enabled: bool,
    interval_minutes: u64,
    max_scan_rows: usize,
    run_timeout: Duration,
    lock_ttl_secs: u64,
    run_mutex: Mutex<()>,
    project_statuses: RwLock<BTreeMap<String, SyncStatusRecord>>,
    status: RwLock<SyncStatusRecord>,
}

impl AggregateSyncService {
    pub fn new(
        datasets: Arc<DatasetService>,
        wilson: Arc<dyn WilsonSource>,
        settings: &Settings,
    ) -> Self {
        Self {
            datasets,
            wilson,
            enabled: settings.aggregate_sync_enabled,
            interval_minutes: settings.aggregate_sync_interval_minutes.max(1),
            max_scan_rows: settings.max_scan_rows,
            run_timeout: Duration::from_secs(settings.aggregate_sync_run_timeout_secs.max(1)),
            lock_ttl_secs: LOCK_TTL_SECS,
            run_mutex: Mutex::new(()),
            project_statuses: RwLock::new(BTreeMap::new()),
            status: RwLock::new(SyncStatusRecord::from_settings(settings)),
        }
    }

    /// Test helper for verifying lease loss/expiry fencing with short distributed lock TTLs.
    pub fn with_lock_ttl_secs(mut self, lock_ttl_secs: u64) -> Self {
        self.lock_ttl_secs = lock_ttl_secs.max(1);
        self
    }

    /// Global engine sync status (for super-admin operations telemetry).
    pub fn status(&self) -> AggregateSyncStatus {
        self.status.read().unwrap().snapshot(Utc::now())
    }

    /// Strictly isolated status for a single project (never leaks another project's history).
    pub fn status_for_project(&self, project: &str) -> AggregateSyncStatus {
        let project = project.trim();
        let now = Utc::now();
        self.project_statuses
            .read()
            .unwrap()
            .get(project)
            .map(|st| st.snapshot(now))
            .unwrap_or_else(|| {
                SyncStatusRecord::initial_for_project(
                    self.enabled,
                    Some(project.to_string()),
                    self.interval_minutes,
                )
                .snapshot(now)
            })
    }

    fn update_project_status<F>(&self, project: &str, f: F)
    where
        F: FnOnce(&mut SyncStatusRecord),
    {
        let snapshot = {
            let mut map = self.project_statuses.write().unwrap();
            let entry = map.entry(project.to_string()).or_insert_with(|| {
                SyncStatusRecord::initial_for_project(
                    self.enabled,
                    Some(project.to_string()),
                    self.interval_minutes,
                )
            });
            f(entry);
            entry.clone()
        };
        *self.status.write().unwrap() = snapshot;
    }

    async fn ensure_lock_owned(&self, lock_key: &str, lock_token: &str) -> Result<(), ReportError> {
        match self
            .datasets
            .stores()
            .cache
            .renew_lock(lock_key, lock_token, self.lock_ttl_secs)
            .await
        {
            LockState::Acquired => Ok(()),
            LockState::Busy => Err(ReportError::Conflict(
                "aggregate sync lock ownership transferred to another worker".into(),
            )),
            LockState::Unavailable => Err(ReportError::Unavailable(
                "aggregate sync distributed lock unavailable or expired before completion".into(),
            )),
        }
    }

    /// Runs one serialized, distributed-locked Domain+Wilson aggregate snapshot cycle.
    pub async fn sync_project(&self, project: &str) -> Result<AggregateSyncResult, ReportError> {
        self.sync_project_internal(project, None).await
    }

    /// Runs one cycle while observing scheduler shutdown notifications cooperatively.
    pub async fn sync_project_until(
        &self,
        project: &str,
        shutdown: &mut watch::Receiver<bool>,
    ) -> Result<AggregateSyncResult, ReportError> {
        self.sync_project_internal(project, Some(shutdown)).await
    }

    async fn sync_project_internal(
        &self,
        project: &str,
        shutdown: Option<&mut watch::Receiver<bool>>,
    ) -> Result<AggregateSyncResult, ReportError> {
        let project = project.trim();
        if project.is_empty() {
            return Err(ReportError::BadRequest(
                "aggregate sync project slug cannot be empty".into(),
            ));
        }
        if shutdown_requested(shutdown.as_deref()) {
            let err = ReportError::Unavailable("aggregate sync cancelled during shutdown".into());
            self.update_project_status(project, |st| {
                st.running = false;
                st.last_attempt_at = Some(Utc::now().to_rfc3339());
                st.last_status = "failed".to_string();
                st.last_error = Some(sanitize_error(&err));
            });
            return Err(err);
        }

        let _in_process_guard = self.run_mutex.lock().await;
        let lock_key = format!("aggregate_sync:{project}");
        let lock_token = uuid::Uuid::new_v4().to_string();
        match self
            .datasets
            .stores()
            .cache
            .try_lock(&lock_key, &lock_token, self.lock_ttl_secs)
            .await
        {
            LockState::Acquired => {}
            LockState::Busy => {
                self.update_project_status(project, |st| {
                    st.running = false;
                    st.last_attempt_at = Some(Utc::now().to_rfc3339());
                    st.last_status = "skipped_busy".to_string();
                });
                return Ok(AggregateSyncResult::SkippedBusy {
                    reason: "another aggregate sync worker holds the lock".to_string(),
                });
            }
            LockState::Unavailable => {
                let err =
                    ReportError::Unavailable("distributed aggregate sync lock unavailable".into());
                self.update_project_status(project, |st| {
                    st.running = false;
                    st.last_attempt_at = Some(Utc::now().to_rfc3339());
                    st.last_status = "failed".to_string();
                    st.last_error = Some(sanitize_error(&err));
                });
                return Err(err);
            }
        }

        let attempt_time = Utc::now().to_rfc3339();
        self.update_project_status(project, |st| {
            st.running = true;
            st.last_attempt_at = Some(attempt_time);
            st.last_status = "running".to_string();
        });
        let mut run_guard = SyncRunGuard::new(self, project);

        let renew_every = Duration::from_secs((self.lock_ttl_secs / 3).max(1));
        let cache = self.datasets.stores().cache.clone();
        let renew_key = lock_key.clone();
        let renew_tok = lock_token.clone();
        let renew_ttl = self.lock_ttl_secs;
        let _renew_task = AbortOnDrop(Some(tokio::spawn(async move {
            let mut interval = tokio::time::interval(renew_every);
            interval.tick().await;
            loop {
                interval.tick().await;
                if cache.renew_lock(&renew_key, &renew_tok, renew_ttl).await != LockState::Acquired
                {
                    break;
                }
            }
        })));

        let run_deadline = self.run_timeout;
        let run_res = tokio::select! {
            biased;
            _ = wait_shutdown(shutdown) => {
                Err(ReportError::Unavailable("aggregate sync cancelled during shutdown".into()))
            }
            timed = tokio::time::timeout(run_deadline, self.run_locked(project, &lock_key, &lock_token)) => {
                match timed {
                    Ok(inner) => inner,
                    Err(_) => Err(ReportError::Unavailable(format!(
                        "aggregate sync cycle exceeded {}s deadline",
                        run_deadline.as_secs()
                    ))),
                }
            }
        };
        drop(_renew_task);

        let _ = tokio::time::timeout(
            Duration::from_secs(2),
            self.datasets.stores().cache.unlock(&lock_key, &lock_token),
        )
        .await;

        let now = Utc::now();
        self.update_project_status(project, |st| {
            st.running = false;
            match &run_res {
                Ok((
                    AggregateSyncResult::Published {
                        snapshot_id,
                        snapshot_order,
                        lineage_digest,
                        counts,
                        ..
                    },
                    source_observed_at,
                )) => {
                    st.last_success_at = Some(now);
                    st.source_observed_at = source_observed_at.clone();
                    st.last_status = "succeeded".to_string();
                    st.last_snapshot_id = Some(snapshot_id.clone());
                    st.last_snapshot_order = Some(*snapshot_order);
                    st.last_lineage_digest = Some(lineage_digest.clone());
                    st.last_source_counts = Some(counts.clone());
                    st.last_error = None;
                }
                Ok((
                    AggregateSyncResult::Unchanged {
                        snapshot_id,
                        snapshot_order,
                        lineage_digest,
                        counts,
                    },
                    source_observed_at,
                )) => {
                    st.last_success_at = Some(now);
                    st.source_observed_at = source_observed_at.clone();
                    st.last_status = "unchanged".to_string();
                    if snapshot_id.is_some() {
                        st.last_snapshot_id = snapshot_id.clone();
                    }
                    if snapshot_order.is_some() {
                        st.last_snapshot_order = *snapshot_order;
                    }
                    st.last_lineage_digest = Some(lineage_digest.clone());
                    st.last_source_counts = Some(counts.clone());
                    st.last_error = None;
                }
                Ok((AggregateSyncResult::SkippedBusy { .. }, _)) => {
                    st.last_status = "skipped_busy".to_string();
                }
                Err(err) => {
                    st.last_status = "failed".to_string();
                    st.last_error = Some(sanitize_error(err));
                }
            }
        });
        run_guard.mark_settled();
        run_res.map(|(res, _)| res)
    }

    async fn run_locked(
        &self,
        project: &str,
        lock_key: &str,
        lock_token: &str,
    ) -> Result<(AggregateSyncResult, Option<String>), ReportError> {
        self.ensure_lock_owned(lock_key, lock_token).await?;

        // Preflight target project and published schema v1 before fetching external sources.
        let db = &self.datasets.stores().db;
        catalog::active_project(db, project).await?;
        let schema = schemas::get(db, project, AGGREGATE_SCHEMA, AGGREGATE_SCHEMA_VERSION)
            .await?
            .ok_or_else(|| {
                ReportError::not_found(format!(
                    "schema {project}:{AGGREGATE_SCHEMA} v{AGGREGATE_SCHEMA_VERSION}"
                ))
            })?;
        if schema.status != "published" {
            return Err(ReportError::Conflict(format!(
                "schema {project}:{AGGREGATE_SCHEMA} v{AGGREGATE_SCHEMA_VERSION} is {}, expected published",
                schema.status
            )));
        }

        // Gather both upstream producers concurrently and validate all records before any write.
        let (domain_res, wilson_res) = tokio::join!(
            self.datasets.stores().domain.aggregate_inputs(),
            self.wilson.aggregate_inputs(),
        );
        let domain_inputs = domain_res?;
        let wilson_inputs = wilson_res?;
        let source_observed_at = domain_inputs.source_observed_at.clone();
        let (rows, counts) = build_aggregate_snapshot_rows(&domain_inputs, &wilson_inputs)?;
        let digest = snapshot_content_digest(&rows);

        self.ensure_lock_owned(lock_key, lock_token).await?;
        let existing = self
            .datasets
            .stores()
            .docs
            .load_records(project, AGGREGATE_SCHEMA, self.max_scan_rows)
            .await?;
        let latest = find_latest_completed_digest(&existing);
        if let Some((order, id, existing_digest)) = &latest {
            if existing_digest == &digest {
                return Ok((
                    AggregateSyncResult::Unchanged {
                        snapshot_id: Some(id.clone()),
                        snapshot_order: Some(*order),
                        lineage_digest: digest,
                        counts,
                    },
                    source_observed_at,
                ));
            }
        }

        let now = Utc::now();
        let event_time = now.to_rfc3339();
        let micros = now.timestamp_micros().clamp(1, SAFE_JSON_INTEGER_MAX);
        let next_order = latest
            .as_ref()
            .map_or(micros, |(prev_order, _, _)| micros.max(prev_order + 1));
        if next_order > SAFE_JSON_INTEGER_MAX {
            return Err(ReportError::Internal(
                "aggregate snapshot order exceeded safe integer range".into(),
            ));
        }
        let snapshot_id = format!("agg-{next_order}-{}", &digest[..12]);

        let data_records: Vec<IngestRecord> = rows
            .iter()
            .map(|r| to_ingest_record(&snapshot_id, next_order, &event_time, r))
            .collect();

        let mut created_total = 0usize;
        for chunk in data_records.chunks(MAX_BATCH) {
            self.ensure_lock_owned(lock_key, lock_token).await?;
            let outcome = ingest::ingest(
                &self.datasets,
                project,
                AGGREGATE_SCHEMA,
                IngestRequest {
                    project: Some(project.to_string()),
                    schema_name: Some(AGGREGATE_SCHEMA.to_string()),
                    schema_version: AGGREGATE_SCHEMA_VERSION,
                    records: chunk.to_vec(),
                },
                None,
            )
            .await?;
            created_total += outcome.outcome.created;
        }

        // Fence lock ownership again strictly before publishing completion marker.
        self.ensure_lock_owned(lock_key, lock_token).await?;
        let marker_outcome = ingest::ingest(
            &self.datasets,
            project,
            AGGREGATE_SCHEMA,
            IngestRequest {
                project: Some(project.to_string()),
                schema_name: Some(AGGREGATE_SCHEMA.to_string()),
                schema_version: AGGREGATE_SCHEMA_VERSION,
                records: vec![completion_marker(&snapshot_id, next_order, &event_time)],
            },
            None,
        )
        .await?;
        created_total += marker_outcome.outcome.created;

        if let Err(err) = crate::domain::reports::showcase(
            &self.datasets,
            project,
            "technical-aggregates",
            "en",
            None,
        )
        .await
        {
            tracing::debug!(
                project,
                "technical-aggregates post-sync cache warm skipped: {}",
                err
            );
        }

        Ok((
            AggregateSyncResult::Published {
                snapshot_id,
                snapshot_order: next_order,
                lineage_digest: digest,
                records_written: created_total,
                counts,
            },
            source_observed_at,
        ))
    }
}

/// Spawns the bounded periodic Domain+Wilson snapshot loop when enabled in Settings.
pub fn spawn_scheduler(
    sync: Arc<AggregateSyncService>,
    project: String,
    interval_minutes: u64,
    mut shutdown: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    let interval_secs = interval_minutes.max(1).saturating_mul(60);
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(interval_secs));
        loop {
            tokio::select! {
                biased;
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        tracing::info!(project = %project, "aggregate sync scheduler stopping gracefully");
                        break;
                    }
                }
                _ = ticker.tick() => {
                    if *shutdown.borrow() {
                        break;
                    }
                    match sync.sync_project_until(&project, &mut shutdown).await {
                        Ok(res) => tracing::info!(project = %project, result = ?res, "aggregate sync tick finished"),
                        Err(err) => tracing::warn!(project = %project, error = %sanitize_error(&err), "aggregate sync tick failed; preserving last good snapshot"),
                    }
                    if *shutdown.borrow() {
                        break;
                    }
                }
            }
        }
    })
}
