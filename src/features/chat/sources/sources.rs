use exact_runner::{DataError, Store, Value};
use serde_json::Value as Json;

use super::attach::Attach;
use super::owned::{owned, ChatFlow};
use super::sweep::next_delete;
use super::{FileLine, FilePreview};
use crate::app::flow::{Got, Next, Reply};
use crate::app::steps::{Fetch, Fetched, Steps};
use crate::app::App;
use crate::features::auth::failed as data_failed;
use crate::features::chat::api as wire;
use crate::features::chat::api::{
    bookmarks, documents, get_billing, get_bot, get_change, get_consents, get_hub_profile, get_links, get_matches, need_fetch, post_profile, post_undo,
    read_change,
};
use crate::features::chat::constants::{LIST_LIMIT, MENTION_BOOKMARK_LIMIT, MENTION_FRESH_MS, OPTIONAL_KEYS, REPORT_NOTE_LIMIT};
use crate::features::chat::{
    change_view, copied_link, doc_choices, filter_mentions, first_mention, insert_mention, items_of, mention_empty, mention_groups, mention_query,
    pick_sections, picked_of, quick_start_of, quick_starts_for, start_of, with_material, MentionGroup, MentionKind, MentionSources, QsInput, QsItem, QsSources,
    ReportReason, HUB_DOC_ID, NEEDS,
};
use crate::features::chat::{credit_banner, header_of, refusal_cleared, review_view, spoken_name, ReviewKind, ReviewLine, ReviewSign};
use crate::features::files::{refusal_of, Picked, UploadPurpose};
use crate::features::materials::Staged;
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::{list, number, text as read_text, transfer_notice, TransferNotice};
use crate::shared::api::contract::BotKind;
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::infra::language::{app_language, app_text};
use crate::shared::infra::secret::{dismiss_transfer_notice, transfer_notice_dismissed};
use crate::shared::utils::links::posting_links;
use crate::shared::utils::names::display_name;

pub const SOURCES: [&str; 64] = [
    "chatLocal",
    "chatPlaceholder",
    "chatVaultRequest",
    "chatVaultFetchRequest",
    "chatVaultSubmit",
    "chatVaultCancel",
    "chatVaultUse",
    "chatVaultPending",
    "chatMentionAt",
    "chatMentionLists",
    "chatQuickStart",
    "chatQuickStartSend",
    "chatThread",
    "chatSend",
    "chatResend",
    "chatConsentDeclined",
    "dismissTransferNotice",
    "chatRetryAnswer",
    "chatReconnectTick",
    "chatReread",
    "chatWriteDiagnostics",
    "chatAnswer",
    "chatHandover",
    "chatEvidenceAnswer",
    "chatCardEdit",
    "chatFlush",
    "chatStop",
    "chatClear",
    "chatGrant",
    "chatOlder",
    "chatMarked",
    "chatReadClipboard",
    "chatBot",
    "chatCredits",
    "chatConsent",
    "chatMatches",
    "chatStaged",
    "chatUnstage",
    "chatNoticeSeen",
    "chatReturnedSeen",
    "chatDraft",
    "chatSaveDraft",
    "chatChips",
    "chatQuick",
    "chatQuickCached",
    "chatQuickWarm",
    "chatCopiedLink",
    "chatMentions",
    "chatMention",
    "chatAttach",
    "chatPostingLink",
    "chatPickList",
    "chatConvert",
    "chatChangeOpen",
    "chatChange",
    "chatReport",
    "chatDraftAdd",
    "chatDraftTake",
    "chatOpenReview",
    "chatReview",
    "chatOpenFile",
    "chatFile",
    "profileChanges",
    "undoProfileChange",
];

type Started = Option<Result<super::owned::Started, DataError>>;

fn text(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn flag(args: &[Value], at: usize) -> bool {
    args.get(at).and_then(Value::as_bool).unwrap_or_default()
}

struct Unstage {
    bot: String,
    key: String,
}

impl ChatFlow for Unstage {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if got == Got::Start {
            app.library().stage.unstage(&self.bot, |a| staged_key(a) == self.key);
        }
        next_delete(app).unwrap_or_else(|| Next::Done(Reply::Answer(Ok(shapes::DoneShapes { ok: true }.to_value()))))
    }
}

fn now_value(value: impl ContractValue) -> Started {
    super::owned::now(value.to_value())
}

fn flow(f: impl ChatFlow + 'static) -> Started {
    super::owned::owned(f)
}

fn needs_of(key: &str) -> &'static [&'static str] {
    NEEDS.iter().find(|(k, _)| *k == key).map_or(&[], |(_, needs)| needs)
}

