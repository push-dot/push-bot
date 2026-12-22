use crate::features::my::{reduce, MemoryEditEvent, MemoryEditState, MemoryRow, ServerMemory};
use crate::shared::utils::catalog::catalog_text;

fn row(id: &str, text: &str, updated_at: &str) -> MemoryRow {
    MemoryRow {
        id: id.into(),
        text: text.into(),
        updated_at: updated_at.into(),
    }
}

fn editing() -> MemoryEditState {
    let state = MemoryEditState {
        items: vec![row("m1", "서버 글", "v1"), row("m2", "다른 글", "v1")],
        ..Default::default()
    };
    reduce(
        &state,
        &MemoryEditEvent::Edit {
            id: "m1".into(),
            text: "서버 글".into(),
            updated_at: "v1".into(),
        },
    )
}

fn typed() -> MemoryEditState {
    reduce(&editing(), &MemoryEditEvent::Type("내 초안".into()))
}

#[test]
fn a_list_refresh_while_editing_keeps_that_rows_draft() {
    let state = reduce(
        &typed(),
        &MemoryEditEvent::ListRefreshed(vec![row("m1", "다른 곳에서 고친 글", "v2"), row("m2", "새 글", "v2")]),
    );
    assert_eq!(state.draft, "내 초안");
    assert_eq!(state.items[0], row("m1", "서버 글", "v1"));
    assert_eq!(state.items[1], row("m2", "새 글", "v2"));
}

#[test]
fn a_save_request_keeps_the_editor_open_while_it_is_in_flight() {
    let state = reduce(&typed(), &MemoryEditEvent::SaveRequested);
    assert!(state.saving);
    assert_eq!(state.editing, "m1");
    assert_eq!(state.draft, "내 초안");
}

#[test]
fn a_200_with_updated_at_closes_the_editor_and_says_saved() {
    let saving = reduce(&typed(), &MemoryEditEvent::SaveRequested);
    let state = reduce(&saving, &MemoryEditEvent::Saved { updated_at: "v2".into() });
    assert!(!state.saving);
    assert_eq!(state.editing, "");
    assert_eq!(state.toast, catalog_text("ko", "memories.saved", &[]));
}

#[test]
fn a_failed_save_keeps_the_draft_and_the_editor_open() {
    let saving = reduce(&typed(), &MemoryEditEvent::SaveRequested);
    let state = reduce(
        &saving,
        &MemoryEditEvent::SaveFailed {
            error: "기억을 고치지 못했어요.".into(),
        },
    );
    assert!(!state.saving);
    assert_eq!(state.editing, "m1");
    assert_eq!(state.draft, "내 초안");
    assert_eq!(state.error, "기억을 고치지 못했어요.");
}

#[test]
fn a_409_keeps_the_server_text_as_a_conflict() {
    let saving = reduce(&typed(), &MemoryEditEvent::SaveRequested);
    let server = ServerMemory {
        text: "서버에서 고친 글".into(),
        updated_at: "v9".into(),
    };
    let state = reduce(&saving, &MemoryEditEvent::Conflicted(server.clone()));
    assert!(!state.saving);
    assert_eq!(state.conflict, Some(server));
    assert_eq!(state.editing, "m1");
    assert_eq!(state.draft, "내 초안");
}

#[test]
fn taking_the_server_text_keeps_editing_and_retry_uses_its_version() {
    let saving = reduce(&typed(), &MemoryEditEvent::SaveRequested);
    let conflicted = reduce(
        &saving,
        &MemoryEditEvent::Conflicted(ServerMemory {
            text: "서버에서 고친 글".into(),
            updated_at: "v9".into(),
        }),
    );
    let taken = reduce(&conflicted, &MemoryEditEvent::UseServer);
    assert_eq!(taken.editing, "m1");
    assert_eq!(taken.draft, "서버에서 고친 글");
    assert_eq!(taken.original_updated_at, "v9");
    assert!(taken.conflict.is_none());

    let conflicted = reduce(
        &saving,
        &MemoryEditEvent::Conflicted(ServerMemory {
            text: "서버에서 고친 글".into(),
            updated_at: "v9".into(),
        }),
    );
    let retry = reduce(&conflicted, &MemoryEditEvent::Retry);
    assert!(retry.saving);
    assert!(retry.conflict.is_none());
    assert_eq!(retry.original_updated_at, "v9");
    assert_eq!(retry.draft, "내 초안");
}
