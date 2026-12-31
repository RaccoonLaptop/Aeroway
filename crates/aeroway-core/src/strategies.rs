use crate::error::{AerowayError, Result};
use crate::game_filter::GameFilterState;
use crate::youtube_ws::{YoutubeWsExpansion, YoutubeWsMode};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Версия пакета стратегий Flowseal, который входит в эту сборку.
pub const FLOWSEAL_VERSION: &str = "2.0.0";

/// Каталог стратегий из strategies.json.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyCatalog {
    pub version: String,
    pub engine: String,
    #[serde(default)]
    pub flowseal: String,
    pub strategies: Vec<Strategy>,
}

/// Одна стратегия запуска winws2.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Strategy {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub recommended: bool,
    #[serde(default)]
    pub personal: bool,
    /// Пользовательская стратегия из `user_strategies.json`: её можно править и удалять.
    #[serde(default)]
    pub editable: bool,
    /// Стратегия есть во встроенном `strategies.json`.
    #[serde(default)]
    pub builtin: bool,
    /// Встроенная стратегия перекрыта записью из `user_strategies.json`.
    #[serde(default)]
    pub overridden: bool,
    #[serde(default = "default_engine")]
    pub engine: String,
    #[serde(default)]
    pub source: String,
    pub args: Vec<String>,
}

/// Файл пользовательских стратегий. Обновление приложения его не трогает.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UserStrategyFile {
    #[serde(default)]
    pub strategies: Vec<Strategy>,
}

fn default_engine() -> String {
    "winws2".into()
}

fn natural_key(name: &str) -> String {
    let mut out = String::new();
    let mut digits = String::new();
    for ch in name.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else {
            if !digits.is_empty() {
                out.push_str(&format!("{digits:0>4}"));
                digits.clear();
            }
            out.extend(ch.to_lowercase());
        }
    }
    if !digits.is_empty() {
        out.push_str(&format!("{digits:0>4}"));
    }
    out
}

impl StrategyCatalog {
    pub fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)
            .map_err(|_| AerowayError::MissingFile(path.display().to_string()))?;
        let catalog: Self = serde_json::from_str(&text)?;
        if catalog.strategies.is_empty() {
            return Err(AerowayError::msg("strategies.json не содержит стратегий"));
        }
        if catalog.engine != "winws2" {
            return Err(AerowayError::msg("каталог стратегий должен использовать winws2"));
        }
        for strategy in &catalog.strategies {
            if strategy.args.iter().any(|a| a.to_ascii_lowercase().contains("winws.exe")) {
                return Err(AerowayError::msg(format!(
                    "стратегия {} всё ещё ссылается на winws.exe",
                    strategy.id
                )));
            }
            if strategy.args.iter().any(|a| a.contains("--dpi-desync")) {
                return Err(AerowayError::msg(format!(
                    "стратегия {} использует устаревший синтаксис winws",
                    strategy.id
                )));
            }
        }
        let mut catalog = catalog;
        for strategy in &mut catalog.strategies {
            strategy.editable = false;
            strategy.builtin = true;
            strategy.overridden = false;
        }
        catalog.sort();
        Ok(catalog)
    }

    /// Загружает встроенный каталог и накладывает пользовательские стратегии.
    pub fn load_merged(builtin_path: &Path, user_path: &Path) -> Result<Self> {
        let builtin = Self::load(builtin_path)?;
        let user = load_user_strategies(user_path)?;
        Ok(merge_catalog(builtin, user))
    }

    pub fn get(&self, id: &str) -> Result<&Strategy> {
        self.strategies
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| AerowayError::UnknownStrategy(id.to_string()))
    }

    fn sort(&mut self) {
        self.strategies.sort_by(|a, b| {
            b.personal
                .cmp(&a.personal)
                .then_with(|| b.recommended.cmp(&a.recommended))
                .then_with(|| natural_key(&a.name).cmp(&natural_key(&b.name)))
        });
    }
}