fn sources_of(key: &str, got: &[Fetched]) -> Result<QsSources, ApiFailure> {
    let needs = needs_of(key);
    if !needs.is_empty() && got.iter().all(Result::is_err) && !OPTIONAL_KEYS.contains(&key) {
        return Err(got.iter().find_map(|g| g.clone().err()).expect("a failure"));
    }
    let mut s = QsSources::default();
    for (need, fetched) in needs.iter().zip(got) {
        let Ok(v) = fetched else { continue };
        let v = v.clone().unwrap_or_default();
        match *need {
            "bookmarks" => s.bookmarks = Some(list(Some(&v), wire::posting)),
            "recent" => s.recent = Some(list(Some(&v), wire::posting)),
            "applications" => s.applications = Some(list(Some(&v), |a| Some(crate::features::applications::application(a)))),
            "offers" => s.offers = Some(list(Some(&v), wire::offer)),
            "follows" => s.follows = Some(list(Some(&v), wire::person)),
            _ => s.profile = wire::profile(&v),
        }
    }
    Ok(s)
}

fn qs_item(i: &QsItem) -> shapes::QsItem {
    shapes::QsItem {
        id: i.id.clone(),
        over: i.over.clone(),
        title: i.title.clone(),
        sub: i.sub.clone(),
        meta: i.meta.clone(),
        body: i.body.clone(),
        badge: i.badge.clone(),
        solid: i.solid,
        mark: i.mark.clone(),
        mark_icon: i.mark_icon.clone(),
        color: i.color.clone(),
        seg: i.seg as f64,
        selected: i.selected,
    }
}

fn quick(app: &mut App, store: &Store, now: f64, bot: &str, key: &str, got: Vec<Fetched>) -> Result<Value, ApiFailure> {
    let language = app_language(app).to_string();
    let qs = quick_start_of(&language, key).expect("a sheet");
    let needs = needs_of(key).len();
    let (lists, docs) = got.split_at(needs.min(got.len()));
    let s = sources_of(key, lists)?;
    let docs = match docs.first() {
        Some(fetched) => {
            let v = fetched.clone()?.unwrap_or_default();
            doc_choices(&language, &list(Some(&v), wire::doc))
        }
        None => vec![],
    };
    let data = items_of(&language, key, &s, &app.time_zone(store).at(now));
    app.chat().quick.insert(format!("{bot}/{key}"), data.clone());
    let view = shapes::QuickView {
        loaded: true,
        failed: false,
        key: qs.key.into(),
        title: qs.title.into(),
        description: qs.description.into(),
        layout: qs.layout.into(),
        action: qs.action.into(),
        multi: qs.multi,
        list_label: qs.list_label.into(),
        doc_label: qs.doc_label.into(),
        custom: qs.custom.into(),
        segments: data.segments,
        empties: data.empties,
        items: data.items.iter().map(qs_item).collect(),
        docs: docs.into_iter().map(|(id, name)| shapes::QsDoc { id, name }).collect(),
    };
    app.chat().quick_views.insert(format!("{bot}/{key}"), view.clone());
    Ok(view.to_value())
}

pub fn quick_fetches(key: &str, with_docs: bool) -> Vec<Fetch> {
    let mut fetches: Vec<Fetch> = needs_of(key).iter().map(|n| need_fetch(n)).collect();
    if with_docs {
        fetches.push(documents());
    }
    fetches
}

fn mention_kind(kind: MentionKind) -> &'static str {
    match kind {
        MentionKind::Posting => "posting",
        MentionKind::File => "file",
        MentionKind::Link => "link",
    }
}

fn groups_shape(groups: &[MentionGroup]) -> Vec<shapes::MentionGroup> {
    groups
        .iter()
        .map(|g| shapes::MentionGroup {
            title: g.title.clone(),
            items: g
                .items
                .iter()
                .map(|m| shapes::MentionItem {
                    id: m.id.clone(),
                    kind: mention_kind(m.kind).into(),
                    title: m.title.clone(),
                    sub: m.sub.clone(),
                    mark: m.mark.clone(),
                    color: m.color.clone(),
                })
                .collect(),
        })
        .collect()
}

fn groups_of(groups: &[shapes::MentionGroup]) -> Vec<MentionGroup> {
    groups
        .iter()
        .map(|g| MentionGroup {
            title: g.title.clone(),
            items: g
                .items
                .iter()
                .map(|m| crate::features::chat::MentionItem {
                    id: m.id.clone(),
                    kind: match m.kind.as_str() {
                        "file" => MentionKind::File,
                        "link" => MentionKind::Link,
                        _ => MentionKind::Posting,
                    },
                    title: m.title.clone(),
                    sub: m.sub.clone(),
                    mark: m.mark.clone(),
                    color: m.color.clone(),
                })
                .collect(),
        })
        .collect()
}

fn mention_view(language: &str, groups: &[MentionGroup], query: &str) -> shapes::MentionView {
    let groups = filter_mentions(groups, query);
    shapes::MentionView {
        open: true,
        empty: if groups.is_empty() { mention_empty(language, query) } else { String::new() },
        first_id: first_mention(&groups, query).map(|m| m.id).unwrap_or_default(),
        groups: groups_shape(&groups),
    }
}

