use exact_runner::{Overlaid, Value, Write};

use crate::features::my::sources::{language_option_key, tone_option_key};
use crate::features::my::TONES;
use crate::features::my::{LANGS, READ_FILES_KEY};
use crate::shapes::{self, ContractValue};
use crate::shared::utils::catalog::catalog_text;

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn flag(args: &[Value], at: usize) -> bool {
    args.get(at).and_then(Value::as_bool).unwrap_or_default()
}

fn refused(write: &Write<'_>) -> bool {
    write
        .reply
        .is_some_and(|reply| matches!(reply, Value::Record(fields) if fields.first().and_then(Value::as_bool) == Some(false)))
}

fn applied(language: &str, mut shown: shapes::MySettings, write: &Write<'_>) -> shapes::MySettings {
    match write.source {
        "meSetReference" => shown.reference = flag(write.args, 0),
        "meSetConversationMemory" => shown.conversation_memory = flag(write.args, 0),
        "meSetMarketing" | "meSetProductUpdates" => shown.marketing = flag(write.args, 0),
        "meSetTalk" => {
            let (key, value) = (text(write.args, 0), text(write.args, 1));
            if let (true, Some(locale)) = (key == "locale", LANGS.iter().copied().find(|l| *l == value)) {
                shown.locale_key = locale.into();
                shown.locale_label = catalog_text(language, &language_option_key(locale), &[]);
            } else if let (true, Some(tone)) = (key == "defaultTone", TONES.iter().copied().find(|t| *t == value)) {
                shown.tone_key = tone.into();
                let label = catalog_text(language, &tone_option_key(tone), &[]);
                shown.tone_label = catalog_text(language, "my.support.tone", &[("label", &label)]);
            }
        }
        "meSetNotify" => {
            let (key, on) = (text(write.args, 0), flag(write.args, 1));
            if key == "profilePublic" {
                shown.profile_public = on;
            } else if key == READ_FILES_KEY {
                shown.read_files = on;
            } else {
                shown.notifications.iter_mut().filter(|n| n.key == key).for_each(|n| n.on = on);
            }
        }
        _ => {}
    }
    shown
}

pub fn overlay(language: &str, source: &str, answer: &Value, writes: &[Write<'_>]) -> Option<Overlaid> {
    if source != "meSettings" {
        return None;
    }
    let shown = writes
        .iter()
        .filter(|w| !refused(w))
        .fold(shapes::MySettings::from_value(answer)?, |shown, write| applied(language, shown, write));
    Some(Overlaid {
        value: shown.to_value(),
        keep: vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write<'a>(source: &'a str, args: &'a [Value], reply: Option<&'a Value>) -> Write<'a> {
        Write {
            id: 1,
            mutation: "m",
            source,
            args,
            reply,
            answered: false,
        }
    }

    fn shown(writes: &[Write<'_>]) -> shapes::MySettings {
        let answer = shapes::MySettings {
            loaded: true,
            profile_public: true,
            notifications: vec![shapes::MyNotify {
                key: "notifyAiDone".into(),
                label: "Bot 작업 완료".into(),
                sub: String::new(),
                on: true,
            }],
            ..Default::default()
        }
        .to_value();
        shapes::MySettings::from_value(&overlay("ko", "meSettings", &answer, writes).unwrap().value).unwrap()
    }

    fn notify_ai_done(writes: &[Write<'_>]) -> bool {
        shown(writes).notifications.iter().find(|n| n.key == "notifyAiDone").unwrap().on
    }

    #[test]
    fn a_profile_visibility_switch_shows_at_once_and_a_refused_write_leaves_the_server_value() {
        let hidden = [Value::str("profilePublic"), Value::Bool(false)];
        let ok = Value::Record(vec![Value::Bool(true)].into());
        let no = Value::Record(vec![Value::Bool(false)].into());
        assert!(!shown(&[write("meSetNotify", &hidden, Some(&ok))]).profile_public);
        assert!(shown(&[write("meSetNotify", &hidden, Some(&no))]).profile_public);
        assert!(shown(&[]).profile_public);
    }

    #[test]
    fn a_notification_switch_shows_at_once_and_a_refused_write_leaves_the_server_value() {
        let off = [Value::str("notifyAiDone"), Value::Bool(false)];
        let ok = Value::Record(vec![Value::Bool(true)].into());
        let no = Value::Record(vec![Value::Bool(false)].into());
        assert!(!notify_ai_done(&[write("meSetNotify", &off, Some(&ok))]));
        assert!(notify_ai_done(&[write("meSetNotify", &off, Some(&no))]));
        assert!(notify_ai_done(&[]));
    }

    #[test]
    fn a_product_update_write_shows_at_once_and_a_refusal_restores_the_server_value() {
        let answer = shapes::MySettings {
            loaded: true,
            marketing: true,
            ..Default::default()
        }
        .to_value();
        let shown = |writes: &[Write<'_>]| {
            shapes::MySettings::from_value(&overlay("ko", "meSettings", &answer, writes).unwrap().value)
                .unwrap()
                .marketing
        };
        let off = [Value::Bool(false)];
        let ok = Value::Record(vec![Value::Bool(true)].into());
        let no = Value::Record(vec![Value::Bool(false)].into());
        assert!(!shown(&[write("meSetProductUpdates", &off, Some(&ok))]));
        assert!(shown(&[write("meSetProductUpdates", &off, Some(&no))]));
        assert!(shown(&[]));
    }

    #[test]
    fn quick_writes_show_the_last_value() {
        let off = [Value::str("notifyAiDone"), Value::Bool(false)];
        let on = [Value::str("notifyAiDone"), Value::Bool(true)];
        assert!(!notify_ai_done(&[write("meSetNotify", &on, None), write("meSetNotify", &off, None)]));
        assert!(notify_ai_done(&[write("meSetNotify", &off, None), write("meSetNotify", &on, None)]));
    }
    #[test]
    fn an_english_device_shows_english_language_and_tone_labels() {
        let ok = Value::Record(vec![Value::Bool(true)].into());
        let locale = [Value::str("locale"), Value::str("en")];
        let tone = [Value::str("defaultTone"), Value::str("friendly")];
        let answer = shapes::MySettings {
            loaded: true,
            locale_key: "ko".into(),
            locale_label: "한국어".into(),
            tone_key: "as_is".into(),
            tone_label: "말투 그대로".into(),
            ..Default::default()
        }
        .to_value();
        let writes = [write("meSetTalk", &locale, Some(&ok)), write("meSetTalk", &tone, Some(&ok))];
        let shown = shapes::MySettings::from_value(&overlay("en", "meSettings", &answer, &writes).unwrap().value).unwrap();
        assert_eq!(shown.locale_label, "English");
        assert_eq!(shown.tone_label, "Friendly tone");
    }
}
