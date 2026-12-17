use crate::features::bots::{color_of, palette_of, Palette};
use crate::shared::api::contract::{BotDetail, BotKind};
use crate::shared::utils::ink::{ink_for, theme_ink};
use crate::shared::utils::text::keep_hangul_words;

const PUSH_GREETING: &str = "안녕하세요. Push Bot이에요. 공고 찾기부터 서류, 지원까지 함께 챙길게요. 무엇부터 할까요?";

#[derive(Debug, Clone, PartialEq)]
pub struct ChatHeader {
    pub palette: Palette,
    pub bubble_ink: String,
    pub bot_ink: String,
    pub chip_ink: String,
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
            BotKind::Company => ink_for(palette.body).into(),
            BotKind::Push => theme_ink("push.bubbleFill"),
        },
        bot_ink: theme_ink("push.fill"),
        chip_ink: theme_ink("push.bubbleChipFill"),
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