fn lists_view(groups: &[MentionGroup]) -> shapes::MentionView {
    shapes::MentionView {
        open: true,
        groups: groups_shape(groups),
        ..shapes::MentionView::default()
    }
}

fn closed_mentions() -> shapes::MentionView {
    shapes::MentionView::default()
}

fn review_sign(sign: ReviewSign) -> &'static str {
    match sign {
        ReviewSign::Plus => "+",
        ReviewSign::Minus => "-",
        ReviewSign::None => "",
    }
}

fn review_kind(kind: ReviewKind) -> &'static str {
    match kind {
        ReviewKind::Title => "title",
        ReviewKind::Headline => "headline",
        ReviewKind::Section => "section",
        ReviewKind::Role => "role",
        ReviewKind::Text => "text",
    }
}

fn review_page(language: &str, lines: &[ReviewLine]) -> shapes::ReviewPage {
    shapes::ReviewPage {
        title: crate::shared::utils::catalog::catalog_text(language, "chat.review.title", &[]),
        rows: review_view(language, lines)
            .into_iter()
            .map(|r| shapes::ReviewRow {
                key: r.key,
                kind: review_kind(r.row.kind).into(),
                sign: review_sign(r.row.sign).into(),
                parts: r
                    .row
                    .parts
                    .into_iter()
                    .map(|p| shapes::ReviewPart {
                        text: p.text,
                        strong: p.strong,
                    })
                    .collect(),
                text: r.text,
                date: r.row.date,
                pull: r.pull,
                label: r.label,
            })
            .collect(),
    }
}

fn change_state(got: &Fetched) -> Result<&'static str, ApiFailure> {
    match got {
        Ok(v) => Ok(if v.as_ref().and_then(|v| v.get("undone")).and_then(Json::as_bool).unwrap_or_default() {
            "done"
        } else {
            "open"
        }),
        Err(f) if f.kind == ErrorKind::NotFound => Ok("gone"),
        Err(f) => Err(f.clone()),
    }
}

fn answer(v: impl ContractValue) -> Result<Value, ApiFailure> {
    Ok(v.to_value())
}

fn staged_key(a: &Staged) -> String {
    format!("{}-{}", a.kind, a.id)
}

