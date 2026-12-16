use crate::shared::utils::hangul::with_particle;

pub fn site_line(name: &str, domain: &str) -> String {
    match (name.is_empty(), domain.is_empty()) {
        (false, false) if name != domain => format!("{name} · {domain}"),
        (false, _) => name.to_string(),
        _ => domain.to_string(),
    }
}

fn site_name(name: &str, domain: &str) -> String {
    if name.is_empty() {
        domain.to_string()
    } else {
        name.to_string()
    }
}

pub fn consent_title(label: &str) -> String {
    format!("{} 저장해도 될까요?", with_particle(label, "을/를"))
}

pub fn secret_use_title(name: &str, domain: &str) -> String {
    match site_name(name, domain).as_str() {
        "" => "저장한 정보를 써도 될까요?".into(),
        site => format!("{site}에서 저장한 정보를 써도 될까요?"),
    }
}

pub fn delete_title(label: &str) -> String {
    format!("{} 지울까요?", with_particle(label, "을/를"))
}

pub fn disconnect_title(name: &str, domain: &str) -> String {
    format!("{} 연결을 끊을까요?", site_name(name, domain))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_pick_the_particle_by_the_label() {
        assert_eq!(consent_title("여권번호"), "여권번호를 저장해도 될까요?");
        assert_eq!(consent_title("운전면허번호"), "운전면허번호를 저장해도 될까요?");
        assert_eq!(consent_title("이름"), "이름을 저장해도 될까요?");
        assert_eq!(delete_title("사람인 비밀번호"), "사람인 비밀번호를 지울까요?");
        assert_eq!(delete_title("Bot 키"), "Bot 키를 지울까요?");
        assert_eq!(delete_title("API Key"), "API Key를 지울까요?");
    }

    #[test]
    fn site_copy_falls_back_to_the_domain() {
        assert_eq!(site_line("사람인", "saramin.co.kr"), "사람인 · saramin.co.kr");
        assert_eq!(site_line("", "saramin.co.kr"), "saramin.co.kr");
        assert_eq!(secret_use_title("사람인", "saramin.co.kr"), "사람인에서 저장한 정보를 써도 될까요?");
        assert_eq!(disconnect_title("사람인", "saramin.co.kr"), "사람인 연결을 끊을까요?");
    }
}
