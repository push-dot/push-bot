use exact_runner::{Overlaid, Value, Write};

use crate::features::me::TONES;
use crate::features::me::{tone_row_label, LANGS, READ_FILES_KEY};
use crate::shapes::{self, ContractValue};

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

fn applied(mut shown: shapes::MeSettings, write: &Write<'_>) -> shapes::MeSettings {
    match write.source {
        "meSetReference" => shown.reference = flag(write.args, 0),
        "meSetConversationMemory" => shown.conversation_memory = flag(write.args, 0),
        "meSetMarketing" => shown.marketing = flag(write.args, 0),
        "meSetTalk" => {
            let (key, value) = (text(write.args, 0), text(write.args, 1));
            if let (true, Some(locale)) = (key == "locale", LANGS.iter().find(|l| l.0 == value)) {
                shown.locale_key = locale.0.into();
                shown.locale_label = locale.1.into();
            } else if let (true, Some(tone)) = (key == "defaultTone", TONES.iter().find(|t| t.0 == value)) {
                shown.tone_key = tone.0.into();
                shown.tone_label = tone_row_label(tone.1);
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

pub fn overlay(source: &str, answer: &Value, writes: &[Write<'_>]) -> Option<Overlaid> {
    if source != "meSettings" {
        return None;
    }
    let shown = writes.iter().filter(|w| !refused(w)).fold(shapes::MeSettings::from_value(answer)?, applied);
    Some(Overlaid {
        value: shown.to_value(),
        keep: vec![],
    })
}