pub fn start(app: &mut App, _store: &mut Store, source: &str, args: &[Value]) -> Started {
    if let Some(started) = super::core::start(app, _store, source, args) {
        return Some(started);
    }
    if let Some(started) = super::vault::start(app, source, args) {
        return Some(started);
    }
    let bot = text(args, 0);
    match source {
        "chatLocal" => {
            let language = app_language(app).to_string();
            let now = crate::app::runtime::now(_store);
            let diagnostics_pending = app.startup.send_dirty;
            let s = app.chat().sessions.of(&bot);
            let mut view = s.view(&language, now, "");
            view.diagnostics_pending = diagnostics_pending;
            view.last_event_at = s.state.liveness.last_event_at;
            view.last_byte_at = s.state.liveness.last_byte_at;
            now_value(view)
        }
        "chatPlaceholder" => {
            let name = app.chat().bot_name(&bot).unwrap_or("").to_string();
            let text = if name.is_empty() {
                String::new()
            } else {
                app_text(app, "chat.header.placeholder", &[("name", &spoken_name(&name))])
            };
            now_value(shapes::ChatPlaceholder { text })
        }
        "chatBot" => flow(Steps::new(vec![get_bot(&bot)], move |app, _, _, mut got| {
            let bot_id = bot.clone();
            let detail = got.remove(0)?.unwrap_or_default();
            let bot = crate::shared::api::contract::read::bot_detail(&detail).ok_or_else(|| crate::shared::api::errors::malformed_failure(200))?;
            app.chat().remember_bot(&bot_id, &bot.bot.display_name);
            let h = header_of(app_language(app), &bot);
            answer(shapes::ChatHeader {
                name: h.name,
                kind: if h.kind == BotKind::Push { "push" } else { "company" }.into(),
                body: h.palette.body.into(),
                bubble_ink: h.bubble_ink,
                bot_ink: h.bot_ink,
                chip_ink: h.chip_ink,
                fold_dark: h.palette.fold_dark.into(),
                fold_light: h.palette.fold_light.into(),
                profile_label: h.profile_label,
                placeholder: h.placeholder,
                clear_title: h.clear_title,
                delete_title: h.delete_title,
                greeting: h.greeting,
            })
        })),
        "chatCredits" => {
            let refused = flag(args, 1);
            flow(Steps::new(vec![get_billing()], move |app, store, _, mut got| {
                let billing = wire::billing(&got.remove(0)?.unwrap_or_default());
                let language = app_language(app).to_string();
                let zone = app.time_zone(store);
                let chat = app.chat();
                if !refused {
                    chat.refused_at.remove(&bot);
                } else if !chat.refused_at.contains_key(&bot) {
                    chat.refused_at.insert(bot.clone(), billing.clone());
                }
                let cleared = chat.refused_at.get(&bot).is_some_and(|at| refusal_cleared(at, &billing));
                let banner = credit_banner(&language, &billing, zone);
                answer(shapes::CreditBanner {
                    spent: banner.spent,
                    text: banner.text,
                    label: banner.label,
                    cleared,
                })
            }))
        }
        "chatConsent" => flow(Steps::new(vec![get_consents()], |app, store, _, mut got| {
            let consents = got.remove(0)?.unwrap_or_default();
            let notice = transfer_notice(&consents);
            let updated = notice == TransferNotice::Updated;
            let off = match notice {
                TransferNotice::None => false,
                TransferNotice::Required => true,
                TransferNotice::Updated => !transfer_notice_dismissed(store),
            };
            answer(shapes::ConsentState { off, updated })
        })),
        "dismissTransferNotice" => {
            dismiss_transfer_notice(_store);
            now_value(shapes::DoneShapes { ok: true })
        }
        "chatMatches" => flow(Steps::new(vec![get_matches(&bot, &text(args, 1))], |_, _, _, mut got| {
            let m = got.remove(0)?.unwrap_or_default();
            answer(shapes::Matches {
                total: number(&m, "total"),
                items: list(m.get("items"), |i| {
                    Some(shapes::Match {
                        message_id: read_text(i, "messageId"),
                        turn_id: read_text(i, "turnId"),
                        at: read_text(i, "at"),
                    })
                }),
            })
        })),
        "chatReport" => {
            let message_id = text(args, 1);
            let reason = text(args, 2);
            let note = text(args, 3);
            match ReportReason::of(&reason) {
                Some(reason) if note.chars().count() <= REPORT_NOTE_LIMIT => {
                    let reason = reason.as_str();
                    flow(Steps::new(vec![wire::report_message(&message_id, &bot, reason, &note)], |_, _, _, got| {
                        Ok(match got.into_iter().next().unwrap_or(Ok(None)) {
                            Ok(v) => shapes::ReportReply {
                                ok: true,
                                error: String::new(),
                                id: v.as_ref().and_then(|v| v.get("id")).and_then(Json::as_str).unwrap_or_default().into(),
                            },
                            Err(_) => shapes::ReportReply {
                                ok: false,
                                error: String::new(),
                                id: String::new(),
                            },
                        }
                        .to_value())
                    }))
                }
                _ => now_value(shapes::ReportReply {
                    ok: false,
                    error: String::new(),
                    id: String::new(),
                }),
            }
        }
        "chatStaged" => {
            let items = app
                .library()
                .stage
                .peek(&bot)
                .iter()
                .map(|a| shapes::StagedItem {
                    key: staged_key(a),
                    title: display_name(&a.title).into(),
                })
                .collect();
            now_value(shapes::Staged { items })
        }
        "chatDraft" => flow(super::kept::Field::read(&bot)),
        "chatSaveDraft" => flow(super::kept::Field::save(&bot, text(args, 1))),
        "chatReturnedSeen" => {
            let seq = args.get(1).and_then(Value::as_number).unwrap_or_default();
            flow(super::kept::Field::seen(&bot, seq, text(args, 2)))
        }
        "chatNoticeSeen" => {
            let seq = args.get(1).and_then(Value::as_number).unwrap_or_default();
            let s = app.chat().sessions.of(&bot);
            if s.notice_seq == seq {
                s.notice.clear();
            }
            now_value(shapes::DoneShapes { ok: true })
        }
        "chatUnstage" => {
            let key = text(args, 1);
            flow(Unstage { bot: bot.clone(), key })
        }
        "chatChips" => now_value(shapes::Chips {
            items: quick_starts_for(app_language(app), &bot)
                .into_iter()
                .map(|q| shapes::Chip {
                    key: q.key.into(),
                    label: q.label.into(),
                    icon: q.icon.into(),
                    instant: q.instant,
                })
                .collect(),
        }),
        "chatQuick" => {
            let key = text(args, 1);
            match quick_start_of(app_language(app), &key).filter(|q| !q.instant) {
                None => now_value(shapes::QuickView {
                    failed: true,
                    ..Default::default()
                }),
                Some(qs) => flow(
                    Steps::new(quick_fetches(&key, !qs.doc_label.is_empty()), move |app, store, now, got| {
                        quick(app, store, now, &bot, &key, got)
                    })
                    .parallel(),
                ),
            }
        }
        "chatQuickCached" => {
            let key = text(args, 1);
            match app.chat().quick_views.get(&format!("{bot}/{key}")).cloned() {
                Some(view) => now_value(view),
                None => match quick_start_of(app_language(app), &key).filter(|q| !q.instant) {
                    None => now_value(shapes::QuickView {
                        failed: true,
                        ..Default::default()
                    }),
                    Some(qs) => flow(
                        Steps::new(quick_fetches(&key, !qs.doc_label.is_empty()), move |app, store, now, got| {
                            quick(app, store, now, &bot, &key, got)
                        })
                        .parallel(),
                    ),
                },
            }
        }
        "chatQuickWarm" => {
            let key = text(args, 1);
            match quick_start_of(app_language(app), &key).filter(|q| !q.instant) {
                None => now_value(shapes::DoneShapes { ok: false }),
                Some(qs) => {
                    let warm_key = key.clone();
                    flow(
                        Steps::new(quick_fetches(&key, !qs.doc_label.is_empty()), move |app, store, now, got| {
                            let ok = quick(app, store, now, &bot, &warm_key, got).is_ok();
                            Ok(shapes::DoneShapes { ok }.to_value())
                        })
                        .parallel(),
                    )
                }
            }
        }
        "chatReadClipboard" => flow(ReadClipboard {
            bot,
            link: quick_start_of(app_language(app), &text(args, 1)).is_some_and(|q| q.layout == "link"),
            id: 0,
            pasted: args.get(2).and_then(Value::as_str).map(str::to_string),
        }),
        "chatCopiedLink" => flow(CopiedLink { bot }),
        "chatMentionAt" => {
            let query = mention_query(&bot);
            now_value(shapes::MentionAt {
                open: query.is_some(),
                query: query.unwrap_or_default(),
            })
        }
        "chatMentionLists" => flow(Mentions {
            steps: None,
            waiting: None,
            reading: None,
        }),
        "chatMentions" => {
            let lists = args.get(1).and_then(shapes::MentionView::from_value).unwrap_or_default();
            now_value(if lists.open {
                mention_view(app_language(app), &groups_of(&lists.groups), &bot)
            } else {
                closed_mentions()
            })
        }
        "chatMention" => {
            let (kind, id, title) = (text(args, 1), text(args, 2), text(args, 3));
            if kind == "posting" {
                app.library().stage.stage(
                    &bot,
                    Staged {
                        kind,
                        id,
                        title: title.clone(),
                        file: None,
                        scan: None,
                    },
                );
            }
            now_value(shapes::Mentioned {
                draft: insert_mention(&text(args, 4), &title),
            })
        }
        "chatAttach" => {
            let picked = Picked {
                path: text(args, 1),
                name: text(args, 2),
                mime_type: text(args, 3),
                size: args.get(4).and_then(Value::as_number).unwrap_or_default(),
            };
            flow(Attach::new(bot.clone(), picked))
        }
        "chatPostingLink" => {
            let links = posting_links(&bot);
            now_value(shapes::PostingLink {
                app_url: links.app,
                web_url: links.web,
            })
        }
        "chatPickList" => flow(
            Steps::new(vec![documents(), bookmarks(LIST_LIMIT)], |app, store, now, got| {
                let ok = |i: usize| got.get(i).and_then(|g| g.clone().ok()).flatten().unwrap_or_default();
                let sections = pick_sections(
                    app_language(app),
                    &list(Some(&ok(0)), wire::pick_doc),
                    &list(Some(&ok(1)), wire::pick_posting),
                    &app.time_zone(store).at(now),
                );
                answer(shapes::PickView {
                    sections: sections
                        .into_iter()
                        .map(|s| shapes::PickSection {
                            title: s.title,
                            rows: s
                                .rows
                                .into_iter()
                                .map(|r| shapes::PickRow {
                                    id: r.id,
                                    title: r.title,
                                    meta: r.meta,
                                    notice: r.notice,
                                })
                                .collect(),
                        })
                        .collect(),
                })
            })
            .parallel(),
        ),
        "chatConvert" => flow(Steps::new(vec![post_profile(&bot)], |_, _, _, mut got| {
            let made = got
                .remove(0)
                .ok()
                .flatten()
                .and_then(|m| m.get("documentId").and_then(Json::as_str).map(str::to_string))
                .unwrap_or_default();
            answer(shapes::Converted {
                ok: !made.is_empty(),
                document_id: made,
            })
        })),
        "chatChangeOpen" => {
            app.chat().changing.insert(bot, text(args, 1));
            now_value(shapes::DoneShapes { ok: true })
        }
        "chatChange" => {
            let step = text(args, 1);
            let fetches = match step.as_str() {
                "docs" => vec![documents()],
                "bookmarks" => vec![bookmarks(LIST_LIMIT)],
                _ => vec![],
            };
            flow(Steps::new(fetches, move |app, store, now, got| {
                let ok = got.first().and_then(|g| g.clone().ok()).flatten().unwrap_or_default();
                let (docs, postings) = match step.as_str() {
                    "docs" => (list(Some(&ok), wire::pick_doc), vec![]),
                    "bookmarks" => (vec![], list(Some(&ok), wire::pick_posting)),
                    _ => (vec![], vec![]),
                };
                let language = app_language(app).to_string();
                let local = app.time_zone(store).at(now);
                let label = app.chat().changing.get(&bot).cloned().unwrap_or_default();
                let v = change_view(&language, &step, &label, &docs, &postings, &local);
                answer(shapes::ChangeSheetView {
                    title: v.title,
                    message: v.message,
                    rows: v
                        .rows
                        .into_iter()
                        .map(|r| shapes::ChangeRow {
                            id: r.id,
                            label: r.label,
                            sub: r.sub,
                            chevron: r.chevron,
                        })
                        .collect(),
                    more: v.more,
                })
            }))
        }
        "chatDraftAdd" => {
            app.chat().drafts.entry(bot).or_default().push(text(args, 1));
            now_value(shapes::Mentioned { draft: String::new() })
        }
        "chatDraftTake" => {
            let texts = app.chat().drafts.remove(&bot).unwrap_or_default();
            now_value(shapes::Mentioned {
                draft: texts.iter().fold(text(args, 1), |draft, t| with_material(&draft, t)),
            })
        }
        "chatOpenReview" => {
            let lines = args.get(1).and_then(Vec::<shapes::ReviewLine>::from_value).unwrap_or_default();
            app.chat()
                .reviews
                .insert(bot, lines.into_iter().map(|l| ReviewLine { sign: l.sign, text: l.text }).collect());
            now_value(shapes::DoneShapes { ok: true })
        }
        "chatReview" => {
            let lines = app.chat().reviews.get(&bot).cloned().unwrap_or_default();
            now_value(review_page(app_language(app), &lines))
        }
        "chatOpenFile" => {
            let body = text(args, 1);
            let lines = args.get(2).and_then(Vec::<shapes::ChatFileLine>::from_value).unwrap_or_default();
            app.chat().file_previews.insert(
                bot,
                FilePreview {
                    text: body,
                    lines: lines.into_iter().map(|l| FileLine { sign: l.sign, text: l.text }).collect(),
                },
            );
            now_value(shapes::DoneShapes { ok: true })
        }
        "chatFile" => {
            let preview = app.chat().file_previews.get(&bot).cloned().unwrap_or_default();
            now_value(shapes::ChatFileView {
                text: preview.text,
                lines: preview.lines.into_iter().map(|l| shapes::ChatFileLine { sign: l.sign, text: l.text }).collect(),
            })
        }
        "profileChanges" => {
            let ids = args.first().and_then(Vec::<String>::from_value).unwrap_or_default();
            let fetches = ids.iter().map(|id| get_change(id)).collect();
            flow(
                Steps::new(fetches, move |_, _, _, got| {
                    answer(
                        ids.iter()
                            .zip(&got)
                            .map(|(id, g)| shapes::ChangeView {
                                id: id.clone(),
                                state: change_state(g).unwrap_or("open").into(),
                                error: String::new(),
                            })
                            .collect::<Vec<_>>(),
                    )
                })
                .parallel(),
            )
        }
        "undoProfileChange" => flow(Undo::new(&bot)),
        "chatQuickStart" => flow(quick_start_send(app, args)),
        _ => None,
    }
}