/// Читает пользовательские стратегии. Нет файла — пустой список.
pub fn load_user_strategies(path: &Path) -> Result<Vec<Strategy>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(path)?;
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let file: UserStrategyFile = serde_json::from_str(&text)?;
    let mut strategies = file.strategies;
    for strategy in &mut strategies {
        strategy.personal = true;
        strategy.editable = true;
        if strategy.engine.is_empty() {
            strategy.engine = default_engine();
        }
        validate_strategy_fields(&strategy.name, &strategy.args)?;
        if strategy.id.trim().is_empty() {
            return Err(AerowayError::msg("у пользовательской стратегии пустой идентификатор"));
        }
    }
    Ok(strategies)
}

/// Сохраняет пользовательские стратегии в отдельный файл данных.
pub fn save_user_strategies(path: &Path, strategies: &[Strategy]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = UserStrategyFile {
        strategies: strategies.to_vec(),
    };
    fs::write(path, serde_json::to_string_pretty(&file)?)?;
    Ok(())
}

/// Объединяет встроенный каталог и пользовательские стратегии.
/// Совпадающий `id` в пользовательском файле перекрывает встроенную запись.
pub fn merge_catalog(mut builtin: StrategyCatalog, user: Vec<Strategy>) -> StrategyCatalog {
    for mut strategy in user {
        strategy.personal = true;
        strategy.editable = true;
        if let Some(existing) = builtin.strategies.iter_mut().find(|item| item.id == strategy.id) {
            strategy.builtin = true;
            strategy.overridden = true;
            *existing = strategy;
        } else {
            strategy.builtin = false;
            strategy.overridden = false;
            builtin.strategies.push(strategy);
        }
    }
    builtin.sort();
    builtin
}

/// Проверяет имя и аргументы стратегии winws2.
pub fn validate_strategy_fields(name: &str, args: &[String]) -> Result<()> {
    if name.trim().is_empty() {
        return Err(AerowayError::msg("укажите название стратегии"));
    }
    let cleaned: Vec<&str> = args.iter().map(|item| item.trim()).filter(|item| !item.is_empty()).collect();
    if cleaned.is_empty() {
        return Err(AerowayError::msg("добавьте хотя бы один аргумент winws2"));
    }
    if cleaned.iter().any(|item| item.to_ascii_lowercase().contains("winws.exe")) {
        return Err(AerowayError::msg("стратегия не должна ссылаться на winws.exe"));
    }
    if cleaned.iter().any(|item| item.contains("--dpi-desync")) {
        return Err(AerowayError::msg("стратегия использует устаревший синтаксис winws"));
    }
    Ok(())
}

const KNOWN_PLACEHOLDERS: [&str; 8] = [
    "bin",
    "lists",
    "lua",
    "game_filter",
    "game_filter_tcp",
    "game_filter_udp",
    "youtube_ws_options",
    "youtube_ws_profile",
];

/// Результат проверки стратегии перед сохранением.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyValidation {
    pub ok: bool,
    pub errors: Vec<String>,
}

/// Проверяет стратегию: синтаксис, плейсхолдеры, кавычки и файлы на диске.
pub fn validate_strategy(
    name: &str,
    args: &[String],
    bin_dir: &Path,
    lists_dir: &Path,
    lua_dir: &Path,
) -> StrategyValidation {
    let mut errors = Vec::new();
    if let Err(err) = validate_strategy_fields(name, args) {
        errors.push(err.to_string());
    }
    for (index, raw) in args.iter().enumerate() {
        let line = index + 1;
        let arg = raw.trim();
        if arg.is_empty() || arg.starts_with('#') || arg.starts_with("::") {
            continue;
        }
        if arg.matches('"').count() % 2 != 0 {
            errors.push(format!("строка {line}: непарная кавычка"));
        }
        for placeholder in placeholders(arg) {
            if !KNOWN_PLACEHOLDERS.contains(&placeholder.as_str()) {
                errors.push(format!("строка {line}: неизвестный плейсхолдер {{{placeholder}}}"));
            }
        }
        if let Some(path) = referenced_file(arg, bin_dir, lists_dir, lua_dir) {
            if !path.exists() {
                errors.push(format!("строка {line}: файл не найден: {}", path.display()));
            }
        }
    }
    StrategyValidation {
        ok: errors.is_empty(),
        errors,
    }
}

fn placeholders(arg: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = arg;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else {
            break;
        };
        out.push(after[..end].to_string());
        rest = &after[end + 1..];
    }
    out
}

