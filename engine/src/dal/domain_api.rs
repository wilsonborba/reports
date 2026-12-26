//! Server-to-server client of domain_api (project descriptions, links and images).
//! Reports uses Domain data for presentation only, never as report metrics.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use async_trait::async_trait;
use futures_util::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;

use crate::core::error::ReportError;
use crate::dal::http_retry::{get_json_bounded, DEFAULT_HTTP_ATTEMPTS};

/// One domain_api project, normalized to the fields that Reports shows.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
pub struct DomainProject {
    pub id: String,
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub tagline: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    /// Production website, or the repository when the project has no domain.
    #[serde(default)]
    pub main_link: Option<String>,
    /// `https://github.com/<owner>/<repo>` when known.
    #[serde(default)]
    pub repository_url: Option<String>,
    /// Public cover image through the gateway.
    #[serde(default)]
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
pub struct DomainLink {
    pub link_type: String,
    pub url: String,
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
pub struct DomainCategory {
    pub category: String,
    pub item: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
pub struct DomainStatistic {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
pub struct DomainCollaborator {
    pub name: String,
    #[serde(default)]
    pub github_username: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
}

/// Extra project details from `GET /projects/{slug}` (slow: domain_api reads GitHub data).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, ToSchema)]
pub struct DomainProjectDetail {
    pub links: Vec<DomainLink>,
    pub categories: Vec<DomainCategory>,
    pub statistics: Vec<DomainStatistic>,
    pub collaborators: Vec<DomainCollaborator>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DomainLanguageBytes {
    pub language: String,
    pub bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DomainProjectLanguageSnapshot {
    pub slug: String,
    pub status: String,
    pub total_bytes: Option<i64>,
    pub items: Vec<DomainLanguageBytes>,
    #[serde(default)]
    pub observed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DomainCatalogSnapshotRow {
    pub key: String,
    pub value: i64,
    pub availability: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DomainDailyCommitRow {
    pub key: String,
    pub value: i64,
    pub availability: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DomainAggregateInputs {
    pub projects_by_status: BTreeMap<String, i64>,
    pub categories_distribution: BTreeMap<String, i64>,
    pub languages_distribution: BTreeMap<String, i64>,
    pub project_languages: Vec<DomainProjectLanguageSnapshot>,
    pub project_count: usize,
    #[serde(default)]
    pub catalog_snapshot_rows: Vec<DomainCatalogSnapshotRow>,
    #[serde(default)]
    pub homepage_commits_daily: Vec<DomainDailyCommitRow>,
    #[serde(default)]
    pub source_observed_at: Option<String>,
}

#[async_trait]
pub trait DomainSource: Send + Sync {
    /// Every Domain project (one request).
    async fn list_projects(&self) -> Result<Vec<DomainProject>, ReportError>;
    /// Links, categories, statistics and collaborators of one project.
    async fn project_detail(&self, slug: &str) -> Result<DomainProjectDetail, ReportError>;
    /// Full paginated project + landing + per-project language distribution inputs for aggregate snapshots.
    async fn aggregate_inputs(&self) -> Result<DomainAggregateInputs, ReportError>;
}

/// Normalizes `MyResponse.data` of `GET /projects/{slug}`. Malformed entries are skipped.
pub fn normalize_detail(data: &Value) -> DomainProjectDetail {
    fn list<T: serde::de::DeserializeOwned>(v: &Value, key: &str) -> Vec<T> {
        v.get(key)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| serde_json::from_value(x.clone()).ok())
                    .collect()
            })
            .unwrap_or_default()
    }
    DomainProjectDetail {
        links: list(data, "links"),
        categories: list(data, "categories"),
        statistics: list(data, "statistics"),
        collaborators: list(data, "collaborators"),
        created_at: text(data, "created_at"),
        updated_at: text(data, "updated_at"),
    }
}

pub struct HttpDomain {
    client: reqwest::Client,
    /// The detail route is slow (GitHub data), so it gets a longer timeout.
    detail_client: reqwest::Client,
    base_url: String,
    public_base: String,
}

impl HttpDomain {
    /// `base_url`: domain_api itself (for example http://localhost:8104).
    /// `public_base`: its gateway URL, used for browser image links.
    pub fn new(base_url: &str, public_base: &str, timeout: Duration) -> Result<Self, ReportError> {
        Ok(Self {
            client: reqwest::Client::builder()
                .timeout(timeout)
                .build()
                .map_err(|e| ReportError::Internal(format!("Domain client: {e}")))?,
            detail_client: reqwest::Client::builder()
                .timeout(Duration::from_secs(30))
                .build()
                .map_err(|e| ReportError::Internal(format!("Domain client: {e}")))?,
            base_url: base_url.trim_end_matches('/').to_string(),
            public_base: public_base.trim_end_matches('/').to_string(),
        })
    }
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Normalizes one item of `GET /projects` (`MyResponse.data.items[]`).
pub fn normalize(item: &Value, public_base: &str) -> Option<DomainProject> {
    let id = text(item, "id")?;
    let slug = text(item, "slug")?;
    let repository_url = text(item, "github_repo").map(|r| {
        if r.starts_with("https://") {
            r
        } else {
            format!("https://github.com/{}", r.trim_start_matches('/'))
        }
    });
    Some(DomainProject {
        name: text(item, "name").unwrap_or_else(|| slug.clone()),
        tagline: text(item, "tagline"),
        description: text(item, "description"),
        status: text(item, "status"),
        main_link: text(item, "main_link"),
        cover_url: text(item, "image_url").map(|_| format!("{public_base}/projects/{slug}/cover")),
        repository_url,
        id,
        slug,
    })
}

const PROJECT_PAGE_LIMIT: usize = 100;
const MAX_PROJECT_PAGES: usize = 200;
const DETAIL_CONCURRENCY: usize = 4;

fn parse_count_map(data: &Value, key: &str) -> Result<BTreeMap<String, i64>, ReportError> {
    let obj = data.get(key).and_then(Value::as_object).ok_or_else(|| {
        ReportError::Unavailable(format!("domain_api /landing missing object {key}"))
    })?;
    let mut out = BTreeMap::new();
    for (k, v) in obj {
        let count = v.as_i64().filter(|n| *n >= 0).ok_or_else(|| {
            ReportError::Unavailable(format!("domain_api /landing invalid count for {key}.{k}"))
        })?;
        out.insert(k.clone(), count);
    }
    Ok(out)
}

fn parse_observed_at(slug: &str, dist: &Value) -> Result<Option<String>, ReportError> {
    match dist.get("observed_at") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(ReportError::Unavailable(format!(
                    "domain_api project {slug} returned blank language observed_at"
                )));
            }
            let parsed = chrono::DateTime::parse_from_rfc3339(trimmed).map_err(|_| {
                ReportError::Unavailable(format!(
                    "domain_api project {slug} returned invalid language observed_at"
                ))
            })?;
            Ok(Some(parsed.with_timezone(&chrono::Utc).to_rfc3339()))
        }
        Some(_) => Err(ReportError::Unavailable(format!(
            "domain_api project {slug} returned non-string language observed_at"
        ))),
    }
}

fn require_items_array<'a>(slug: &str, dist: &'a Value) -> Result<&'a Vec<Value>, ReportError> {
    dist.get("items").and_then(Value::as_array).ok_or_else(|| {
        ReportError::Unavailable(format!(
            "domain_api project {slug} missing language_distribution.items array"
        ))
    })
}

fn parse_language_items(
    slug: &str,
    raw_items: &[Value],
    require_zero_bytes: bool,
) -> Result<(Vec<DomainLanguageBytes>, i64), ReportError> {
    let mut items = Vec::with_capacity(raw_items.len());
    let mut seen = BTreeSet::new();
    let mut sum: i64 = 0;
    for entry in raw_items {
        if !entry.is_object() {
            return Err(ReportError::Unavailable(format!(
                "domain_api project {slug} language item must be an object"
            )));
        }
        let language = text(entry, "language").ok_or_else(|| {
            ReportError::Unavailable(format!("domain_api project {slug} has empty language name"))
        })?;
        if !seen.insert(language.clone()) {
            return Err(ReportError::Unavailable(format!(
                "domain_api project {slug} has duplicate language '{language}'"
            )));
        }
        let bytes = entry
            .get("bytes")
            .and_then(Value::as_i64)
            .filter(|n| *n >= 0)
            .ok_or_else(|| {
                ReportError::Unavailable(format!(
                    "domain_api project {slug} has invalid bytes for {language}"
                ))
            })?;
        if require_zero_bytes && bytes != 0 {
            return Err(ReportError::Unavailable(format!(
                "domain_api project {slug} empty language snapshot has non-zero bytes for {language}"
            )));
        }
        sum = sum.checked_add(bytes).ok_or_else(|| {
            ReportError::Unavailable(format!("domain_api project {slug} byte sum overflow"))
        })?;
        items.push(DomainLanguageBytes { language, bytes });
    }
    Ok((items, sum))
}

pub fn normalize_language_distribution(
    slug: &str,
    data: &Value,
) -> Result<DomainProjectLanguageSnapshot, ReportError> {
    let dist = data
        .get("typed_statistics")
        .and_then(|ts| ts.get("language_distribution"))
        .and_then(|v| v.as_object().map(|_| v))
        .ok_or_else(|| {
            ReportError::Unavailable(format!(
                "domain_api project {slug} missing typed_statistics.language_distribution"
            ))
        })?;
    let status = dist
        .get("status")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            ReportError::Unavailable(format!(
                "domain_api project {slug} missing language_distribution.status"
            ))
        })?
        .to_string();
    let observed_at = parse_observed_at(slug, dist)?;
    let raw_items = require_items_array(slug, dist)?;

