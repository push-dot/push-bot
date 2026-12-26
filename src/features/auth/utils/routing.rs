use url::Url;

use crate::shared::utils::constants::{BOT_HOME_PATH, INVITE_CODE_LENGTH, LEGAL_PATH, LINK_SCHEME};

const WEB_INVITE_HOST: &str = "push.devcyjoon.tech";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    Application { id: String },
    Chat { bot_id: String, search: String },
    Home,
    Invite { code: String },
    Legal,
    Posting { id: String },
    Session { session_id: String },
    None,
}

fn plain(segment: &str) -> bool {
    !segment.contains(['/', '?', '#'])
}

pub fn decode_component(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            out.push(text.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

pub fn target_destination(kind: &str, id: &str) -> Destination {
    match kind {
        "activity" if !id.is_empty() => Destination::Application { id: id.into() },
        "bot" if !id.is_empty() => Destination::Chat {
            bot_id: id.into(),
            search: String::new(),
        },
        "code_session" if !id.is_empty() => Destination::Session { session_id: id.into() },
        "conversation" => Destination::Home,
        "posting" if !id.is_empty() => Destination::Posting { id: id.into() },
        "notice" => Destination::Legal,
        _ => Destination::None,
    }
}

fn path_of_link(link: &str) -> String {
    let link = link.trim();
    let scheme = LINK_SCHEME.len();
    match link.get(..scheme).filter(|s| s.eq_ignore_ascii_case(LINK_SCHEME)) {
        Some(_) => format!("/{}", link[scheme..].strip_prefix('/').unwrap_or(&link[scheme..])),
        None => link.to_string(),
    }
}

fn notification(path: &str) -> Option<Option<Destination>> {
    let (kind, tail) = path.strip_prefix("/notification/")?.split_once('/')?;
    let id = tail.strip_suffix('/').unwrap_or(tail);
    (!kind.is_empty() && plain(kind) && plain(id)).then(|| {
        decode_component(id).map(|id| match target_destination(kind, &id) {
            Destination::None => Destination::Home,
            dest => dest,
        })
    })
}

fn invite(path: &str) -> Option<Option<Destination>> {
    let head = path.get(..8).filter(|h| h.eq_ignore_ascii_case("/invite/"))?;
    let rest = &path[head.len()..];
    let code = rest.strip_suffix('/').unwrap_or(rest);
    (code.len() == INVITE_CODE_LENGTH && code.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| {
        Some(Destination::Invite {
            code: code.to_ascii_uppercase(),
        })
    })
}

fn web_destination(link: &str) -> Option<Destination> {
    let url = Url::parse(link).ok()?;
    let scheme = url.scheme();
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    if !scheme.eq_ignore_ascii_case("https")
        || url.host_str().is_none_or(|host| !host.eq_ignore_ascii_case(WEB_INVITE_HOST))
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Some(Destination::None);
    }
    Some(match invite(url.path()) {
        Some(Some(dest)) => dest,
        _ => Destination::Home,
    })
}

fn chat(path: &str) -> Option<Option<Destination>> {
    let rest = path.strip_prefix("/bots/")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (id, tail) = rest.split_at(end);
    let tail = tail.strip_prefix('/').unwrap_or(tail);
    (!id.is_empty() && (tail.is_empty() || (tail.starts_with('?') && !tail.contains('#'))))
        .then(|| decode_component(id).map(|bot_id| Destination::Chat { bot_id, search: tail.into() }))
}

pub fn link_destination(link: &str) -> Option<Destination> {
    let link = link.trim();
    if let Some(dest) = web_destination(link) {
        return Some(dest);
    }
    let path = path_of_link(link);
    notification(&path)
        .or_else(|| invite(&path))
        .or_else(|| chat(&path))
        .unwrap_or(Some(if path == BOT_HOME_PATH { Destination::Home } else { Destination::None }))
}

pub fn invite_code_of(text: &str) -> Option<String> {
    let text = text.trim();
    if text.len() == INVITE_CODE_LENGTH && text.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Some(text.to_ascii_uppercase());
    }
    let web = text.get(..8).is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"));
    let old = text.get(..LINK_SCHEME.len()).is_some_and(|scheme| scheme.eq_ignore_ascii_case(LINK_SCHEME));
    if !web && !old {
        return None;
    }
    match link_destination(text) {
        Some(Destination::Invite { code }) => Some(code),
        _ => None,
    }
}

