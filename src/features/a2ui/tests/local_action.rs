use super::fixtures::fixture_of;
use crate::features::a2ui::{apply_button, apply_company, local_effect, LocalAction, LocalContext, LocalEffect};
use crate::shared::api::contract::{A2uiResultActionId, A2uiVersion};

fn idle(surface_id: Option<&str>) -> LocalContext {
    LocalContext {
        busy: false,
        newest_result_surface_id: surface_id.map(str::to_string),
    }
}

fn result(id: A2uiResultActionId) -> LocalAction {
    LocalAction::ResultAction { id }
}

macro_rules! in_both_versions {
    ($($name:ident),*) => {
        $(mod $name {
            #[test]
            fn v1_0() {
                super::$name(crate::shared::api::contract::A2uiVersion::V1);
            }

            #[test]
            fn v0_9_1() {
                super::$name(crate::shared::api::contract::A2uiVersion::V091);
            }
        })*
    };
}

in_both_versions!(
    open_review_opens_the_diff_lines_the_surface_carries_else_the_document,
    result_actions_follow_the_document_and_the_chat_state,
    apply_names_the_company_from_its_button_label,
    share_plan_posting_and_change_pass_on_what_the_view_needs
);

fn open_review_opens_the_diff_lines_the_surface_carries_else_the_document(version: A2uiVersion) {
    let edit = fixture_of("approval-edit", version);
    let review = LocalAction::OpenReview {
        document_id: "00000000-0000-4000-8000-00000000d0c1".into(),
    };
    let LocalEffect::OpenReview { lines } = local_effect("ko", &edit, &review, &idle(None)) else {
        panic!("no review")
    };
    assert_eq!(lines.iter().map(|l| l.sign.as_str()).collect::<Vec<_>>(), ["", "-", "+", ""]);
    let profile = fixture_of("result-profile", version);
    assert_eq!(
        local_effect("ko", &profile, &LocalAction::OpenReview { document_id: "d9".into() }, &idle(None)),
        LocalEffect::OpenDocument { document_id: "d9".into() }
    );
}

fn result_actions_follow_the_document_and_the_chat_state(version: A2uiVersion) {
    let failed = fixture_of("result-save-failed", version);
    let retry = result(A2uiResultActionId::RetrySave);
    assert_eq!(
        local_effect("ko", &failed, &retry, &idle(Some(&failed.surface_id))),
        LocalEffect::Send {
            text: "내 서류에 저장해 줘".into()
        }
    );
    assert_eq!(local_effect("ko", &failed, &retry, &idle(Some("newer"))), LocalEffect::None);
    let busy = LocalContext {
        busy: true,
        newest_result_surface_id: Some(failed.surface_id.clone()),
    };
    assert_eq!(local_effect("ko", &failed, &retry, &busy), LocalEffect::None);
    assert_eq!(
        local_effect("ko", &fixture_of("result-profile", version), &result(A2uiResultActionId::View), &idle(None)),
        LocalEffect::OpenDocument {
            document_id: "00000000-0000-4000-8000-00000000d0c2".into()
        }
    );
    assert_eq!(
        local_effect("ko", &fixture_of("paper", version), &result(A2uiResultActionId::Convert), &idle(None)),
        LocalEffect::None
    );
}

fn apply_names_the_company_from_its_button_label(version: A2uiVersion) {
    assert_eq!(apply_company(Some("모아페이에 바로 지원하기")).as_deref(), Some("모아페이"));
    assert_eq!(apply_company(Some("모아페이 공고에서 지원하기")).as_deref(), Some("모아페이"));
    assert_eq!(apply_company(Some("Apply to Moapay now")).as_deref(), Some("Moapay"));
    assert_eq!(apply_company(Some("Apply on the Moapay posting")).as_deref(), Some("Moapay"));
    assert_eq!(apply_company(Some("Apply on the posting")), None);
    assert_eq!(apply_company(Some("지원하기")), None);
    assert_eq!(apply_button("en", "모아페이에 바로 지원하기"), "Apply on the 모아페이 posting");
    assert_eq!(apply_button("ko", "Apply to Moapay now"), "Moapay 공고에서 지원하기");
    assert_eq!(apply_button("ko", "Apply on the Moapay posting"), "Moapay 공고에서 지원하기");
    assert_eq!(apply_button("en", "모아페이 공고에서 지원하기"), "Apply on the 모아페이 posting");
    assert_eq!(apply_button("en", "Apply"), "Apply on the posting");
    assert_eq!(apply_button("ko", "지원하기"), "공고에서 지원하기");
    assert_eq!(apply_company(Some("공고에서 지원하기")), None);
    assert_eq!(
        local_effect("ko", &fixture_of("result", version), &result(A2uiResultActionId::Apply), &idle(None)),
        LocalEffect::Send {
            text: "모아페이 공고 링크를 보여 줘. 직접 지원할게".into()
        }
    );
}

fn share_plan_posting_and_change_pass_on_what_the_view_needs(version: A2uiVersion) {
    let paper = fixture_of("paper", version);
    assert_eq!(
        local_effect("ko", &paper, &LocalAction::Share { document_id: "d1".into() }, &idle(None)),
        LocalEffect::Share {
            document_id: "d1".into(),
            name: Some("김푸시".into())
        }
    );
    assert_eq!(local_effect("ko", &paper, &LocalAction::OpenPlan, &idle(None)), LocalEffect::OpenPlan);
    assert_eq!(
        local_effect("ko", &paper, &LocalAction::OpenPosting { posting_id: "p1".into() }, &idle(None)),
        LocalEffect::OpenPosting { posting_id: "p1".into() }
    );
    let sections = fixture_of("choice-sections", version);
    assert_eq!(
        local_effect("ko", &sections, &LocalAction::Change { option_id: "m_file".into() }, &idle(None)),
        LocalEffect::Change { label: "이력서.pdf".into() }
    );
    assert_eq!(
        local_effect("ko", &sections, &LocalAction::Change { option_id: "nope".into() }, &idle(None)),
        LocalEffect::None
    );
}