    match status.as_str() {
        "unavailable" => {
            if !matches!(dist.get("total_bytes"), Some(Value::Null)) {
                return Err(ReportError::Unavailable(format!(
                    "domain_api project {slug} unavailable language snapshot requires null total_bytes"
                )));
            }
            if !raw_items.is_empty() {
                return Err(ReportError::Unavailable(format!(
                    "domain_api project {slug} unavailable language snapshot must have empty items"
                )));
            }
            if observed_at.is_some() {
                return Err(ReportError::Unavailable(format!(
                    "domain_api project {slug} unavailable language snapshot cannot carry observed_at"
                )));
            }
            Ok(DomainProjectLanguageSnapshot {
                slug: slug.to_string(),
                status,
                total_bytes: None,
                items: Vec::new(),
                observed_at: None,
            })
        }
        "empty" => {
            let total = dist.get("total_bytes").and_then(Value::as_i64).ok_or_else(|| {
                ReportError::Unavailable(format!(
                    "domain_api project {slug} empty language snapshot requires integer total_bytes=0"
                ))
            })?;
            if total != 0 {
                return Err(ReportError::Unavailable(format!(
                    "domain_api project {slug} empty language snapshot requires total_bytes=0"
                )));
            }
            let (items, _) = parse_language_items(slug, raw_items, true)?;
            Ok(DomainProjectLanguageSnapshot {
                slug: slug.to_string(),
                status,
                total_bytes: Some(0),
                items,
                observed_at,
            })
        }
        "available" => {
            let total_bytes = dist
                .get("total_bytes")
                .and_then(Value::as_i64)
                .filter(|n| *n > 0)
                .ok_or_else(|| {
                    ReportError::Unavailable(format!(
                        "domain_api project {slug} available language snapshot missing positive total_bytes"
                    ))
                })?;
            let (items, sum) = parse_language_items(slug, raw_items, false)?;
            if items.is_empty() || sum != total_bytes {
                return Err(ReportError::Unavailable(format!(
                    "domain_api project {slug} language bytes sum ({sum}) differs from total_bytes ({total_bytes})"
                )));
            }
            Ok(DomainProjectLanguageSnapshot {
                slug: slug.to_string(),
                status,
                total_bytes: Some(total_bytes),
                items,
                observed_at,
            })
        }
        other => Err(ReportError::Unavailable(format!(
            "domain_api project {slug} returned unknown language status '{other}'"
        ))),
    }
}

