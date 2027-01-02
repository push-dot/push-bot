use super::super::owned::ChatFlow;
use super::answer;
use crate::app::flow::Reply;
use crate::app::steps::Steps;
use crate::app::App;
use crate::features::chat::api as wire;
use crate::features::chat::api::{bookmarks, documents, get_links};
use crate::features::chat::constants::{MENTION_BOOKMARK_LIMIT, MENTION_FRESH_MS};
use crate::features::chat::{filter_mentions, first_mention, mention_empty, mention_groups, MentionGroup, MentionKind, MentionSources};
use crate::shapes;
use crate::shared::api::contract::read::list;
use crate::shared::infra::language::app_language;
use exact_runner::Store;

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

pub(super) fn groups_of(groups: &[shapes::MentionGroup]) -> Vec<MentionGroup> {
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

pub(super) fn mention_view(language: &str, groups: &[MentionGroup], query: &str) -> shapes::MentionView {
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

pub(super) fn closed_mentions() -> shapes::MentionView {
    shapes::MentionView::default()
}

pub struct Mentions {
    pub(super) steps: Option<Steps>,
    pub(super) waiting: Option<u64>,
    pub(super) reading: Option<u64>,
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