pub struct Mentions {
    steps: Option<Steps>,
    waiting: Option<u64>,
    reading: Option<u64>,
}

fn reading_answer(now: f64, mentions: &Option<super::Mentionable>, waiting: Option<u64>) -> Option<crate::app::flow::Next> {
    use super::Mentionable::{Failed, Reading, Ready};
    use crate::app::flow::{Need, Next};
    let fresh = |at: f64| now - at <= MENTION_FRESH_MS;
    match (mentions, waiting) {
        (Some(Ready { at, groups }), _) if waiting.is_some() || fresh(*at) => Some(Next::Done(Reply::Answer(answer(lists_view(groups))))),
        (Some(Reading { at, id }), _) if fresh(*at) && waiting.is_none_or(|w| w == *id) => Some(Next::Need(Need::Read(*id))),
        (Some(Failed { id }), Some(w)) if w == *id => Some(Next::Done(Reply::Answer(answer(closed_mentions())))),
        _ => None,
    }
}

impl ChatFlow for Mentions {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: crate::app::flow::Got) -> crate::app::flow::Next {
        use crate::app::flow::Next;
        if self.steps.is_none() {
            let chat = app.chat();
            if let Some(next) = reading_answer(now, &chat.mentions, self.waiting) {
                if let (Next::Need(_), Some(super::Mentionable::Reading { id, .. })) = (&next, &chat.mentions) {
                    self.waiting = Some(*id);
                }
                return next;
            }
            chat.reads += 1;
            let id = chat.reads;
            chat.mentions = Some(super::Mentionable::Reading { at: now, id });
            self.reading = Some(id);
            let started = now;
            self.steps = Some(
                Steps::new(
                    vec![bookmarks(MENTION_BOOKMARK_LIMIT), documents(), get_links()],
                    move |app, store, now, got| {
                        let ours = app.chat().mentions == Some(super::Mentionable::Reading { at: started, id });
                        if got.iter().all(Result::is_err) {
                            if ours {
                                app.chat().mentions = Some(super::Mentionable::Failed { id });
                            }
                            return answer(closed_mentions());
                        }
                        let ok = |i: usize| got.get(i).and_then(|g| g.clone().ok()).flatten().unwrap_or_default();
                        let src = MentionSources {
                            postings: list(Some(&ok(0)), wire::mention_posting),
                            docs: list(Some(&ok(1)), wire::mention_doc),
                            links: list(Some(&ok(2)), wire::mention_link),
                        };
                        let language = app_language(app).to_string();
                        let groups = mention_groups(&language, &src, now, app.time_zone(store));
                        if ours {
                            app.chat().mentions = Some(super::Mentionable::Ready {
                                at: started,
                                groups: groups.clone(),
                            });
                        }
                        answer(lists_view(&groups))
                    },
                )
                .parallel(),
            );
        }
        self.steps.as_mut().expect("asked").step(app, store, now, got)
    }

    fn cancel(&mut self, app: &mut App) {
        let chat = app.chat();
        if let (Some(id), Some(super::Mentionable::Reading { id: current, .. })) = (self.reading, &chat.mentions) {
            if id == *current {
                chat.mentions = None;
            }
        }
    }
}

