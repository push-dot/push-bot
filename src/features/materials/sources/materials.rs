use exact_runner::Value as Answer;
use serde_json::{json, Value};

use super::shape::{detail as detail_shape, kind_of};
use super::stage::Staged;
use crate::features::bots::palette_of;
use crate::features::materials::api::{bot_ref, detail as detail_of, link_key, link_kind};
use crate::features::materials::api::{delete_material, get_bots, get_material, post_link, restore_material};
use crate::shared::api::contract::{BotKind, Material};

use super::one;
use crate::app::steps::{Fetched, Steps};
use crate::features::materials::{delete_copy, detail_view};
use crate::shapes;
use crate::shapes::ContractValue;
use crate::shared::api::errors::{malformed_failure, ApiFailure, ErrorKind};
use crate::shared::infra::language::{app_language, app_text};
use crate::shared::utils::links::posting_links;

type Reply = Result<Answer, ApiFailure>;

fn answer(v: impl ContractValue) -> Reply {
    Ok(v.to_value())
}

fn refused() -> Steps {
    Steps::new(vec![], |_, _, _, _| Err(malformed_failure(0)))
}

fn reply(ok: bool, error: &str) -> Reply {
    answer(shapes::ReplyHome { ok, error: error.into() })
}

fn call(fetch: crate::app::steps::Fetch, then: impl FnOnce(&mut crate::app::App, &exact_runner::Store, f64, Fetched) -> Reply + Send + 'static) -> Steps {
    Steps::new(vec![fetch], move |app, store, now, got| then(app, store, now, one(got)))
}

fn send(fetch: crate::app::steps::Fetch, then: impl FnOnce(Fetched) -> Reply + Send + 'static) -> Steps {
    call(fetch, move |_, _, _, got| then(got))
}

pub fn detail(kind: &str, id: &str) -> Steps {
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
                detail_view(app_language(app), Some(d), kind, &id, &local, &url, &posting.map(|p| p.app).unwrap_or_default())
            }
            None => detail_view(app_language(app), None, kind, &id, &local, "", ""),
        };
        answer(detail_shape(&view))
    })
}

pub fn remove(kind: &str, id: &str, title: &str) -> Steps {
    let Some(kind) = kind_of(kind) else { return refused() };
    let title = title.to_string();
    call(delete_material(kind, id), move |app, _, _, got| {
        let failed = delete_copy(app_language(app), kind, &title).failed;
        match got {
            Ok(_) => reply(true, ""),
            Err(f) if f.kind == ErrorKind::Conflict => reply(false, &app_text(app, "materials.cited", &[])),
            Err(_) => reply(false, &failed),
        }
    })
}

pub fn restore(kind: &str, id: &str) -> Steps {
    let Some(kind) = kind_of(kind) else { return refused() };
    call(restore_material(kind, id), |app, _, _, got| match got {
        Ok(_) => reply(true, ""),
        Err(_) => reply(false, &app_text(app, "materials.restore.failedShort", &[])),
    })
}

pub fn add_link(url: &str, kind: &str) -> Steps {
    let mut body = json!({ "url": url, "aiRead": true });
    if !kind.is_empty() {
        body["kind"] = json!(kind);
    }
    call(post_link(body), |app, _, _, got| {
        let ok = got.is_ok();
        answer(shapes::LinkReply {
            ok,
            error: if ok { String::new() } else { app_text(app, "materials.link.addFailed", &[]) },
        })
    })
}

pub fn link_draft(typed: &str, picked: &str) -> Steps {
    let draft = crate::features::materials::link_draft(typed, link_kind(Some(picked)));
    let draft = shapes::LinkDraft {
        full: draft.full,
        kind: if picked.is_empty() {
            draft.kind.map(link_key).unwrap_or_default().into()
        } else {
            picked.into()
        },
        valid: draft.valid,
    };
    Steps::new(vec![], move |_, _, _, _| answer(draft))
}

pub fn title_info(text: &str) -> Steps {
    let info = crate::features::materials::title_info(text);
    let info = shapes::TitleInfo {
        count: info.count as f64,
        over: info.over,
    };
    Steps::new(vec![], move |_, _, _, _| answer(info))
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

pub fn bot_choices() -> Steps {
    send(get_bots(), |got| {
        got.map(|bots| {
            let list: Vec<shapes::BotChoice> = bots.as_ref().and_then(Value::as_array).into_iter().flatten().filter_map(choice).collect();
            ContractValue::to_value(&list)
        })
    })
}

pub fn stage(bot_id: &str, kind: &str, id: &str, title: &str) -> Steps {
    let (bot_id, staged) = (
        bot_id.to_string(),
        Staged {
            kind: kind.into(),
            id: id.into(),
            title: title.into(),
            file: None,
            scan: None,
        },
    );
    Steps::new(vec![], move |app, _, _, _| {
        app.library().stage.stage(&bot_id, staged);
        answer(shapes::StageReply {
            ok: true,
            error: String::new(),
        })
    })
}