fn require_usize_field(data: &Value, key: &str) -> Result<usize, ReportError> {
    let raw = data.get(key).and_then(Value::as_u64).ok_or_else(|| {
        ReportError::Unavailable(format!(
            "domain_api /projects missing integer field '{key}'"
        ))
    })?;
    usize::try_from(raw)
        .map_err(|_| ReportError::Unavailable(format!("domain_api /projects '{key}' out of range")))
}

impl HttpDomain {
    /// Collects all unique project slugs across bounded pagination with strict completeness proof.
    pub async fn collect_paginated_slugs(
        &self,
        page_limit: usize,
        max_pages: usize,
    ) -> Result<Vec<String>, ReportError> {
        let mut seen_ids = BTreeSet::new();
        let mut seen_slugs = BTreeSet::new();
        let mut slugs = Vec::new();
        let mut expected_total: Option<usize> = None;
        let mut completed = false;

        for page in 1..=max_pages {
            let url = format!("{}/projects?page={page}&limit={page_limit}", self.base_url);
            let body = get_json_bounded(
                &self.client,
                &url,
                "domain_api projects",
                DEFAULT_HTTP_ATTEMPTS,
            )
            .await?;
            let data = body.get("data").filter(|v| v.is_object()).ok_or_else(|| {
                ReportError::Unavailable("domain_api /projects missing data object".into())
            })?;
            let resp_page = require_usize_field(data, "page")?;
            if resp_page != page {
                return Err(ReportError::Unavailable(format!(
                    "domain_api /projects returned page {resp_page}, expected {page}"
                )));
            }
            let resp_limit = require_usize_field(data, "limit")?;
            if resp_limit == 0 || resp_limit > PROJECT_PAGE_LIMIT {
                return Err(ReportError::Unavailable(format!(
                    "domain_api /projects returned invalid limit {resp_limit}"
                )));
            }
            let page_total = require_usize_field(data, "total")?;
            match expected_total {
                None => expected_total = Some(page_total),
                Some(prev) if prev != page_total => {
                    return Err(ReportError::Unavailable(format!(
                        "domain_api /projects total changed mid-pagination ({prev} -> {page_total})"
                    )));
                }
                Some(_) => {}
            }
            let items = data.get("items").and_then(Value::as_array).ok_or_else(|| {
                ReportError::Unavailable("domain_api /projects missing data.items array".into())
            })?;
            if page_total == 0 {
                if !items.is_empty() {
                    return Err(ReportError::Unavailable(
                        "domain_api /projects returned non-empty items while total=0".into(),
                    ));
                }
                completed = true;
                break;
            }
            if items.is_empty() {
                return Err(ReportError::Unavailable(format!(
                    "domain_api /projects returned premature empty page {page} ({} of {page_total})",
                    slugs.len()
                )));
            }
            for item in items {
                let p = normalize(item, &self.public_base).ok_or_else(|| {
                    ReportError::Unavailable("domain_api /projects item missing id or slug".into())
                })?;
                if !seen_ids.insert(p.id.clone()) || !seen_slugs.insert(p.slug.clone()) {
                    return Err(ReportError::Unavailable(format!(
                        "domain_api /projects returned duplicate project identity '{}/{}'",
                        p.id, p.slug
                    )));
                }
                slugs.push(p.slug);
            }
            if slugs.len() > page_total {
                return Err(ReportError::Unavailable(format!(
                    "domain_api /projects returned {} unique projects exceeding total {page_total}",
                    slugs.len()
                )));
            }
            if slugs.len() == page_total {
                completed = true;
                break;
            }
            if items.len() < resp_limit {
                return Err(ReportError::Unavailable(format!(
                    "domain_api /projects short page {page} left {} of {page_total} projects",
                    slugs.len()
                )));
            }
        }

        let total = expected_total.ok_or_else(|| {
            ReportError::Unavailable("domain_api /projects produced no pagination proof".into())
        })?;
        if !completed || slugs.len() != total {
            return Err(ReportError::Unavailable(format!(
                "domain_api paginated read incomplete or exceeded {max_pages}-page cap ({} of {total})",
                slugs.len()
            )));
        }
        Ok(slugs)
    }
}

