//! Server-to-server client of wilson_borba_api for aggregate skills and certifications.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::error::ReportError;
use crate::dal::http_retry::{get_json_bounded, DEFAULT_HTTP_ATTEMPTS};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WilsonSkillGroup {
    #[serde(default)]
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WilsonCertification {
    #[serde(default)]
    pub issuer: Option<String>,
    #[serde(default)]
    pub group_key: Option<String>,
    #[serde(default = "default_visible")]
    pub is_visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WilsonExperience {
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub company: Option<String>,
    #[serde(default, alias = "start_date", rename = "startDate")]
    pub start_date: Option<String>,
    #[serde(default, alias = "end_date", rename = "endDate")]
    pub end_date: Option<String>,
}

fn default_visible() -> bool {
    true
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WilsonAggregateInputs {
    pub skill_groups: Vec<WilsonSkillGroup>,
    pub certifications: Vec<WilsonCertification>,
    pub experiences: Vec<WilsonExperience>,
}

#[async_trait]
pub trait WilsonSource: Send + Sync {
    async fn aggregate_inputs(&self) -> Result<WilsonAggregateInputs, ReportError>;
}

pub struct HttpWilson {
    client: reqwest::Client,
    base_url: String,
}

impl HttpWilson {
    pub fn new(base_url: &str, timeout: Duration) -> Result<Self, ReportError> {
        Ok(Self {
            client: reqwest::Client::builder()
                .timeout(timeout)
                .build()
                .map_err(|e| ReportError::Internal(format!("Wilson client: {e}")))?,
            base_url: base_url.trim_end_matches('/').to_string(),
        })
    }
}

pub fn normalize_skills_response(body: &Value) -> Result<Vec<WilsonSkillGroup>, ReportError> {
    let items = body.get("data").and_then(Value::as_array).ok_or_else(|| {
        ReportError::Unavailable("wilson_borba_api /skills response missing data array".into())
    })?;
    items
        .iter()
        .map(|entry| {
            let group_items = entry
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    ReportError::Unavailable(
                        "wilson_borba_api /skills item missing items array".into(),
                    )
                })?
                .iter()
                .map(|val| {
                    val.as_str().map(str::to_string).ok_or_else(|| {
                        ReportError::Unavailable(
                            "wilson_borba_api /skills contains non-string item".into(),
                        )
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(WilsonSkillGroup { items: group_items })
        })
        .collect()
}

pub fn normalize_certifications_response(
    body: &Value,
) -> Result<Vec<WilsonCertification>, ReportError> {
    let items = body.get("data").and_then(Value::as_array).ok_or_else(|| {
        ReportError::Unavailable(
            "wilson_borba_api /certifications response missing data array".into(),
        )
    })?;
    items
        .iter()
        .map(|entry| {
            let obj = entry.as_object().ok_or_else(|| {
                ReportError::Unavailable(
                    "wilson_borba_api /certifications item must be an object".into(),
                )
            })?;
            let is_visible = match obj.get("is_visible") {
                None => true,
                Some(Value::Bool(v)) => *v,
                Some(_) => {
                    return Err(ReportError::Unavailable(
                        "wilson_borba_api /certifications invalid is_visible".into(),
                    ))
                }
            };
            let issuer = obj
                .get("issuer")
                .and_then(Value::as_str)
                .map(str::to_string);
            let group_key = obj
                .get("group_key")
                .and_then(Value::as_str)
                .map(str::to_string);
            Ok(WilsonCertification {
                issuer,
                group_key,
                is_visible,
            })
        })
        .collect()
}

pub fn normalize_experiences_response(body: &Value) -> Result<Vec<WilsonExperience>, ReportError> {
    let items = body.get("data").and_then(Value::as_array).ok_or_else(|| {
        ReportError::Unavailable("wilson_borba_api /experiences response missing data array".into())
    })?;
    items
        .iter()
        .map(|entry| {
            let obj = entry.as_object().ok_or_else(|| {
                ReportError::Unavailable(
                    "wilson_borba_api /experiences item must be an object".into(),
                )
            })?;
            let text_field = |names: &[&str]| {
                names
                    .iter()
                    .find_map(|name| obj.get(*name).and_then(Value::as_str))
                    .map(str::to_string)
            };
            Ok(WilsonExperience {
                role: text_field(&["role"]),
                company: text_field(&["company"]),
                start_date: text_field(&["startDate", "start_date"]),
                end_date: text_field(&["endDate", "end_date"]),
            })
        })
        .collect()
}

#[async_trait]
impl WilsonSource for HttpWilson {
    async fn aggregate_inputs(&self) -> Result<WilsonAggregateInputs, ReportError> {
        let skills_url = format!("{}/skills?lang=en", self.base_url);
        let certs_url = format!(
            "{}/certifications?lang=en&include_hidden=false",
            self.base_url
        );
        let experiences_url = format!("{}/experiences?lang=en", self.base_url);
        let (skills_res, certs_res, exp_res) = tokio::join!(
            get_json_bounded(
                &self.client,
                &skills_url,
                "wilson_borba_api",
                DEFAULT_HTTP_ATTEMPTS
            ),
            get_json_bounded(
                &self.client,
                &certs_url,
                "wilson_borba_api",
                DEFAULT_HTTP_ATTEMPTS
            ),
            get_json_bounded(
                &self.client,
                &experiences_url,
                "wilson_borba_api experiences",
                DEFAULT_HTTP_ATTEMPTS
            ),
        );
        let skill_groups = normalize_skills_response(&skills_res?)?;
        let certifications = normalize_certifications_response(&certs_res?)?;
        let experiences = match exp_res {
            Ok(body) => normalize_experiences_response(&body)?,
            Err(ReportError::Unavailable(msg)) if msg.contains("404") => Vec::new(),
            Err(err) => {
                tracing::warn!("Optional wilson_borba_api /experiences fetch failed: {}", err);
                Vec::new()
            }
        };
        Ok(WilsonAggregateInputs {
            skill_groups,
            certifications,
            experiences,
        })
    }
}

/// Test double. `None` simulates an unreachable or failing wilson_borba_api.
#[derive(Default)]
pub struct StaticWilson {
    pub inputs: Mutex<Option<WilsonAggregateInputs>>,
    pub calls: AtomicUsize,
}

#[async_trait]
impl WilsonSource for StaticWilson {
    async fn aggregate_inputs(&self) -> Result<WilsonAggregateInputs, ReportError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.inputs
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| ReportError::Unavailable("wilson_borba_api: timeout (test)".into()))
    }
}
