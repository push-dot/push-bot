use crate::shapes;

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

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn is_number(part: &str) -> bool {
    !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())
}

pub fn full_name(id: &str) -> String {
    let model = id.rsplit('/').next().unwrap_or(id);
    let mut parts: Vec<&str> = model.split('-').collect();
    while parts.last().is_some_and(|part| part.len() >= 4 && is_number(part)) {
        parts.pop();
    }
    let words = |from: &[&str]| from.iter().map(|part| format!(" {}", capitalized(part))).collect::<String>();
    match parts.as_slice() {
        ["claude", rest @ ..] => {
            let mut name = "Claude".to_string();
            for (at, part) in rest.iter().enumerate() {
                let dotted = at > 0 && is_number(part) && is_number(rest[at - 1]);
                name.push(if dotted { '.' } else { ' ' });
                name.push_str(&capitalized(part));
            }
            name
        }
        ["gpt", version, rest @ ..] => format!("GPT-{version}{}", words(rest)),
        ["deepseek", rest @ ..] => format!("DeepSeek{}", words(rest)),
        _ => model.to_string(),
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

#[cfg(test)]
mod tests {
    use super::full_name;

    #[test]
    fn a_model_name_keeps_its_version_and_drops_its_date() {
        for (id, name) in [
            ("anthropic/claude-sonnet-5-5", "Claude Sonnet 5.5"),
            ("anthropic/claude-haiku-5-5", "Claude Haiku 5.5"),
            ("claude-opus-5-5-20260930", "Claude Opus 5.5"),
            ("openai/gpt-6.1-terra", "GPT-6.1 Terra"),
            ("openai/gpt-6-luna", "GPT-6 Luna"),
            ("openai/gpt-5", "GPT-5"),
            ("deepseek/deepseek-v4.1-flash-1017", "DeepSeek V4.1 Flash"),
            ("acme/new-model", "new-model"),
        ] {
            assert_eq!(full_name(id), name, "{id}");
        }
    }
}
