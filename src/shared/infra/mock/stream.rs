use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use exact_runner::{Message, Response};
use serde_json::{json, Value};

use super::cards::site_submit_frames;
use super::code::{publish_files_json, publish_totals_json};
use super::vault::vault_frames;
use crate::shared::utils::time::iso_string;

fn sent_turns() -> &'static Mutex<HashMap<String, Vec<Value>>> {
    static SENT: OnceLock<Mutex<HashMap<String, Vec<Value>>>> = OnceLock::new();
    SENT.get_or_init(|| Mutex::new(HashMap::new()))
}

fn remember_turn(bot: &str, item: Value) {
    sent_turns()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(bot.to_string())
        .or_default()
        .push(item);
}

pub(super) fn sent_turns_of(bot: &str) -> Vec<Value> {
    sent_turns().lock().unwrap_or_else(|e| e.into_inner()).get(bot).cloned().unwrap_or_default()
}

pub fn stream_end() -> exact_runner::Outcome {
    exact_runner::Outcome::Response(Response {
        status: 204,
        headers: vec![],
        body: vec![],
    })
}

pub fn frames(request: &exact_runner::Request, now: f64) -> Vec<Message> {
    let turn_id = format!("mock-turn-{}", now as u64);
    let mut frames = raw_frames(request, now, &turn_id);
    if request.method == "POST" {
        let at = iso_string(now);
        let text = serde_json::from_slice::<Value>(&request.body)
            .ok()
            .and_then(|body| body.get("text").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_default();
        let message = json!({
            "type": "user_message",
            "id": format!("mock-user-{}", now as u64),
            "text": &text,
            "masked": false,
            "seq": 0,
            "at": &at,
            "turn": &turn_id,
        });
        frames.insert(
            0,
            Message {
                data: message.to_string(),
                ..Message::default()
            },
        );
        if is_generic_stream(&request.url) {
            let bot = bot_of(&request.url);
            let (first, rest) = reply_of(bot);
            remember_turn(bot, turn(&turn_id, &text, &format!("{first}{rest}"), now));
        }
    }
    frames
}

fn is_generic_stream(url: &str) -> bool {
    !url.contains("/code/sessions/mock-actions/") && !url.contains("/code/sessions/mock-publish/") && !matches!(bot_of(url), "mock-vault" | "mock-site-submit")
}

fn raw_frames(request: &exact_runner::Request, now: f64, turn: &str) -> Vec<Message> {
    let at = iso_string(now);
    if request.url.contains("/code/sessions/mock-actions/") {
        return vec![
            Message {
                data: json!({
                    "type": "action_pending",
                    "actionId": "act-merge-1",
                    "actionType": "merge",
                    "repo": "cyjoon/push-bot",
                    "target": { "kind": "pull_request", "number": 241, "url": "https://github.com/push-dot/push-bot/pull/241" },
                    "title": "feat(code): add publish approval card",
                    "seq": 1,
                    "at": &at,
                })
                .to_string(),
                ..Message::default()
            },
            Message {
                data: json!({
                    "type": "action_pending",
                    "actionId": "act-issue-1",
                    "actionType": "issue",
                    "repo": "cyjoon/push-bot",
                    "target": { "kind": "repo", "number": null, "url": null },
                    "title": "로그인 오류를 고쳐요",
                    "seq": 2,
                    "at": &at,
                })
                .to_string(),
                ..Message::default()
            },
            Message {
                data: json!({
                    "type": "action_pending",
                    "actionId": "act-comment-1",
                    "actionType": "comment",
                    "repo": "cyjoon/push-bot",
                    "target": { "kind": "issue", "number": 13, "url": "https://github.com/push-dot/push-bot/issues/13" },
                    "title": null,
                    "seq": 3,
                    "at": &at,
                })
                .to_string(),
                ..Message::default()
            },
            Message {
                data: json!({ "type": "done", "seq": 4, "at": &at }).to_string(),
                ..Message::default()
            },
        ];
    }
    if request.url.contains("/code/sessions/mock-publish/") {
        let files = publish_files_json();
        let totals = publish_totals_json();
        return vec![
            Message {
                data: json!({ "type": "token", "text": "작업을 마쳤어요.", "seq": 1, "at": &at }).to_string(),
                ..Message::default()
            },
            Message {
                data: json!({
                    "type": "publish_pending",
                    "publishId": "pub-mock-publish",
                    "seq": 2,
                    "at": &at,
                    "files": files,
                    "totals": totals,
                })
                .to_string(),
                ..Message::default()
            },
            Message {
                data: json!({ "type": "done", "seq": 3, "at": &at }).to_string(),
                ..Message::default()
            },
        ];
    }
    if bot_of(&request.url) == "mock-vault" {
        return vault_frames(&at);
    }
    if bot_of(&request.url) == "mock-site-submit" {
        return site_submit_frames(&at);
    }
    let (first, rest) = reply_of(bot_of(&request.url));
    let mut frames: Vec<Message> = [(1.0, first), (2.0, rest)]
        .into_iter()
        .map(|(seq, text)| Message {
            data: json!({ "type": "token", "text": text, "seq": seq, "at": &at, "turn": turn }).to_string(),
            ..Message::default()
        })
        .collect();
    frames.push(Message {
        data: json!({ "type": "done", "operation": null, "seq": 3, "at": &at, "turn": turn }).to_string(),
        ..Message::default()
    });
    frames
}

fn bot_of(url: &str) -> &str {
    url.split("/bots/").nth(1).and_then(|rest| rest.split('/').next()).unwrap_or("")
}

fn reply_of(bot: &str) -> (&'static str, &'static str) {
    match bot {
        "toss" => (
            "새벽항해 공고와 이력서를 비교해 봤어요. ",
            "결제·정산 경험이 잘 맞아요. 자기소개서에 트래픽 개선 경험을 한 줄 더 넣을까요?",
        ),
        "carrot" => (
            "너울길모빌리티에서 새 공고 2건을 찾았어요. ",
            "백엔드 엔지니어 공고가 지금 경력과 가장 잘 맞아요. 적합도를 볼까요?",
        ),
        "musinsa" => (
            "자기소개서 초안을 다듬었어요. ",
            "성과를 숫자로 바꾼 문장 세 개를 봐 주세요. 마음에 드는 문장을 골라 주시면 이어서 고칠게요.",
        ),
        "kakao" => (
            "도담결소프트 면접 예상 질문을 정리했어요. ",
            "기술 질문 다섯 개와 경험 질문 세 개예요. 하나씩 답변을 연습해 볼까요?",
        ),
        "green" => (
            "들찬결푸드에서 새 공고 1건을 찾았어요. ",
            "품질 관리 직무가 지금 경력과 잘 맞아요. 공고 내용을 정리해 볼까요?",
        ),
        "daon" => (
            "노을결페이 결제 백엔드 공고를 정리했어요. ",
            "결제·정산 경험이 강점으로 보여요. 자격 요건부터 볼까요?",
        ),
        _ => ("확인했어요. ", "자료함과 프로필을 함께 보고 다음에 할 일을 정리해 드릴게요."),
    }
}

pub(super) fn turn(id: &str, user: &str, answer: &str, at: f64) -> Value {
    let at = iso_string(at);
    json!({
        "id": id,
        "status": "DONE",
        "createdAt": &at,
        "user": { "messageId": format!("{id}-u"), "text": user, "attachments": [] },
        "answer": null,
        "events": [{ "type": "token", "text": answer, "seq": 1, "at": &at }],
        "assistant": { "messageId": format!("{id}-a"), "text": answer, "sources": [] }
    })
}
