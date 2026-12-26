use super::{flow, ok, refused, text, write};
use crate::app::runtime::Start;
use crate::app::steps::Steps;
use crate::app::App;
use crate::features::my::api::{
    delete_conversation_memories, delete_memories, delete_memory, delete_memory_topic, get_memories, get_memory_topics, patch_memory,
};
use crate::features::my::{ago_text_in, failed_text_in, reduce_in, MemoryEditEvent, MemoryEditState, ServerMemory};
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::{list, opt_text, text as json_text};
use crate::shared::api::errors::ApiFailure;
use crate::shared::utils::catalog::catalog_text;
use exact_runner::{DataError, Store, Value};
use serde_json::Value as Json;

fn memory_source(language: &str, m: &Json) -> String {
    match m.get("sourceConversationId") {
        Some(Json::String(_)) => catalog_text(language, "my.memory.source.conversation", &[]),
        Some(Json::Null) => catalog_text(language, "my.memory.source.deleted", &[]),
        _ => String::new(),
    }
}

fn memory_conflict(failure: &ApiFailure) -> Option<ServerMemory> {
    if failure.status != 409 {
        return None;
    }
    let current = failure.details.as_ref()?.get("current")?.as_object()?;
    Some(ServerMemory {
        text: current.get("text")?.as_str()?.to_string(),
        updated_at: current.get("updatedAt")?.as_str()?.to_string(),
    })
}

fn memory_edit_reply(state: &MemoryEditState) -> Value {
    let ok = !state.saving && state.editing.is_empty() && state.error.is_empty();
    shapes::MemoryEditReply {
        ok,
        error: state.error.clone(),
        updated_at: if ok { state.original_updated_at.clone() } else { String::new() },
        conflict: state.conflict.is_some(),
        server_text: state.conflict.as_ref().map(|c| c.text.clone()).unwrap_or_default(),
        server_updated_at: state.conflict.as_ref().map(|c| c.updated_at.clone()).unwrap_or_default(),
    }
    .to_value()
}

pub(super) fn start(app: &mut App, _store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    match source {
        "meMemories" => flow(Steps::new(vec![get_memories()], |app, store, now, mut got| {
            let zone = app.time_zone(store);
            let rows = got.remove(0)?;
            Ok(shapes::MyMemories {
                loaded: true,
                items: list(rows.as_ref(), |m| {
                    Some(shapes::MyMemory {
                        id: json_text(m, "id"),
                        text: json_text(m, "text"),
                        ago: ago_text_in(&app.language, &json_text(m, "updatedAt"), now, zone),
                        updated_at: json_text(m, "updatedAt"),
                        source: memory_source(&app.language, m),
                    })
                }),
            }
            .to_value())
        })),
        "meMemoryTopics" => flow(Steps::new(vec![get_memory_topics()], |_, _, _, mut got| {
            let rows = got.remove(0)?;
            Ok(shapes::MyMemoryTopics {
                loaded: true,
                items: list(rows.as_ref(), |m| {
                    Some(shapes::MyMemoryTopic {
                        id: json_text(m, "id"),
                        title: json_text(m, "title"),
                        body: json_text(m, "body"),
                        bot_id: opt_text(m, "botId"),
                        created_at: json_text(m, "createdAt"),
                        updated_at: json_text(m, "updatedAt"),
                    })
                }),
            }
            .to_value())
        })),
        "meRemoveMemoryTopic" => {
            let language = app.language.clone();
            let id = text(args, 0);
            flow(Steps::new(vec![delete_memory_topic(&id)], move |_, _, _, got| {
                Ok(match &got[0] {
                    Ok(_) => ok(),
                    Err(failure) if failure.status == 404 && failure.code == "NOT_FOUND" => ok(),
                    Err(_) => refused(failed_text_in(&language, "my.failed.memoryRemove")),
                })
            }))
        }
        "meEditMemory" => {
            let id = text(args, 0);
            let draft = text(args, 1);
            let expected = text(args, 2);
            flow(Steps::new(vec![patch_memory(&id, &draft, &expected)], move |app, _, _, got| {
                let state = MemoryEditState {
                    editing: id.clone(),
                    draft: draft.clone(),
                    original_updated_at: expected.clone(),
                    saving: true,
                    ..Default::default()
                };
                let state = match &got[0] {
                    Ok(Some(memory)) => reduce_in(
                        &app.language,
                        &state,
                        &MemoryEditEvent::Saved {
                            updated_at: json_text(memory, "updatedAt"),
                        },
                    ),
                    Ok(None) => reduce_in(
                        &app.language,
                        &state,
                        &MemoryEditEvent::SaveFailed {
                            error: failed_text_in(&app.language, "my.failed.memoryUpdate"),
                        },
                    ),
                    Err(failure) => match memory_conflict(failure) {
                        Some(server) => reduce_in(&app.language, &state, &MemoryEditEvent::Conflicted(server)),
                        None => reduce_in(
                            &app.language,
                            &state,
                            &MemoryEditEvent::SaveFailed {
                                error: failed_text_in(&app.language, "my.failed.memoryUpdate"),
                            },
                        ),
                    },
                };
                Ok(memory_edit_reply(&state))
            }))
        }
        "meRemoveMemory" => flow(write(
            app.language.clone(),
            delete_memory(&text(args, 0)),
            Some(failed_text_in(&app.language, "my.failed.memoryRemove")),
        )),
        "meClearMemories" => flow(write(
            app.language.clone(),
            delete_memories(),
            Some(failed_text_in(&app.language, "my.failed.memoryRemove")),
        )),
        "meClearConversationMemories" => flow(write(
            app.language.clone(),
            delete_conversation_memories(),
            Some(failed_text_in(&app.language, "my.failed.conversationMemoryRemove")),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod memory_edit_tests {
    use super::*;
    use crate::shared::api::errors::ErrorKind;
    use serde_json::json;

    #[test]
    fn a_memory_source_says_whether_its_conversation_is_gone() {
        assert_eq!(memory_source("ko", &json!({ "sourceConversationId": "c1" })), "대화에서 저장했어요");
        assert_eq!(memory_source("ko", &json!({ "sourceConversationId": null })), "지운 대화에서 저장했어요");
        assert_eq!(memory_source("ko", &json!({})), "");
    }

    #[test]
    fn a_409_carries_the_current_server_row() {
        let details = json!({ "current": { "text": "서버에서 고친 글", "updatedAt": "v9" } });
        let failure = ApiFailure {
            kind: ErrorKind::Conflict,
            status: 409,
            code: "CONFLICT".into(),
            message: "x".into(),
            user_message: None,
            details: details.as_object().cloned(),
        };
        assert_eq!(
            memory_conflict(&failure),
            Some(ServerMemory {
                text: "서버에서 고친 글".into(),
                updated_at: "v9".into()
            })
        );
        assert_eq!(
            memory_conflict(&ApiFailure {
                status: 500,
                ..failure.clone()
            }),
            None
        );
    }
}
