use super::attach::Attach;
use super::clipboard::{ClipboardText, ReadClipboard};
use super::owned::ChatFlow;
use super::{core, Copied, FileLine, FilePreview, Mentionable};
use crate::app::flow::Reply;
use crate::app::steps::Steps;
use crate::app::App;
use crate::features::auth::failed as data_failed;
use crate::features::chat::api as wire;
use crate::features::chat::api::{bookmarks, documents, get_billing, get_bot, get_change, get_consents, get_matches, post_profile};
use crate::features::chat::constants::{LIST_LIMIT, REPORT_NOTE_LIMIT};
use crate::features::chat::{change_view, insert_mention, mention_query, pick_sections, quick_start_of, quick_starts_for, with_material, ReportReason};
use crate::features::chat::{credit_banner, header_of, refusal_cleared, spoken_name, ReviewLine};
use crate::features::files::Picked;
use crate::features::materials::Staged;
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::{list, number, text as read_text, transfer_notice, update_offered, TransferNotice};
use crate::shared::api::contract::BotKind;
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::language::{app_language, app_text};
use crate::shared::infra::secret::transfer_notice_dismissed;
use crate::shared::utils::constants::{AI_NOTICE_FIRST, AI_NOTICE_NEWEST};
use crate::shared::utils::links::posting_links;
use crate::shared::utils::names::display_name;
use exact_runner::{DataError, Store, Value};
use serde_json::Value as Json;

mod quick;
use quick::{quick, quick_fetches, quick_start_send};
mod mentions;
use mentions::{closed_mentions, groups_of, mention_view, Mentions};
mod review;
use review::{change_state, review_page};
mod undo;
use undo::{CopiedLink, Undo, Unstage};

pub const SOURCES: [&str; 65] = [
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
    "chatClipboardText",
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

fn now_value(value: impl ContractValue) -> Started {
    super::owned::now(value.to_value())
}

fn flow(f: impl ChatFlow + 'static) -> Started {
    super::owned::owned(f)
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
            now_value(view)
        }
        "chatPlaceholder" => {
            let name = app.chat().bot_name(&bot).unwrap_or("").to_string();
            let text = if name.is_empty() {
                String::new()
            } else {
                app_text(app, "chat.header.placeholder", &[("name", &spoken_name(&name))])
            };
            now_value(shapes::ChatPlaceholder { text, listed: name })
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
                unread: bot.bot.unread,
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
            let offered = notice == TransferNotice::None && update_offered(&consents) && !transfer_notice_dismissed(store, AI_NOTICE_NEWEST);
            let updated = notice == TransferNotice::Updated || offered;
            let off = match notice {
                TransferNotice::None => offered,
                TransferNotice::Required => true,
                TransferNotice::Updated => !transfer_notice_dismissed(store, AI_NOTICE_FIRST),
            };
            answer(shapes::ConsentState { off, updated })
        })),
        "dismissTransferNotice" => flow(super::thread::DismissNotice::new()),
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
        "chatClipboardText" => flow(ClipboardText),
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

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(answer) => answer.map_err(|f| data_failed(&f.message)),
        _ => Err(data_failed("not a chat answer")),
    }
}
