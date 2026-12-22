use crate::features::bots::{color_of, palette_of, Palette};
use crate::shared::api::contract::{BotDetail, BotKind};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::ink::{ink_for, theme_ink};
use crate::shared::utils::text::keep_hangul_words;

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

pub fn greeting_of(language: &str, bot: &BotDetail) -> String {
    if bot.bot.kind == BotKind::Push {
        return catalog_text(language, "chat.header.pushGreeting", &[]);
    }
    let posting = match bot.posting.as_ref().map(|p| p.title.as_str()).filter(|t| !t.is_empty()) {
        Some(title) => catalog_text(language, "chat.header.postingContext", &[("title", title)]),
        None => String::new(),
    };
    let name = spoken_name(&bot.bot.display_name);
    catalog_text(language, "chat.header.greeting", &[("name", &name), ("posting", &posting)])
}

pub fn header_of(language: &str, bot: &BotDetail) -> ChatHeader {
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
        profile_label: catalog_text(language, "chat.header.profileLabel", &[("name", &spoken)]),
        placeholder: catalog_text(language, "chat.header.placeholder", &[("name", &spoken)]),
        clear_title: catalog_text(language, "chat.header.clearTitle", &[("name", &spoken)]),
        delete_title: catalog_text(language, "chat.header.deleteTitle", &[("name", &spoken)]),
        greeting: keep_hangul_words(&greeting_of(language, bot)),
    }
}
