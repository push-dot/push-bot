use super::super::model::resolve_string;
use super::{LayoutView, MediaView};
use crate::features::a2ui::constants::{DISTRIBUTED, ICONS, MEDIA_ORIGINS, UNKNOWN_ICON};
use crate::features::a2ui::types::{Dyn, Node, NodeKind};
use crate::shared::utils::catalog::catalog_text;
use serde_json::Value as Json;
use url::Url;

pub(super) fn icon_name(language: &str, name: &str) -> String {
    match name {
        "accountCircle" => catalog_text(language, "a2ui.icon.accountCircle", &[]),
        "add" => catalog_text(language, "a2ui.icon.add", &[]),
        "arrowBack" => catalog_text(language, "a2ui.icon.arrowBack", &[]),
        "arrowForward" => catalog_text(language, "a2ui.icon.arrowForward", &[]),
        "arrowUpward" => catalog_text(language, "a2ui.icon.arrowUpward", &[]),
        "arrowDownward" => catalog_text(language, "a2ui.icon.arrowDownward", &[]),
        "attachFile" => catalog_text(language, "a2ui.icon.attachFile", &[]),
        "calendarToday" => catalog_text(language, "a2ui.icon.calendarToday", &[]),
        "call" => catalog_text(language, "a2ui.icon.call", &[]),
        "camera" => catalog_text(language, "a2ui.icon.camera", &[]),
        "check" => catalog_text(language, "a2ui.icon.check", &[]),
        "close" => catalog_text(language, "a2ui.icon.close", &[]),
        "delete" => catalog_text(language, "a2ui.icon.delete", &[]),
        "download" => catalog_text(language, "a2ui.icon.download", &[]),
        "edit" => catalog_text(language, "a2ui.icon.edit", &[]),
        "event" => catalog_text(language, "a2ui.icon.event", &[]),
        "error" => catalog_text(language, "a2ui.icon.error", &[]),
        "favorite" => catalog_text(language, "a2ui.icon.favorite", &[]),
        "favoriteOff" => catalog_text(language, "a2ui.icon.favoriteOff", &[]),
        "folder" => catalog_text(language, "a2ui.icon.folder", &[]),
        "help" => catalog_text(language, "a2ui.icon.help", &[]),
        "home" => catalog_text(language, "a2ui.icon.home", &[]),
        "info" => catalog_text(language, "a2ui.icon.info", &[]),
        "locationOn" => catalog_text(language, "a2ui.icon.locationOn", &[]),
        "lock" => catalog_text(language, "a2ui.icon.lock", &[]),
        "lockOpen" => catalog_text(language, "a2ui.icon.lockOpen", &[]),
        "mail" => catalog_text(language, "a2ui.icon.mail", &[]),
        "menu" => catalog_text(language, "a2ui.icon.menu", &[]),
        "moreVert" => catalog_text(language, "a2ui.icon.moreVert", &[]),
        "moreHoriz" => catalog_text(language, "a2ui.icon.moreHoriz", &[]),
        "notifications" => catalog_text(language, "a2ui.icon.notifications", &[]),
        "notificationsOff" => catalog_text(language, "a2ui.icon.notificationsOff", &[]),
        "pause" => catalog_text(language, "a2ui.icon.pause", &[]),
        "payment" => catalog_text(language, "a2ui.icon.payment", &[]),
        "person" => catalog_text(language, "a2ui.icon.person", &[]),
        "phone" => catalog_text(language, "a2ui.icon.phone", &[]),
        "photo" => catalog_text(language, "a2ui.icon.photo", &[]),
        "play" => catalog_text(language, "a2ui.icon.play", &[]),
        "print" => catalog_text(language, "a2ui.icon.print", &[]),
        "priorityHigh" => catalog_text(language, "a2ui.icon.priorityHigh", &[]),
        "refresh" => catalog_text(language, "a2ui.icon.refresh", &[]),
        "search" => catalog_text(language, "a2ui.icon.search", &[]),
        "send" => catalog_text(language, "a2ui.icon.send", &[]),
        "settings" => catalog_text(language, "a2ui.icon.settings", &[]),
        "share" => catalog_text(language, "a2ui.icon.share", &[]),
        "shoppingCart" => catalog_text(language, "a2ui.icon.shoppingCart", &[]),
        "star" => catalog_text(language, "a2ui.icon.star", &[]),
        "starOff" => catalog_text(language, "a2ui.icon.starOff", &[]),
        "stop" => catalog_text(language, "a2ui.icon.stop", &[]),
        "upload" => catalog_text(language, "a2ui.icon.upload", &[]),
        "visibility" => catalog_text(language, "a2ui.icon.visibility", &[]),
        "visibilityOff" => catalog_text(language, "a2ui.icon.visibilityOff", &[]),
        "warning" => catalog_text(language, "a2ui.icon.warning", &[]),
        _ => name.into(),
    }
}

