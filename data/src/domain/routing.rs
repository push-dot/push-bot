use super::constants::{BOT_HOME_PATH, INVITE_CODE_LENGTH, LINK_SCHEME, NOTIFICATIONS_PATH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    Chat { bot_id: String, search: String },
    Home,
    Invite { code: String },
    Posting { id: String },
    None,
}

fn plain(segment: &str) -> bool {
    !segment.contains(['/', '?', '#'])
}

pub fn decode_component(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| text.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

pub fn target_destination(kind: &str, id: &str) -> Destination {
    match kind {
        "bot" if !id.is_empty() => Destination::Chat {
            bot_id: id.into(),
            search: String::new(),
        },
        "conversation" => Destination::Home,
        "posting" if !id.is_empty() => Destination::Posting { id: id.into() },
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

fn notification(path: &str) -> Option<Destination> {
    let (kind, tail) = path.strip_prefix("/notification/")?.split_once('/')?;
    let id = tail.strip_suffix('/').unwrap_or(tail);
    (!kind.is_empty() && plain(kind) && plain(id)).then(|| match target_destination(kind, &decode_component(id)) {
        Destination::None => Destination::Home,
        dest => dest,
    })
}

fn invite(path: &str) -> Option<Destination> {
    let head = path.get(..8).filter(|h| h.eq_ignore_ascii_case("/invite/"))?;
    let rest = &path[head.len()..];
    let code = rest.strip_suffix('/').unwrap_or(rest);
    (code.len() == INVITE_CODE_LENGTH && code.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| Destination::Invite {
        code: code.to_ascii_uppercase(),
    })
}

fn chat(path: &str) -> Option<Destination> {
    let rest = path.strip_prefix("/bots/")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (id, tail) = rest.split_at(end);
    let tail = tail.strip_prefix('/').unwrap_or(tail);
    (!id.is_empty() && (tail.is_empty() || (tail.starts_with('?') && !tail.contains('#')))).then(|| Destination::Chat {
        bot_id: decode_component(id),
        search: tail.into(),
    })
}

pub fn link_destination(link: &str) -> Destination {
    let path = path_of_link(link);
    notification(&path)
        .or_else(|| invite(&path))
        .or_else(|| chat(&path))
        .unwrap_or(if path == BOT_HOME_PATH { Destination::Home } else { Destination::None })
}

pub fn path_of(dest: &Destination) -> String {
    match dest {
        Destination::Chat { bot_id, search } => format!("/bots/{bot_id}{search}"),
        Destination::Home => BOT_HOME_PATH.into(),
        Destination::Invite { code } => format!("/invite/{code}"),
        _ => String::new(),
    }
}

pub fn link_path(dest: &Destination, link: &str) -> String {
    match dest {
        Destination::Posting { .. } => NOTIFICATIONS_PATH.into(),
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
    fn kinds_the_app_has_no_screen_for_stay_put() {
        for kind in ["offer", "post", "calendar", "activity", "x"] {
            assert_eq!(target_destination(kind, "1"), Destination::None);
        }
        assert_eq!(target_destination("bot", ""), Destination::None);
    }

    #[test]
    fn a_scheme_link_and_the_path_the_router_hands_over_are_one_link_with_the_query_kept() {
        assert_eq!(link_destination("pushbot://bots/b1"), chat_of("b1", ""));
        assert_eq!(link_destination("/bots/b1"), chat_of("b1", ""));
        assert_eq!(path_of(&link_destination("pushbot:///bots/b1?at=a1")), "/bots/b1?at=a1");
        assert_eq!(link_destination("PushBot://bots/a%20b/"), chat_of("a b", ""));
    }

    #[test]
    fn invite_links_keep_the_code_upper_cased_and_only_by_their_path() {
        assert_eq!(link_destination("pushbot://invite/abcd1234"), Destination::Invite { code: "ABCD1234".into() });
        assert_eq!(path_of(&link_destination("/invite/abcd1234")), "/invite/ABCD1234");
        for link in ["abcd1234", "invite12", "pushbot://invite/short", "https://x.dev/invite/ABCD1234"] {
            assert_eq!(link_destination(link), Destination::None, "{link}");
        }
    }

    #[test]
    fn the_app_root_is_bot_home_and_unknown_links_go_nowhere() {
        assert_eq!(link_destination("pushbot://"), Destination::Home);
        assert_eq!(link_destination("/"), Destination::Home);
        for link in ["", "https://example.com/bots/b1", "pushbot://bots/", "pushbot://elsewhere/1"] {
            assert_eq!(link_destination(link), Destination::None, "{link}");
        }
    }

    #[test]
    fn a_tap_opens_its_target_and_one_the_app_has_no_screen_for_lands_on_bot_home() {
        let open = |link: &str| link_path(&link_destination(link), link);
        assert_eq!(open("/notification/bot/b1"), "/bots/b1");
        assert_eq!(open("pushbot://notification/bot/b1"), "/bots/b1");
        assert_eq!(open("/notification/conversation/c1"), "/");
        assert_eq!(open("/notification/posting/p1"), "/notifications");
        for link in ["/notification/offer/o1", "/notification/bot/", "/notification/x/1"] {
            assert_eq!(open(link), "/", "{link}");
        }
        assert_eq!(open("pushbot://elsewhere/1"), "pushbot://elsewhere/1");
    }
}
