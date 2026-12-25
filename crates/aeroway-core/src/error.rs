use thiserror::Error;

/// Ошибки общего ядра Aeroway.
#[derive(Debug, Error)]
pub enum AerowayError {
    #[error("{0}")]
    Message(String),
    #[error("не найден файл: {0}")]
    MissingFile(String),
    #[error("стратегия не найдена: {0}")]
    UnknownStrategy(String),
    #[error("обход уже выполняет тест стратегий")]
    TestBusy,
    #[error("тест стратегий не запущен")]
    TestIdle,
    #[error("нужны права администратора")]
    AdminRequired,
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Http(#[from] reqwest::Error),
}

pub type Result<T> = std::result::Result<T, AerowayError>;

impl AerowayError {
    pub fn msg(text: impl Into<String>) -> Self {
        Self::Message(text.into())
    }
}