pub struct ReadClipboard {
    bot: String,
    link: bool,
    id: u64,
    pasted: Option<String>,
}

impl ChatFlow for ReadClipboard {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: crate::app::flow::Got) -> crate::app::flow::Next {
        use crate::app::flow::{Got, Need, Next};
        let done = Next::Done(Reply::Answer(answer(shapes::DoneShapes { ok: true })));
        if got == Got::Start {
            let chat = app.chat();
            if !self.link {
                chat.copied.insert(self.bot.clone(), super::Copied::Read(String::new()));
                return done;
            }
            if let Some(text) = self.pasted.take() {
                chat.copied.insert(self.bot.clone(), super::Copied::Read(copied_link(&text)));
                return done;
            }
            chat.reads += 1;
            self.id = chat.reads;
            chat.copied.insert(self.bot.clone(), super::Copied::Reading(self.id));
            return Next::Need(Need::Native(crate::shared::infra::native::clipboard::read_text()));
        }
        let read = match got {
            Got::Native(outcome) => crate::shared::infra::native::clipboard::read_text_reply(&outcome)
                .map(|t| copied_link(&t))
                .unwrap_or_default(),
            _ => String::new(),
        };
        let ours = app.chat().copied.get(&self.bot) == Some(&super::Copied::Reading(self.id));
        if ours {
            app.chat().copied.insert(self.bot.clone(), super::Copied::Read(read));
        }
        done
    }

    fn cancel(&mut self, app: &mut App) {
        let chat = app.chat();
        if self.id != 0 && chat.copied.get(&self.bot) == Some(&super::Copied::Reading(self.id)) {
            chat.copied.remove(&self.bot);
        }
    }
}