fn latest_observed_at(snapshots: &[DomainProjectLanguageSnapshot]) -> Option<String> {
    snapshots
        .iter()
        .filter_map(|s| s.observed_at.as_deref())
        .filter_map(|raw| chrono::DateTime::parse_from_rfc3339(raw).ok())
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .max()
        .map(|dt| dt.to_rfc3339())
}

async fn fetch_optional_json(
    client: &reqwest::Client,
    url: &str,
    label: &str,
) -> Result<Option<Value>, ReportError> {
    match get_json_bounded(client, url, label, DEFAULT_HTTP_ATTEMPTS).await {
        Ok(value) => Ok(Some(value)),
        Err(ReportError::Unavailable(msg)) if msg.contains("404") => Ok(None),
        Err(err) => Err(err),
    }
}

fn parse_catalog_snapshot_rows(data: &Value) -> Vec<DomainCatalogSnapshotRow> {
    let mut out = Vec::new();
    if let Some(rows) = data.get("rows").and_then(Value::as_array) {
        for row in rows {
            if row.get("metric").and_then(Value::as_str) != Some("homepage_catalog_snapshot") {
                continue;
            }
            let Some(key) = text(row, "key") else {
                continue;
            };
            let Some(value) = row.get("value").and_then(Value::as_i64).filter(|n| *n >= 0) else {
                continue;
            };
            let availability = text(row, "availability").unwrap_or_else(|| "unavailable".into());
            out.push(DomainCatalogSnapshotRow {
                key,
                value,
                availability,
            });
        }
    }
    if out.is_empty() {
        if let Some(summary) = data.get("summary").and_then(Value::as_object) {
            for (field, label) in [
                ("repository_stars", "Repository stars"),
                ("open_issues", "Open issues"),
            ] {
                if let Some(entry) = summary.get(field).and_then(Value::as_object) {
                    let availability = entry
                        .get("availability")
                        .and_then(Value::as_str)
                        .unwrap_or("unavailable")
                        .to_string();
                    let value = entry
                        .get("value")
                        .and_then(Value::as_i64)
                        .filter(|n| *n >= 0)
                        .unwrap_or(0);
                    out.push(DomainCatalogSnapshotRow {
                        key: label.to_string(),
                        value,
                        availability,
                    });
                }
            }
        }
    }
    out
}

