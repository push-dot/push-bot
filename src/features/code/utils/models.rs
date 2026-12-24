use crate::shapes::{self, ContractValue};

pub struct ModelFamily {
    pub key: &'static str,
    pub name: &'static str,
    pub id: &'static str,
    pub ultra: bool,
}

pub const MODEL_FAMILIES: &[ModelFamily] = &[
    ModelFamily {
        key: "deepseek",
        name: "DeepSeek",
        id: "deepseek/deepseek-v4.1-flash-1017",
        ultra: false,
    },
    ModelFamily {
        key: "haiku",
        name: "Haiku",
        id: "anthropic/claude-haiku-5-5",
        ultra: false,
    },
    ModelFamily {
        key: "sonnet",
        name: "Sonnet",
        id: "anthropic/claude-sonnet-5-5",
        ultra: false,
    },
    ModelFamily {
        key: "opus",
        name: "Opus",
        id: "anthropic/claude-opus-5-5",
        ultra: true,
    },
    ModelFamily {
        key: "luna",
        name: "Luna",
        id: "openai/gpt-6-luna",
        ultra: false,
    },
    ModelFamily {
        key: "terra",
        name: "Terra",
        id: "openai/gpt-6.1-terra",
        ultra: true,
    },
];

pub fn family(id: &str) -> Option<&'static ModelFamily> {
    MODEL_FAMILIES
        .iter()
        .find(|family| id.split(['-', '/', '.']).any(|part| part.eq_ignore_ascii_case(family.key)))
}

pub fn display_name(id: &str) -> String {
    match family(id) {
        Some(family) => family.name.to_string(),
        None => id.split_once('/').map_or(id, |(_, model)| model).to_string(),
    }
}

pub fn shapes() -> Vec<shapes::CodeModel> {
    MODEL_FAMILIES
        .iter()
        .map(|family| shapes::CodeModel {
            name: family.name.to_string(),
            id: family.id.to_string(),
            ultra: family.ultra,
        })
        .collect()
}
