use serde_json::{json, Value};

use super::shape::{detail as detail_shape, kind_of};
use super::stage::Staged;
use crate::features::bots::palette_of;
use crate::features::materials::api::{answer, call, delete_material, get_bots, get_material, now, post_link, restore_material, send, Once};
use crate::features::materials::api::{bot_ref, detail as detail_of, link_key, link_kind};
use crate::features::materials::constants::ADD_LINK_FAILED;
use crate::shared::api::contract::{BotKind, Material};

use crate::app::flow::Reply;
use crate::features::materials::{delete_copy, detail_view, CITED, RESTORE_FAILED};
use crate::shapes;
use crate::shared::api::errors::{malformed_failure, ErrorKind};
use crate::shared::utils::links::posting_links;

fn refused() -> Once {
    Once::refused(malformed_failure(0))
}

fn reply(ok: bool, error: &str) -> Reply {
    answer(shapes::ReplyHome { ok, error: error.into() })
}

pub fn detail(kind: &str, id: &str) -> Once {
    let Some(kind) = kind_of(kind) else { return refused() };
    let id = id.to_string();
    call(get_material(kind, &id), move |app, store, now, got| {
        let local = app.time_zone(store).at(now);
        let found = got.ok().flatten().as_ref().and_then(detail_of);
        let view = match &found {
            Some(d) => {
                let posting = matches!(d.material, Material::Posting { .. }).then(|| posting_links(d.material.id()));
                let url = match &d.material {
                    Material::Link { url, .. } => url.clone(),
                    _ => posting.as_ref().map(|p| p.web.clone()).unwrap_or_default(),
                };
                detail_view(Some(d), kind, &id, &local, &url, &posting.map(|p| p.app).unwrap_or_default())
            }
            None => detail_view(None, kind, &id, &local, "", ""),
        };
        answer(detail_shape(&view))
    })
}

pub fn remove(kind: &str, id: &str, title: &str) -> Once {
    let Some(kind) = kind_of(kind) else { return refused() };
    let failed = delete_copy(kind, title).failed;
    send(delete_material(kind, id), move |got| match got {
        Ok(_) => reply(true, ""),
        Err(f) if f.kind == ErrorKind::Conflict => reply(false, CITED),
        Err(_) => reply(false, &failed),
    })
}

pub fn restore(kind: &str, id: &str) -> Once {
    let Some(kind) = kind_of(kind) else { return refused() };
    send(restore_material(kind, id), |got| match got {
        Ok(_) => reply(true, ""),
        Err(_) => reply(false, RESTORE_FAILED),
    })
}

pub fn add_link(url: &str, kind: &str) -> Once {
    let mut body = json!({ "url": url, "aiRead": true });
    if !kind.is_empty() {
        body["kind"] = json!(kind);
    }
    send(post_link(body), |got| {
        let ok = got.is_ok();
        answer(shapes::LinkReply {
            ok,
            error: if ok { "" } else { ADD_LINK_FAILED }.into(),
        })
    })
}

pub fn link_draft(typed: &str, picked: &str) -> Once {
    let draft = crate::features::materials::link_draft(typed, link_kind(Some(picked)));
    now(shapes::LinkDraft {
        full: draft.full,
        kind: if picked.is_empty() {
            draft.kind.map(link_key).unwrap_or_default().into()
        } else {
            picked.into()
        },
        valid: draft.valid,
    })
}

pub fn title_info(text: &str) -> Once {
    let info = crate::features::materials::title_info(text);
    now(shapes::TitleInfo {
        count: info.count as f64,
        over: info.over,
    })
}

fn choice(bot: &Value) -> Option<shapes::BotChoice> {
    let b = bot_ref(bot)?;
    let push = b.kind == BotKind::Push;
    let palette = palette_of(if push { None } else { b.color });
    Some(shapes::BotChoice {
        id: if push { "push".into() } else { b.id },
        name: b.display_name,
        kind: bot["kind"].as_str().unwrap_or_default().into(),
        color: bot["color"].as_str().unwrap_or_default().into(),
        body: palette.body.into(),
        fold_dark: palette.fold_dark.into(),
        fold_light: palette.fold_light.into(),
    })
}

pub fn bot_choices() -> Once {
    send(get_bots(), |got| {
        Reply::Answer(got.map(|bots| {
            let list: Vec<shapes::BotChoice> = bots.as_ref().and_then(Value::as_array).into_iter().flatten().filter_map(choice).collect();
            shapes::ContractValue::to_value(&list)
        }))
    })
}

pub fn stage(bot_id: &str, kind: &str, id: &str, title: &str) -> Once {
    let (bot_id, staged) = (
        bot_id.to_string(),
        Staged {
            kind: kind.into(),
            id: id.into(),
            title: title.into(),
            file: None,
        },
    );
    Once::with(move |app| {
        app.library().stage.stage(&bot_id, staged);
        answer(shapes::StageReply {
            ok: true,
            error: String::new(),
        })
    })
}