fn parse_homepage_commits_daily(data: &Value) -> Vec<DomainDailyCommitRow> {
    let Some(rows) = data.get("daily_commits").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(key) = text(row, "key") else {
            continue;
        };
        let Some(value) = row.get("value").and_then(Value::as_i64).filter(|n| *n >= 0) else {
            continue;
        };
        let availability = text(row, "availability").unwrap_or_else(|| "unavailable".into());
        out.push(DomainDailyCommitRow {
            key,
            value,
            availability,
        });
    }
    out
}

#[async_trait]
impl DomainSource for HttpDomain {
    async fn list_projects(&self) -> Result<Vec<DomainProject>, ReportError> {
        let url = format!("{}/projects?limit=100", self.base_url);
        let body =
            get_json_bounded(&self.client, &url, "domain_api", DEFAULT_HTTP_ATTEMPTS).await?;
        let items = body["data"]["items"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        Ok(items
            .iter()
            .filter_map(|i| normalize(i, &self.public_base))
            .collect())
    }

    async fn project_detail(&self, slug: &str) -> Result<DomainProjectDetail, ReportError> {
        let url = format!("{}/projects/{}", self.base_url, urlencoding::encode(slug));
        let body = get_json_bounded(
            &self.detail_client,
            &url,
            "domain_api detail",
            DEFAULT_HTTP_ATTEMPTS,
        )
        .await?;
        Ok(normalize_detail(&body["data"]))
    }

    async fn aggregate_inputs(&self) -> Result<DomainAggregateInputs, ReportError> {
        let landing_url = format!("{}/landing", self.base_url);
        let catalog_url = format!("{}/landing/catalog-snapshot", self.base_url);
        let commits_url = format!("{}/landing/commits-over-time", self.base_url);
        let (landing_res, catalog_res, commits_res) = tokio::join!(
            get_json_bounded(
                &self.client,
                &landing_url,
                "domain_api landing",
                DEFAULT_HTTP_ATTEMPTS,
            ),
            fetch_optional_json(&self.client, &catalog_url, "domain_api catalog-snapshot"),
            fetch_optional_json(&self.client, &commits_url, "domain_api commits-over-time"),
        );
        let landing_body = landing_res?;
        let landing_data = landing_body.get("data").unwrap_or(&Value::Null);
        let projects_by_status = parse_count_map(landing_data, "projects_by_status")?;
        let categories_distribution = parse_count_map(landing_data, "categories_distribution")?;
        let languages_distribution = parse_count_map(landing_data, "languages_distribution")?;

        let catalog_snapshot_rows = match catalog_res {
            Ok(Some(body)) => parse_catalog_snapshot_rows(body.get("data").unwrap_or(&Value::Null)),
            Ok(None) => Vec::new(),
            Err(err) => {
                tracing::warn!("Optional domain_api catalog-snapshot fetch failed: {}", err);
                Vec::new()
            }
        };
        let homepage_commits_daily = match commits_res {
            Ok(Some(body)) => {
                parse_homepage_commits_daily(body.get("data").unwrap_or(&Value::Null))
            }
            Ok(None) => Vec::new(),
            Err(err) => {
                tracing::warn!("Optional domain_api commits-over-time fetch failed: {}", err);
                Vec::new()
            }
        };

        let slugs = self
            .collect_paginated_slugs(PROJECT_PAGE_LIMIT, MAX_PROJECT_PAGES)
            .await?;

        let project_count = slugs.len();
        let detail_client = self.detail_client.clone();
        let base_url = self.base_url.clone();
        let mut project_languages: Vec<DomainProjectLanguageSnapshot> = stream::iter(slugs)
            .map(|slug| {
                let detail_client = detail_client.clone();
                let base_url = base_url.clone();
                async move {
                    let url = format!("{}/projects/{}", base_url, urlencoding::encode(&slug));
                    let body = get_json_bounded(
                        &detail_client,
                        &url,
                        "domain_api detail",
                        DEFAULT_HTTP_ATTEMPTS,
                    )
                    .await?;
                    normalize_language_distribution(&slug, &body["data"])
                }
            })
            .buffer_unordered(DETAIL_CONCURRENCY)
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?;
        project_languages.sort_by(|a, b| a.slug.cmp(&b.slug));
        let source_observed_at = latest_observed_at(&project_languages);

        Ok(DomainAggregateInputs {
            projects_by_status,
            categories_distribution,
            languages_distribution,
            project_count,
            project_languages,
            catalog_snapshot_rows,
            homepage_commits_daily,
            source_observed_at,
        })
    }
}

/// Test double. `None` behaves like an unreachable domain_api.
#[derive(Default)]
pub struct StaticDomain {
    pub projects: std::sync::Mutex<Option<Vec<DomainProject>>>,
    /// Details by Domain slug; a missing slug fails like a timeout.
    pub details: std::sync::Mutex<std::collections::HashMap<String, DomainProjectDetail>>,
    /// Aggregate inputs fixture; when `None`, simulates an unreachable/failing domain_api.
    pub aggregates: std::sync::Mutex<Option<DomainAggregateInputs>>,
    pub calls: std::sync::atomic::AtomicUsize,
    pub detail_calls: std::sync::atomic::AtomicUsize,
    pub aggregate_calls: std::sync::atomic::AtomicUsize,
}

#[async_trait]
impl DomainSource for StaticDomain {
    async fn list_projects(&self) -> Result<Vec<DomainProject>, ReportError> {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.projects
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| ReportError::Unavailable("domain_api: timeout (test)".into()))
    }

