#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ELanguage {
    PY,
    NODEJS,
    CCPP,
}

impl ELanguage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PY => "PY",
            Self::NODEJS => "NODEJS",
            Self::CCPP => "CCPP",
        }
    }

    pub fn parse(value: &str) -> Result<Self, anyhow::Error> {
        match value {
            "PY" => Ok(Self::PY),
            "NODEJS" => Ok(Self::NODEJS),
            "CCPP" => Ok(Self::CCPP),
            other => Err(anyhow::anyhow!("unknown language: {other}")),
        }
    }
}
