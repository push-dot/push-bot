use super::constants::{BLOG_HINTS, GITHUB_HINT, GITHUB_ORIGIN, HTTPS, JOB_HINTS, LINKEDIN_HOST, PORTFOLIO_HINTS, PROFILE_HOSTS};
use crate::contract::LinkKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkLabel {
    Kind(LinkKind),
    Linkedin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkDraft {
    pub full: String,
    pub kind: Option<LinkKind>,
    pub valid: bool,
}

fn is_js_space(c: char) -> bool {
    c == '\u{FEFF}' || (c.is_whitespace() && c != '\u{85}')
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn scheme_len(url: &str) -> Option<usize> {
    let colon = url.find("://")?;
    let scheme = &url[..colon];
    let mut chars = scheme.chars();
    let starts = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
    (starts && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))).then_some(colon + 3)
}

fn no_scheme(url: &str) -> &str {
    let url = js_trim(url);
    &url[scheme_len(url).unwrap_or(0)..]
}

fn before_any<'a>(text: &'a str, stops: &[char]) -> &'a str {
    text.find(stops).map_or(text, |at| &text[..at])
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &text[prefix.len()..])
}

fn bare_host(url: &str) -> &str {
    let rest = no_scheme(url);
    let user_end = rest.find(['/', '?', '#', '@']).filter(|&at| rest[at..].starts_with('@'));
    let rest = user_end.map_or(rest, |at| &rest[at + 1..]);
    let host = before_any(rest, &['/', '?', '#', ':']);
    strip_prefix_ignore_case(host, "www.").unwrap_or(host)
}

pub fn host_of(url: &str) -> String {
    let host = bare_host(url);
    if !PROFILE_HOSTS.contains(&host.to_lowercase().as_str()) {
        return host.to_string();
    }
    let rest = no_scheme(url);
    let path = &rest[rest.find(['/', '?', '#']).unwrap_or(rest.len())..];
    match before_any(path, &['?', '#']).split('/').find(|part| !part.is_empty()) {
        Some(owner) => format!("{host}/{owner}"),
        None => host.to_string(),
    }
}

pub fn link_label(host: &str, kind: LinkKind) -> LinkLabel {
    if host == LINKEDIN_HOST || host.ends_with(&format!(".{LINKEDIN_HOST}")) {
        LinkLabel::Linkedin
    } else {
        LinkLabel::Kind(kind)
    }
}

fn host_chars(c: char) -> bool {
    !is_js_space(c) && !matches!(c, '@' | '/' | '?' | '#')
}

pub fn is_web_url(url: &str) -> bool {
    let Some(rest) = strip_prefix_ignore_case(url, "https://").or_else(|| strip_prefix_ignore_case(url, "http://")) else {
        return false;
    };
    let end = rest.find(|c| !host_chars(c)).unwrap_or(rest.len());
    let (host, tail) = rest.split_at(end);
    let dotted = host.char_indices().any(|(at, c)| c == '.' && at > 0 && at + 1 < host.len());
    let tail_ok = tail.is_empty() || (tail.starts_with(['/', '?', '#']) && !tail.chars().any(is_js_space));
    dotted && tail_ok
}

pub fn link_kind_from_url(url: &str) -> LinkKind {
    let has = |hints: &[&str]| hints.iter().any(|h| url.contains(h));
    if url.contains(GITHUB_HINT) {
        LinkKind::Github
    } else if has(&BLOG_HINTS) {
        LinkKind::Blog
    } else if has(&PORTFOLIO_HINTS) {
        LinkKind::Portfolio
    } else if has(&JOB_HINTS) {
        LinkKind::Job
    } else {
        LinkKind::Other
    }
}

fn is_owner_repo(url: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    url.split_once('/')
        .is_some_and(|(owner, repo)| !owner.is_empty() && owner.chars().all(word) && !repo.is_empty() && repo.chars().all(|c| word(c) || c == '.'))
}