    async fn project_detail(&self, slug: &str) -> Result<DomainProjectDetail, ReportError> {
        self.detail_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.details
            .lock()
            .unwrap()
            .get(slug)
            .cloned()
            .ok_or_else(|| ReportError::Unavailable("domain_api detail: timeout (test)".into()))
    }

    async fn aggregate_inputs(&self) -> Result<DomainAggregateInputs, ReportError> {
        self.aggregate_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.aggregates
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| ReportError::Unavailable("domain_api aggregates: timeout (test)".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn normalizes_a_domain_list_item() {
        let item = json!({
            "id": "4ef82613-e51e-42fa-9f3e-93809fdff54b", "slug": "cortex", "name": "Cortex Web",
            "tagline": "Monochromatic Neural-Grid AI Assistant Interface", "description": "",
            "main_link": "https://cortex.asodya.com", "github_repo": "wilsonborba/cortex",
            "image_url": "c0600e27da65492bad1de3a421ce6a44", "status": "on development"
        });
        let p = normalize(&item, "https://api.asodya.com/apps/domain/v1").unwrap();
        assert_eq!(
            p.repository_url.as_deref(),
            Some("https://github.com/wilsonborba/cortex")
        );
        assert_eq!(
            p.cover_url.as_deref(),
            Some("https://api.asodya.com/apps/domain/v1/projects/cortex/cover")
        );
        assert_eq!(p.description, None, "empty text is absent");
        assert!(
            normalize(&json!({"slug": "x"}), "").is_none(),
            "an item needs an id"
        );
    }

    #[test]
    fn normalizes_a_domain_detail() {
        let data = json!({
            "links": [{"link_type": "GitHub Repository", "url": "https://github.com/wilsonborba/fsm", "icon": "github"}, {"bad": 1}],
            "categories": [{"category": "Media", "item": "S3 Storage"}],
            "statistics": [{"name": "Total Commits", "value": "26 commits"}],
            "collaborators": [{"name": "wilsonborba", "github_username": "wilsonborba", "role": "Contributor"}],
            "created_at": "2026-09-14T23:01:23+07:00"
        });
        let d = normalize_detail(&data);
        assert_eq!(d.links.len(), 1, "malformed entries are skipped");
        assert_eq!(d.statistics[0].value, "26 commits");
        assert_eq!(
            d.collaborators[0].github_username.as_deref(),
            Some("wilsonborba")
        );
    }

    #[test]
    fn language_state_fidelity_rejects_malformed_and_preserves_valid_zero_byte_empty() {
        let wrap = |ld: Value| json!({"typed_statistics": {"language_distribution": ld}});

        // Valid available with observed_at
        let avail = normalize_language_distribution(
            "p1",
            &wrap(json!({
                "status": "available",
                "total_bytes": 150,
                "observed_at": "2026-12-02T09:00:00Z",
                "items": [
                    {"language": "Rust", "bytes": 100, "share_percent": 66.7},
                    {"language": "Python", "bytes": 50, "share_percent": 33.3}
                ]
            })),
        )
        .unwrap();
        assert_eq!(avail.status, "available");
        assert_eq!(avail.total_bytes, Some(150));
        assert_eq!(
            avail.observed_at.as_deref(),
            Some("2026-12-02T09:00:00+00:00")
        );

        // Valid empty carrying zero-byte rows per LanguageByteDistribution.from_bytes
        let empty_zero = normalize_language_distribution(
            "p2",
            &wrap(json!({
                "status": "empty",
                "total_bytes": 0,
                "observed_at": "2026-12-02T09:05:00Z",
                "items": [{"language": "Rust", "bytes": 0, "share_percent": null}]
            })),
        )
        .unwrap();
        assert_eq!(empty_zero.status, "empty");
        assert_eq!(empty_zero.total_bytes, Some(0));
        assert_eq!(empty_zero.items.len(), 1);
        assert_eq!(empty_zero.items[0].bytes, 0);

        // Valid unavailable with explicit null total_bytes and empty items
        let unavail = normalize_language_distribution(
            "p3",
            &wrap(json!({
                "status": "unavailable",
                "total_bytes": null,
                "observed_at": null,
                "items": []
            })),
        )
        .unwrap();
        assert_eq!(unavail.status, "unavailable");
        assert_eq!(unavail.total_bytes, None);

        // Reject missing/invalid status or broken denominator or contradictory bytes
        for bad in [
            json!({"total_bytes": null, "items": []}),
            json!({"status": 123, "total_bytes": null, "items": []}),
            json!({"status": "bogus", "total_bytes": null, "items": []}),
            json!({"status": "unavailable", "total_bytes": 0, "items": []}),
            json!({"status": "unavailable", "items": []}),
            json!({"status": "unavailable", "total_bytes": null, "items": [{"language": "Rust", "bytes": 10}]}),
            json!({"status": "empty", "total_bytes": "broken", "items": []}),
            json!({"status": "empty", "items": []}),
            json!({"status": "empty", "total_bytes": 0, "items": [{"language": "Rust", "bytes": 10}]}),
            json!({"status": "available", "total_bytes": 10, "items": [{"language": "Rust", "bytes": 5}, {"language": "Rust", "bytes": 5}]}),
            json!({"status": "available", "total_bytes": 10, "items": [{"language": "Rust", "bytes": 9}]}),
            json!({"status": "available", "total_bytes": 10, "items": [{"language": "Rust", "bytes": 9223372036854775807i64}, {"language": "Go", "bytes": 1}]}),
        ] {
            assert!(
                normalize_language_distribution("bad", &wrap(bad.clone())).is_err(),
                "must reject malformed language_distribution: {bad}"
            );
        }
    }
}
