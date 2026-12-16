use crate::features::bots::{color_of, palette_of, Palette};
use crate::shared::api::contract::{BotDetail, BotKind};
use crate::shared::utils::text::keep_hangul_words;

const PUSH_GREETING: &str = "안녕하세요. Push Bot이에요. 공고 찾기부터 서류, 지원까지 함께 챙길게요. 무엇부터 할까요?";
const INK_BLACK: &str = "#16191D";

fn relative_luminance(hex: &str) -> Option<f64> {
    let hex = hex.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let channel = |at: usize| {
        u8::from_str_radix(&hex[at..at + 2], 16).ok().map(|v| {
            let c = f64::from(v) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
    };
    Some(0.2126 * channel(0)? + 0.7152 * channel(2)? + 0.0722 * channel(4)?)
}

fn contrast(a: f64, b: f64) -> f64 {
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn ink_on(hex: &str) -> &'static str {
    let Some(l) = relative_luminance(hex) else { return "push.t1" };
    let black = relative_luminance(INK_BLACK).unwrap_or(0.0);
    if contrast(l, 1.0) > contrast(l, black) {
        "push.onFill"
    } else {
        "push.t1"
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChatHeader {
    pub palette: Palette,
    pub bubble_ink: &'static str,
    pub name: String,
    pub kind: BotKind,
    pub profile_label: String,
    pub placeholder: String,
    pub clear_title: String,
    pub delete_title: String,
    pub greeting: String,
}

pub fn spoken_name(name: &str) -> String {
    if name.ends_with("봇") || name.ends_with("Bot") {
        name.into()
    } else {
        format!("{name} Bot")
    }
}

pub fn greeting_of(bot: &BotDetail) -> String {
    if bot.bot.kind == BotKind::Push {
        return PUSH_GREETING.into();
    }
    let posting = match bot.posting.as_ref().map(|p| p.title.as_str()).filter(|t| !t.is_empty()) {
        Some(title) => format!("{title} 공고를 기준으로 서류를 챙길게요. "),
        None => String::new(),
    };
    format!("안녕하세요. {}이에요. {posting}무엇부터 할까요?", spoken_name(&bot.bot.display_name))
}

pub fn header_of(bot: &BotDetail) -> ChatHeader {
    let spoken = spoken_name(&bot.bot.display_name);
    let palette = palette_of(match bot.bot.kind {
        BotKind::Company => Some(color_of(bot.bot.color)),
        BotKind::Push => None,
    });
    ChatHeader {
        bubble_ink: match bot.bot.kind {
            BotKind::Company => ink_on(palette.body),
            BotKind::Push => "push.t1",
        },
        palette,
        name: bot.bot.display_name.clone(),
        kind: bot.bot.kind,
        profile_label: format!("{spoken} 프로필 보기"),
        placeholder: format!("{spoken}에게 물어보기"),
        clear_title: format!("{spoken}과 나눈 대화를 지울까요?"),
        delete_title: format!("{spoken}을 삭제할까요?"),
        greeting: keep_hangul_words(&greeting_of(bot)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn company_bubble_ink_is_white_or_black_by_contrast() {
        assert_eq!(ink_on("#2BB5A0"), "push.t1");
        assert_eq!(ink_on("#F2C94C"), "push.t1");
        assert_eq!(ink_on("#8A6A4E"), "push.onFill");
        assert_eq!(ink_on(INK_BLACK), "push.onFill");
    }
}
