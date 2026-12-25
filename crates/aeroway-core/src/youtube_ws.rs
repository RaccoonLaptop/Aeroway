use crate::error::{AerowayError, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Режимы YouTube WS из Flowseal 2.0.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum YoutubeWsMode {
    Disabled,
    WsFake,
    #[default]
    WsDisorder,
    WsDisorder2,
}

impl YoutubeWsMode {
    pub const ALL: [Self; 4] = [Self::Disabled, Self::WsFake, Self::WsDisorder, Self::WsDisorder2];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::WsFake => "ws-fake",
            Self::WsDisorder => "ws-disorder",
            Self::WsDisorder2 => "ws-disorder2",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "disabled" => Self::Disabled,
            "ws-fake" => Self::WsFake,
            "ws-disorder2" => Self::WsDisorder2,
            _ => Self::WsDisorder,
        }
    }

    pub fn label_ru(self) -> &'static str {
        match self {
            Self::Disabled => "Выключен",
            Self::WsFake => "ws-fake",
            Self::WsDisorder => "ws-disorder",
            Self::WsDisorder2 => "ws-disorder2",
        }
    }
}

/// Глобальные опции и профиль GooglevideoWS для командной строки winws2.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct YoutubeWsExpansion {
    pub options: Vec<String>,
    pub profile: Vec<String>,
}

impl YoutubeWsExpansion {
    pub fn expand(mode: YoutubeWsMode, lua_dir: &Path) -> Self {
        if mode == YoutubeWsMode::Disabled {
            return Self::default();
        }

        let compensate = lua_dir.join("wssize-compensate.lua");
        let retry = lua_dir.join("wssize-retry.lua");
        let mut options = vec![
            "--wf-tcp-empty=1".into(),
            "--ipcache-hostname=1".into(),
            format!("--lua-init=@{}", compensate.display()),
            format!("--lua-init=@{}", retry.display()),
        ];
        if mode == YoutubeWsMode::WsFake {
            options.push("--blob=gz:0x00000000".into());
        }

        let actions: &[&str] = match mode {
            YoutubeWsMode::WsFake => &[
                "--lua-desync=fake:blob=gz:tcp_seq=-10000:tcp_ack=-66000:ip_id=zero:repeats=5",
                "--lua-desync=multidisorder:pos=1,midsld:ip_id=zero",
            ],
            YoutubeWsMode::WsDisorder2 => {
                &["--lua-desync=multidisorder:pos=1,sld+2,midsld+2,endhost-3:ip_id=zero"]
            }
            _ => &["--lua-desync=multidisorder:pos=1,midsld-1:ip_id=zero"],
        };

        let mut profile = vec![
            "--name=GooglevideoWS".into(),
            "--filter-tcp=443".into(),
            "--hostlist-domains=googlevideo.com".into(),
            "--payload=all".into(),
            "--in-range=-s1".into(),
            "--lua-desync=wssize_first_retry".into(),
            "--lua-desync=wssize_compensate".into(),
            "--in-range=x".into(),
            "--lua-desync=wssize:wsize=1:scale=1".into(),
            "--payload=tls_client_hello".into(),
        ];
        profile.extend(actions.iter().map(|s| (*s).to_string()));
        profile.push("--new".into());

        Self { options, profile }
    }
}

const FILE_NAME: &str = "youtube_ws.enabled";

/// Читает режим YouTube WS. Если файла нет — ws-disorder.
pub fn read_mode(utils_dir: &Path) -> YoutubeWsMode {
    let path = utils_dir.join(FILE_NAME);
    let Ok(text) = fs::read_to_string(path) else {
        return YoutubeWsMode::default();
    };
    for line in text.lines() {
        let line = line.trim();
        if let Some(mode) = line.strip_prefix("mode=") {
            return YoutubeWsMode::parse(mode);
        }
    }
    YoutubeWsMode::default()
}

/// Сохраняет режим YouTube WS в utils/youtube_ws.enabled.
pub fn write_mode(utils_dir: &Path, mode: YoutubeWsMode) -> Result<()> {
    fs::create_dir_all(utils_dir)?;
    fs::write(utils_dir.join(FILE_NAME), format!("mode={}\n", mode.as_str()))?;
    Ok(())
}

pub fn parse_known(mode: &str) -> Result<YoutubeWsMode> {
    let parsed = YoutubeWsMode::parse(mode);
    if parsed.as_str() == mode.trim().to_ascii_lowercase() || mode.trim().is_empty() {
        if mode.trim().is_empty() {
            return Ok(YoutubeWsMode::default());
        }
        return Ok(parsed);
    }
    if YoutubeWsMode::ALL.iter().any(|m| m.as_str() == mode.trim()) {
        Ok(parsed)
    } else {
        Err(AerowayError::msg(format!("неизвестный режим YouTube WS: {mode}")))
    }
}
