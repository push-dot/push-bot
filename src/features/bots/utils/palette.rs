use crate::shared::api::contract::BotColor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub body: &'static str,
    pub fold_dark: &'static str,
    pub fold_light: &'static str,
}

const fn palette(body: &'static str, fold_dark: &'static str, fold_light: &'static str) -> Palette {
    Palette { body, fold_dark, fold_light }
}

const PUSH_PALETTE: Palette = palette("push.botBody", "push.botFoldDark", "push.botFoldLight");

#[inline]
pub fn palette_of(color: Option<BotColor>) -> Palette {
    use BotColor::*;
    match color {
        None => PUSH_PALETTE,
        Some(Teal) => palette("#2BB5A0", "#1B7063", "#95DAD0"),
        Some(Sky) => palette("#5BC0EB", "#387792", "#ADE0F5"),
        Some(Blue) => palette("#3B82F6", "#255199", "#9DC0FA"),
        Some(Violet) => palette("#8B6FE8", "#564590", "#C5B7F4"),
        Some(Pink) => palette("#F06595", "#953F5C", "#F8B2CA"),
        Some(Red) => palette("#E5484D", "#8E2D30", "#F2A4A6"),
        Some(Coral) => palette("#F2704E", "#964530", "#F8B8A6"),
        Some(Amber) => palette("#E0A040", "#8B6328", "#F0D0A0"),
        Some(Green) => palette("#7FB069", "#4F6D41", "#BFD8B4"),
        Some(Brown) => palette("#8A6A4E", "#564230", "#C4B4A6"),
        Some(Gray) => palette("#7A818B", "#4C5056", "#BCC0C5"),
    }
}

#[inline]
pub fn color_of(color: Option<BotColor>) -> BotColor {
    color.unwrap_or(BotColor::Gray)
}
