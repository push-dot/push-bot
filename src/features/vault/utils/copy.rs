use crate::shared::utils::catalog::catalog_text;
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

#[cfg(test)]
pub fn secret_use_title(name: &str, domain: &str) -> String {
    secret_use_title_in("ko", name, domain)
}

pub fn secret_use_title_in(language: &str, name: &str, domain: &str) -> String {
    match site_name(name, domain).as_str() {
        "" => catalog_text(language, "vault.copy.useTitle", &[]),
        site => catalog_text(language, "vault.copy.useTitleSite", &[("site", site)]),
    }
}

#[cfg(test)]
pub fn delete_title(label: &str) -> String {
    delete_title_in("ko", label)
}

pub fn delete_title_in(language: &str, label: &str) -> String {
    let korean = language.get(..2).map_or(true, |prefix| prefix.eq_ignore_ascii_case("ko"));
    let label = if korean { with_particle(label, "을/를") } else { label.to_string() };
    catalog_text(language, "vault.copy.deleteTitle", &[("label", &label)])
}

#[cfg(test)]
pub fn disconnect_title(name: &str, domain: &str) -> String {
    disconnect_title_in("ko", name, domain)
}

pub fn disconnect_title_in(language: &str, name: &str, domain: &str) -> String {
    catalog_text(language, "vault.copy.disconnectTitle", &[("site", &site_name(name, domain))])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_pick_the_particle_by_the_label() {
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