pub fn path_of(dest: &Destination) -> String {
    match dest {
        Destination::Application { id } => format!("/my/applications/{id}"),
        Destination::Chat { bot_id, search } => format!("/bots/{bot_id}{search}"),
        Destination::Home => BOT_HOME_PATH.into(),
        Destination::Invite { code } => format!("/invite/{code}"),
        Destination::Legal => LEGAL_PATH.into(),
        Destination::Session { session_id } => format!("/code/{session_id}"),
        _ => String::new(),
    }
}

pub fn link_path(dest: &Destination, link: &str) -> String {
    match dest {
        Destination::Posting { .. } => BOT_HOME_PATH.into(),
        _ => Some(path_of(dest)).filter(|p| !p.is_empty()).unwrap_or_else(|| link.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat_of(bot_id: &str, search: &str) -> Destination {
        Destination::Chat {
            bot_id: bot_id.into(),
            search: search.into(),
        }
    }

    #[test]
    fn bot_opens_its_chat_conversation_opens_bot_home_and_posting_leaves_the_app() {
        assert_eq!(path_of(&target_destination("bot", "b1")), "/bots/b1");
        assert_eq!(path_of(&target_destination("conversation", "c1")), "/");
        assert_eq!(target_destination("posting", "p1"), Destination::Posting { id: "p1".into() });
        assert_eq!(path_of(&target_destination("posting", "p1")), "");
    }

    #[test]
    fn an_operator_notice_opens_the_terms_like_fo_mobile() {
        assert_eq!(target_destination("notice", "terms-1.1"), Destination::Legal);
        assert_eq!(path_of(&target_destination("notice", "")), "/my/terms/termsOfService");
    }

    #[test]
    fn an_application_notification_opens_that_application() {
        assert_eq!(path_of(&target_destination("activity", "a1")), "/my/applications/a1");
        assert_eq!(target_destination("activity", ""), Destination::None);
    }

    #[test]
    fn kinds_the_app_has_no_screen_for_stay_put() {
        for kind in ["offer", "post", "calendar", "x"] {
            assert_eq!(target_destination(kind, "1"), Destination::None);
        }
        assert_eq!(target_destination("bot", ""), Destination::None);
    }

    #[test]
    fn a_scheme_link_and_the_path_the_router_hands_over_are_one_link_with_the_query_kept() {
        assert_eq!(link_destination("pushbot://bots/b1").unwrap(), chat_of("b1", ""));
        assert_eq!(link_destination("/bots/b1").unwrap(), chat_of("b1", ""));
        assert_eq!(path_of(&link_destination("pushbot:///bots/b1?at=a1").unwrap()), "/bots/b1?at=a1");
        assert_eq!(link_destination("PushBot://bots/a%20b/").unwrap(), chat_of("a b", ""));
    }

    #[test]
    fn invite_links_keep_the_code_upper_cased_and_only_by_their_path() {
        assert_eq!(
            link_destination("pushbot://invite/abcd1234").unwrap(),
            Destination::Invite { code: "ABCD1234".into() }
        );
        assert_eq!(path_of(&link_destination("/invite/abcd1234").unwrap()), "/invite/ABCD1234");
        for link in ["abcd1234", "invite12", "pushbot://invite/short", "https://x.dev/invite/ABCD1234"] {
            assert_eq!(link_destination(link).unwrap(), Destination::None, "{link}");
        }
    }

    #[test]
    fn a_web_invite_is_only_the_https_host_and_its_invite_path() {
        let invite = |code: &str| Destination::Invite { code: code.into() };
        for link in [
            "https://push.devcyjoon.tech/invite/ABCD1234",
            "HTTPS://PUSH.DEVCYJOON.TECH/invite/abcd1234",
            "https://push.devcyjoon.tech/invite/ABCD1234/",
            "https://push.devcyjoon.tech/invite/ABCD1234?from=kakao#top",
            "https://push.devcyjoon.tech:443/invite/ABCD1234",
        ] {
            assert_eq!(link_destination(link).unwrap(), invite("ABCD1234"), "{link}");
        }
        for link in [
            "http://push.devcyjoon.tech/invite/ABCD1234",
            "https://push.devcyjoon.tech:444/invite/ABCD1234",
            "https://user@push.devcyjoon.tech/invite/ABCD1234",
            "https://push.devcyjoon.tech.evil.example/invite/ABCD1234",
            "https://x.dev/invite/ABCD1234",
        ] {
            assert_eq!(link_destination(link).unwrap(), Destination::None, "{link}");
        }
        for link in [
            "https://push.devcyjoon.tech/",
            "https://push.devcyjoon.tech/bots/b1",
            "https://push.devcyjoon.tech/my/usage",
            "https://push.devcyjoon.tech/invite/ABCD123",
            "https://push.devcyjoon.tech/invite/ABCD12345",
            "https://push.devcyjoon.tech/invite/ABCD-123",
            "https://push.devcyjoon.tech/invite/ABCD1234/extra",
        ] {
            assert_eq!(link_destination(link).unwrap(), Destination::Home, "{link}");
        }
    }

    #[test]
    fn the_waiting_field_takes_the_web_link_the_old_link_or_the_code_only() {
        for text in [
            "ABCD1234",
            " abcd1234 ",
            "\nABCD1234\r\n",
            "https://push.devcyjoon.tech/invite/ABCD1234",
            "  https://push.devcyjoon.tech/invite/abcd1234/?a=1  ",
            "pushbot://invite/abcd1234",
            " pushbot://invite/ABCD1234 ",
        ] {
            assert_eq!(invite_code_of(text).as_deref(), Some("ABCD1234"), "{text:?}");
        }
        for text in [
            "",
            "   ",
            "ABCD123",
            "ABCD12345",
            "ABCD-123",
            "/invite/ABCD1234",
            "https://x.dev/invite/ABCD1234",
            "https://push.devcyjoon.tech/bots/b1",
            "pushbot://bots/b1",
            "http://push.devcyjoon.tech/invite/ABCD1234",
            "https://push.devcyjoon.tech/invite/ABCD1234/extra",
            "hello world",
        ] {
            assert_eq!(invite_code_of(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_app_root_is_bot_home_and_unknown_links_go_nowhere() {
        assert_eq!(link_destination("pushbot://").unwrap(), Destination::Home);
        assert_eq!(link_destination("/").unwrap(), Destination::Home);
        for link in ["", "https://example.com/bots/b1", "pushbot://bots/", "pushbot://elsewhere/1"] {
            assert_eq!(link_destination(link).unwrap(), Destination::None, "{link}");
        }
    }

    #[test]
    fn a_tap_opens_its_target_and_one_the_app_has_no_screen_for_lands_on_bot_home() {
        let open = |link: &str| link_path(&link_destination(link).unwrap(), link);
        assert_eq!(open("/notification/bot/b1"), "/bots/b1");
        assert_eq!(open("pushbot://notification/bot/b1"), "/bots/b1");
        assert_eq!(open("/notification/code_session/s1"), "/code/s1");
        assert_eq!(open("pushbot://notification/code_session/s1"), "/code/s1");
        assert_eq!(open("/notification/code_session/a%20b"), "/code/a b");
        assert_eq!(open("/notification/code_session/"), "/");
        assert_eq!(open("/notification/conversation/c1"), "/");
        assert_eq!(open("/notification/posting/p1"), "/");
        assert_eq!(open("/notification/notice/terms-1.1"), "/my/terms/termsOfService");
        for link in ["/notification/offer/o1", "/notification/bot/", "/notification/x/1"] {
            assert_eq!(open(link), "/", "{link}");
        }
        assert_eq!(open("pushbot://elsewhere/1"), "pushbot://elsewhere/1");
    }

    #[test]
    fn a_link_with_a_broken_escape_goes_nowhere_as_decode_uri_component_throws() {
        for link in ["pushbot://bots/a%zz", "/bots/%E0%A4", "/notification/bot/b%"] {
            assert_eq!(link_destination(link), None, "{link}");
        }
        assert_eq!(decode_component("a%20%ED%95%9C"), Some("a 한".into()));
    }
}