pub struct CopiedLink {
    bot: String,
}

impl ChatFlow for CopiedLink {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, _got: crate::app::flow::Got) -> crate::app::flow::Next {
        use crate::app::flow::{Need, Next};
        let url = match app.chat().copied.get(&self.bot) {
            Some(super::Copied::Reading(id)) => return Next::Need(Need::Read(*id)),
            Some(super::Copied::Read(url)) => url.clone(),
            None => String::new(),
        };
        let label = crate::features::chat::without_scheme(&url).to_string();
        Next::Done(Reply::Answer(answer(shapes::CopiedLink { url, label })))
    }
}

pub struct Undo {
    id: String,
    reading: bool,
}

impl Undo {
    fn new(id: &str) -> Undo {
        Undo { id: id.into(), reading: false }
    }
}

impl ChatFlow for Undo {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: crate::app::flow::Got) -> crate::app::flow::Next {
        use crate::app::flow::{data_of, Got, Next};
        let view = |state: &str, error: &str| {
            Next::Done(Reply::Answer(answer(shapes::ChangeView {
                id: self.id.clone(),
                state: state.into(),
                error: error.into(),
            })))
        };
        if got == Got::Start {
            return post_undo(&self.id);
        }
        let result = data_of(got);
        if self.reading {
            return match change_state(&result) {
                Ok(state) => view(state, ""),
                Err(f) => Next::Done(Reply::Answer(Err(f))),
            };
        }
        match result {
            Ok(_) => view("done", ""),
            Err(f) if f.kind == ErrorKind::Conflict => {
                self.reading = true;
                read_change(&self.id)
            }
            Err(_) => view("open", &app_text(_app, "chat.error.tryLater", &[])),
        }
    }
}

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(answer) => answer.map_err(|f| data_failed(&f.message)),
        _ => Err(data_failed("not a chat answer")),
    }
}