fn referenced_file(
    arg: &str,
    bin_dir: &Path,
    lists_dir: &Path,
    lua_dir: &Path,
) -> Option<PathBuf> {
    let value = arg.split_once('=').map(|(_, right)| right).unwrap_or(arg);
    let value = value
        .trim()
        .trim_matches('"')
        .trim_start_matches('@')
        .trim_matches('"');
    let looks_like_file = arg.contains("--lua-init=")
        || arg.contains("--hostlist=")
        || arg.contains("--ipset=")
        || arg.contains("--ipset-exclude=")
        || arg.contains("--hostlist-exclude=")
        || value.ends_with(".lua")
        || value.ends_with(".txt")
        || value.ends_with(".bin");
    if !looks_like_file {
        return None;
    }
    resolve_strategy_path(value, bin_dir, lists_dir, lua_dir)
}

/// Собирает путь файла стратегии через `Path::join`, без склейки строк.
///
/// На Windows `canonicalize()` даёт префикс `\\?\`, и путь вида
/// `\\?\D:\...\lua/blobs.lua` перестаёт открываться: verbatim-пути не
/// нормализуют `/` в `\`.
fn resolve_strategy_path(
    value: &str,
    bin_dir: &Path,
    lists_dir: &Path,
    lua_dir: &Path,
) -> Option<PathBuf> {
    for (token, dir) in [("{bin}", bin_dir), ("{lists}", lists_dir), ("{lua}", lua_dir)] {
        if let Some(rest) = value.strip_prefix(token) {
            return Some(join_strategy_path(dir, rest));
        }
    }
    if value.contains('/') || value.contains('\\') {
        Some(join_strategy_path(Path::new(""), value))
    } else {
        None
    }
}

fn join_strategy_path(dir: &Path, rest: &str) -> PathBuf {
    let mut path = dir.to_path_buf();
    for part in rest.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        path.push(part);
    }
    path
}

/// Убирает пустые строки аргументов.
pub fn clean_args(args: &[String]) -> Vec<String> {
    args.iter()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

/// Собирает свободный идентификатор для новой пользовательской стратегии.
pub fn allocate_strategy_id(name: &str, taken: &[String]) -> String {
    let mut slug = String::from("user-");
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-').to_string();
    let base = if slug == "user" || slug.is_empty() {
        "user-strategy".to_string()
    } else {
        slug
    };
    if !taken.iter().any(|id| id == &base) {
        return base;
    }
    for index in 2..10_000 {
        let candidate = format!("{base}-{index}");
        if !taken.iter().any(|id| id == &candidate) {
            return candidate;
        }
    }
    format!("{base}-{}", taken.len() + 1)
}

/// Контекст подстановки путей и фильтров.
#[derive(Debug, Clone)]
pub struct LaunchContext {
    pub bin_dir: PathBuf,
    pub lists_dir: PathBuf,
    pub lua_dir: PathBuf,
    pub game_filter: GameFilterState,
    pub youtube_ws: YoutubeWsMode,
}

/// Собирает аргументы winws2 для выбранной стратегии.
pub fn expand_args(strategy: &Strategy, ctx: &LaunchContext) -> Vec<String> {
    let youtube = YoutubeWsExpansion::expand(ctx.youtube_ws, &ctx.lua_dir);
    let mut out = Vec::new();
    for raw in &strategy.args {
        match raw.as_str() {
            "{youtube_ws_options}" => out.extend(youtube.options.clone()),
            "{youtube_ws_profile}" => out.extend(youtube.profile.clone()),
            other => out.push(substitute(other, ctx)),
        }
    }
    out
}

fn substitute(value: &str, ctx: &LaunchContext) -> String {
    value
        .replace("{bin}", &crate::paths::winws_path(&ctx.bin_dir))
        .replace("{lists}", &crate::paths::winws_path(&ctx.lists_dir))
        .replace("{lua}", &crate::paths::winws_path(&ctx.lua_dir))
        .replace("{game_filter_tcp}", ctx.game_filter.resolved_tcp())
        .replace("{game_filter_udp}", ctx.game_filter.resolved_udp())
        .replace(
            "{game_filter}",
            if ctx.game_filter.mode == "all" || ctx.game_filter.mode == "tcp" {
                ctx.game_filter.resolved_tcp()
            } else {
                ctx.game_filter.resolved_udp()
            },
        )
}
