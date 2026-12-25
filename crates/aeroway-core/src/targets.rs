use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Цель проверки стратегии.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TestTarget {
    pub key: String,
    pub group: String,
    pub url: Option<String>,
    pub ping_host: Option<String>,
}

impl TestTarget {
    pub fn ping_only(&self) -> bool {
        self.url.is_none() && self.ping_host.is_some()
    }
}

pub fn default_targets() -> Vec<TestTarget> {
    vec![
        https("Discord", "DiscordMain", "https://discord.com"),
        https("Discord", "DiscordGateway", "https://gateway.discord.gg"),
        https("Discord", "DiscordCDN", "https://cdn.discordapp.com"),
        https("Discord", "DiscordUpdates", "https://updates.discord.com"),
        https("YouTube", "YouTubeWeb", "https://www.youtube.com"),
        https("YouTube", "YouTubeShort", "https://youtu.be"),
        https("YouTube", "YouTubeImage", "https://i.ytimg.com"),
        https("YouTube", "YouTubeVideoRedirect", "https://redirector.googlevideo.com"),
        https("Google", "GoogleMain", "https://www.google.com"),
        https("Google", "GoogleGstatic", "https://www.gstatic.com"),
        https("Cloudflare", "CloudflareWeb", "https://www.cloudflare.com"),
        https("Cloudflare", "CloudflareCDN", "https://cdnjs.cloudflare.com"),
        ping("DNS", "CloudflareDNS1111", "1.1.1.1"),
        ping("DNS", "CloudflareDNS1001", "1.0.0.1"),
        ping("DNS", "GoogleDNS8888", "8.8.8.8"),
        ping("DNS", "GoogleDNS8844", "8.8.4.4"),
    ]
}

pub fn quick_targets() -> Vec<TestTarget> {
    vec![
        https("Discord", "DiscordMain", "https://discord.com"),
        https("YouTube", "YouTubeWeb", "https://www.youtube.com"),
        https("Cloudflare", "CloudflareWeb", "https://www.cloudflare.com"),
        ping("DNS", "CloudflareDNS", "1.1.1.1"),
    ]
}

pub fn load_targets(path: &Path) -> Vec<TestTarget> {
    let Ok(text) = fs::read_to_string(path) else {
        return default_targets();
    };
    let parsed = parse_targets(&text);
    if parsed.is_empty() {
        default_targets()
    } else {
        parsed
    }
}

pub fn parse_targets(text: &str) -> Vec<TestTarget> {
    let mut group = "Прочее".to_string();
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(title) = line.strip_prefix("###") {
            group = title.trim().to_string();
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_string();
        let value = value.trim().trim_matches('"').to_string();
        if let Some(host) = value.strip_prefix("PING:") {
            out.push(TestTarget {
                key,
                group: group.clone(),
                url: None,
                ping_host: Some(host.trim().to_string()),
            });
        } else if value.starts_with("http://") || value.starts_with("https://") {
            let ping_host = url::Url::parse(&value)
                .ok()
                .and_then(|u| u.host_str().map(|h| h.to_string()));
            out.push(TestTarget {
                key,
                group: group.clone(),
                url: Some(value),
                ping_host,
            });
        }
    }
    out
}

fn https(group: &str, key: &str, url: &str) -> TestTarget {
    let ping_host = url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()));
    TestTarget {
        key: key.into(),
        group: group.into(),
        url: Some(url.into()),
        ping_host,
    }
}

fn ping(group: &str, key: &str, host: &str) -> TestTarget {
    TestTarget {
        key: key.into(),
        group: group.into(),
        url: None,
        ping_host: Some(host.into()),
    }
}