pub struct QuickStartSend {
    bot: String,
    key: String,
    ids: Vec<String>,
    input: QsInput,
    doc_id: String,
    known: bool,
    go_seq: u64,
    steps: Option<Steps>,
}

fn split_list(text: &str) -> Vec<String> {
    if text.is_empty() {
        vec![]
    } else {
        text.split(',').map(str::to_string).collect()
    }
}

fn quick_start_send(app: &mut App, args: &[Value]) -> QuickStartSend {
    let go_seq = args.get(9).and_then(Value::as_number).map(|n| n as u64).unwrap_or(0);
    let (bot, key) = (text(args, 0), text(args, 1));
    let reads_hub = quick_start_of(app_language(app), &key).is_some_and(|q| q.reads_hub);
    let doc_id = Some(text(args, 6))
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| if reads_hub { HUB_DOC_ID.into() } else { String::new() });
    let known = app.chat().quick.contains_key(&format!("{bot}/{key}"));
    QuickStartSend {
        ids: split_list(&text(args, 2)),
        input: QsInput {
            url: text(args, 3),
            chips: split_list(&text(args, 4)),
            option: flag(args, 5),
            task: text(args, 7),
            custom: text(args, 8),
            ..QsInput::default()
        },
        bot,
        key,
        doc_id,
        known,
        go_seq,
        steps: None,
    }
}

impl ChatFlow for QuickStartSend {
    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn stale(&mut self, _app: &mut App, _now: f64) -> crate::app::flow::Next {
        crate::app::flow::Next::Done(Reply::Answer(answer(shapes::DoneShapes { ok: false })))
    }

    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: crate::app::flow::Got) -> crate::app::flow::Next {
        if self.steps.is_none() {
            let mut fetches = if self.known { vec![] } else { quick_fetches(&self.key, false) };
            let needs = fetches.len();
            if self.doc_id == HUB_DOC_ID {
                fetches.push(get_hub_profile());
            } else if !self.doc_id.is_empty() {
                fetches.push(documents());
            }
            let refresh = self.go_seq;
            let (bot, key, ids, doc_id, known) = (self.bot.clone(), self.key.clone(), self.ids.clone(), self.doc_id.clone(), self.known);
            let mut input = std::mem::take(&mut self.input);
            self.steps = Some(Steps::new(fetches, move |app, store, now, got| {
                let refused = || answer(shapes::DoneShapes { ok: false });
                let (lists, docs) = got.split_at(needs);
                let data = match known {
                    true => app.chat().quick.get(&format!("{bot}/{key}")).cloned().unwrap_or_default(),
                    false => match sources_of(&key, lists) {
                        Ok(s) => items_of(app_language(app), &key, &s, &app.unwatched_time_zone().at(now)),
                        Err(_) => return refused(),
                    },
                };
                input.picked = picked_of(&data.items, &ids);
                if doc_id == HUB_DOC_ID {
                    input.document_id = docs
                        .first()
                        .and_then(|d| d.clone().ok().flatten())
                        .and_then(|v| v.get(0).and_then(|d| d.get("id")).and_then(Json::as_str).map(str::to_string))
                        .unwrap_or_default();
                    input.doc = app_text(app, "chat.quickStart.hubDoc", &[]);
                } else if !doc_id.is_empty() {
                    let Ok(listed) = docs.first().cloned().unwrap_or(Ok(None)) else {
                        return refused();
                    };
                    let found = doc_choices(app_language(app), &list(listed.as_ref(), wire::doc))
                        .into_iter()
                        .find(|(id, _)| *id == doc_id);
                    input.doc = found.as_ref().map(|(_, name)| name.clone()).unwrap_or_default();
                    input.document_id = found.map(|(id, _)| id).unwrap_or_default();
                }
                let Some(sent) = start_of(app_language(app), &key, &input) else {
                    return refused();
                };
                let upload_key = super::core::upload_key(app, store, &bot);
                let mut body = super::core::outgoing(app, &bot, &sent.message, Some((sent.intent, sent.document_id)));
                body.upload_key = upload_key;
                body.key = app.auth.key(store);
                let ready_key = format!("{bot}/{key}/{refresh}");
                app.chat().quick_ready.insert(ready_key, body);
                answer(shapes::DoneShapes { ok: true })
            }));
        }
        self.steps.as_mut().expect("asked").step(app, store, now, got)
    }
}