pub fn full_link_url(typed: &str, picked: Option<LinkKind>) -> String {
    let url = js_trim(typed);
    if picked == Some(LinkKind::Github) && is_owner_repo(url) {
        return format!("{GITHUB_ORIGIN}{url}");
    }
    for scheme in ["https://", "http://"] {
        if let Some(rest) = strip_prefix_ignore_case(url, scheme) {
            return format!("{scheme}{rest}");
        }
    }
    format!("{HTTPS}{url}")
}

pub fn link_draft(typed: &str, picked: Option<LinkKind>) -> LinkDraft {
    let full = full_link_url(typed, picked);
    let guessed = (!js_trim(typed).is_empty()).then(|| link_kind_from_url(typed));
    LinkDraft {
        valid: is_web_url(&full),
        full,
        kind: picked.or(guessed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_of_drops_www_and_the_query() {
        assert_eq!(host_of("https://www.google.com/search?q=x"), "google.com");
    }

    #[test]
    fn host_of_drops_the_user_and_the_port() {
        assert_eq!(host_of("http://user:pw@seojun.dev:8080/a#b"), "seojun.dev");
    }

    #[test]
    fn host_of_keeps_a_github_owner() {
        assert_eq!(host_of("https://github.com/octocat/pay-gw?tab=readme"), "github.com/octocat");
    }

    #[test]
    fn host_of_keeps_a_github_subdomain_whole() {
        assert_eq!(host_of("https://gist.github.com/octocat"), "gist.github.com");
    }

    #[test]
    fn link_helpers() {
        assert!(is_web_url("https://a.dev"));
        assert!(is_web_url("HTTPS://a.dev"));
        let draft = link_draft("HTTPS://A.dev/x", None);
        assert_eq!((draft.full.as_str(), draft.valid), ("https://A.dev/x", true));
        assert!(!is_web_url("https://nodot"));
        assert!(is_web_url("https://velog.io/@seojun"));
        assert!(is_web_url("https://medium.com/@a/b?x=1#c"));
        assert!(!is_web_url("https://user@velog.io"));
        assert!(!is_web_url("https://user@velog.io/@a"));
        assert!(!is_web_url("https://a b.dev"));
        assert_eq!(
            link_draft("velog.io/@seojun", None),
            LinkDraft {
                full: "https://velog.io/@seojun".into(),
                kind: Some(LinkKind::Blog),
                valid: true
            }
        );
        assert_eq!(full_link_url(" seojun.dev ", None), "https://seojun.dev");
        assert_eq!(full_link_url("octocat/push", Some(LinkKind::Github)), "https://github.com/octocat/push");
        assert_eq!(link_kind_from_url("https://velog.io/@a"), LinkKind::Blog);
        assert_eq!(link_kind_from_url("https://example.com"), LinkKind::Other);
    }

    #[test]
    fn link_draft_guesses_the_kind_from_the_address_and_adds_https() {
        let draft = |full: &str, kind| LinkDraft {
            full: full.into(),
            kind: Some(kind),
            valid: true,
        };
        assert_eq!(link_draft("github.com/octocat", None), draft("https://github.com/octocat", LinkKind::Github));
        let bin = link_draft("httpbin.org", None);
        assert_eq!((bin.full.as_str(), bin.valid), ("https://httpbin.org", true));
    }

    #[test]
    fn a_picked_kind_wins_and_owner_repo_expands_for_github() {
        assert_eq!(
            link_draft("octocat/push", Some(LinkKind::Github)),
            LinkDraft {
                full: "https://github.com/octocat/push".into(),
                kind: Some(LinkKind::Github),
                valid: true
            }
        );
        assert_eq!(link_draft("seojun.dev", Some(LinkKind::Portfolio)).kind, Some(LinkKind::Portfolio));
    }

    #[test]
    fn an_empty_or_incomplete_address_is_not_valid_and_has_no_kind() {
        let empty = link_draft("", None);
        assert_eq!((empty.kind, empty.valid), (None, false));
        assert!(!link_draft("nodot", None).valid);
    }

    #[test]
    fn linkedin_hosts_take_their_own_label() {
        assert_eq!(link_label("kr.linkedin.com", LinkKind::Job), LinkLabel::Linkedin);
        assert_eq!(link_label("notlinkedin.com", LinkKind::Job), LinkLabel::Kind(LinkKind::Job));
    }
}