pub(super) fn icon_symbol(name: &str) -> String {
    let symbol = ICONS.iter().find(|(key, _)| *key == name).map(|(_, symbol)| *symbol);
    format!("symbol:sf/{}", symbol.unwrap_or(if name.is_empty() { UNKNOWN_ICON } else { name }))
}

pub(super) fn str_of(value: Option<&Dyn<String>>, model: &Json) -> String {
    resolve_string(value, model).unwrap_or_default()
}

pub(super) fn label_of(language: &str, node: &Node, model: &Json) -> String {
    node.walk()
        .into_iter()
        .map(|n| match &n.kind {
            NodeKind::Text { text, .. } => str_of(Some(text), model),
            NodeKind::Image { description, .. } => str_of(description.as_ref(), model),
            NodeKind::Icon { name } => icon_name(language, &str_of(Some(name), model)),
            _ => String::new(),
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn css_justify(justify: &str) -> &'static str {
    match justify {
        "center" => "center",
        "end" => "flex-end",
        "spaceBetween" => "space-between",
        "spaceAround" => "space-around",
        "spaceEvenly" => "space-evenly",
        _ => "flex-start",
    }
}

fn css_align(align: &str) -> &'static str {
    match align {
        "start" => "flex-start",
        "center" => "center",
        "end" => "flex-end",
        _ => "stretch",
    }
}

pub(super) fn layout(direction: &str, justify: Option<&str>, align: Option<&str>) -> LayoutView {
    let justify = justify.unwrap_or("start");
    LayoutView {
        direction: direction.into(),
        justify: css_justify(justify).into(),
        align: css_align(align.unwrap_or("stretch")).into(),
        gap: if DISTRIBUTED.contains(&justify) { 0.0 } else { 8.0 },
        scroll: false,
    }
}

fn trusted(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| MEDIA_ORIGINS.contains(&u.origin().ascii_serialization().as_str()))
}

pub(super) fn remote(media: MediaView) -> Vec<MediaView> {
    if !trusted(&media.url) {
        return vec![];
    }
    let poster = if trusted(&media.poster) { media.poster.clone() } else { String::new() };
    vec![MediaView { poster, ..media }]
}

pub(super) fn date_type(date: bool, time: bool) -> &'static str {
    match (date, time) {
        (true, true) => "datetime-local",
        (false, true) => "time",
        _ => "date",
    }
}

pub(super) fn fit_examples(language: &str) -> [(String, f64); 3] {
    [
        (catalog_text(language, "a2ui.fit.skill", &[]), 8.0),
        (catalog_text(language, "a2ui.fit.experience", &[]), 6.5),
        (catalog_text(language, "a2ui.fit.domain", &[]), 5.0),
    ]
}

pub(super) fn date_field_name(language: &str, kind: &str) -> String {
    match kind {
        "time" => catalog_text(language, "a2ui.date.time", &[]),
        "datetime-local" => catalog_text(language, "a2ui.date.datetime", &[]),
        _ => catalog_text(language, "a2ui.date.date", &[]),
    }
}

pub(super) fn field_type(variant: &str) -> &'static str {
    match variant {
        "number" => "number",
        "obscured" => "password",
        _ => "text",
    }
}
