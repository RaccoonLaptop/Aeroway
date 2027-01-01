use crate::error::{AerowayError, Result};
use serde::{Deserialize, Serialize};

/// Манифест обновления Aeroway (`update.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    #[serde(rename = "installerUrl")]
    pub installer_url: String,
}

impl UpdateManifest {
    pub fn parse(text: &str) -> Result<Self> {
        let text = text.trim_start_matches('\u{feff}').trim();
        let manifest: Self = serde_json::from_str(text)?;
        if manifest.version.trim().is_empty() {
            return Err(AerowayError::msg("в update.json нет версии"));
        }
        if manifest.installer_url.trim().is_empty() {
            return Err(AerowayError::msg("в update.json нет installerUrl"));
        }
        Ok(manifest)
    }
}

/// Сравнивает версии вида 1.2.3. Возвращает Ordering текущей относительно доступной.
pub fn compare_versions(current: &str, available: &str) -> std::cmp::Ordering {
    parse_parts(current).cmp(&parse_parts(available))
}

pub fn is_newer(available: &str, current: &str) -> bool {
    compare_versions(available, current) == std::cmp::Ordering::Greater
}

fn parse_parts(version: &str) -> Vec<u64> {
    version
        .trim()
        .trim_start_matches('v')
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .map(|p| p.parse::<u64>().unwrap_or(0))
        .collect()
}

pub const DEFAULT_MANIFEST_URL: &str =
    "https://raw.githubusercontent.com/RaccoonLaptop/Aeroway/main/update.json";

pub async fn fetch_manifest(url: &str) -> Result<UpdateManifest> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("Aeroway/3.0")
        .build()?;
    let text = client.get(url).send().await?.error_for_status()?.text().await?;
    UpdateManifest::parse(&text)
}
