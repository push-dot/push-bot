use super::*;

const NOW: f64 = 1_795_000_000_000.0;

fn data(method: &str, path: &str) -> Value {
    let response = response(method, path, &[], None, NOW);
    serde_json::from_slice::<Value>(&response.body).expect("mock json")
}

fn data_with(method: &str, path: &str, query: &[(String, String)]) -> Value {
    let response = response(method, path, query, None, NOW);
    serde_json::from_slice::<Value>(&response.body).expect("mock json")
}

fn data_body(method: &str, path: &str, body: &Value) -> Value {
    let response = response(method, path, &[], Some(body), NOW);
    serde_json::from_slice::<Value>(&response.body).expect("mock json")
}

#[test]
fn the_home_and_a_chat_open_from_mock_data() {
    let bots = data("GET", "bots");
    assert!(bots["data"].as_array().is_some_and(|list| list.len() >= 4));
    assert_eq!(bots["data"][0]["kind"], "push");
    assert!(data("GET", "bots/toss/transcript")["data"].as_array().is_some_and(|turns| !turns.is_empty()));
    assert_eq!(data("GET", "me/offers")["data"].as_array().map(Vec::len), Some(3));
    assert_eq!(data("GET", "materials")["data"]["sections"].as_array().map(Vec::len), Some(3));
}

#[test]
fn every_application_was_made_in_the_past_and_before_its_deadline() {
    let body = data("GET", "applications");
    let ms = |v: &Value| crate::shared::utils::time::KOREA.parse(v.as_str().unwrap()).unwrap().ms;
    for a in body["data"].as_array().expect("applications") {
        assert!(ms(&a["createdAt"]) < ms(&a["appliedAt"]), "{a}");
        assert!(ms(&a["appliedAt"]) < NOW, "{a}");
        assert!(ms(&a["appliedAt"]) < ms(&a["deadline"]), "{a}");
    }
}

#[test]
fn the_doc_list_has_a_base_with_two_posting_copies() {
    let body = data_with("GET", "materials", &[("tab".into(), "doc".into())]);
    let items = body["data"]["sections"][0]["items"].as_array().expect("doc items");
    let base = items.iter().find(|i| i["id"] == "doc-resume").expect("base");
    assert_eq!(base["baseDocumentId"], Value::Null);
    assert_eq!(base["postingTitle"], Value::Null);
    let copies: Vec<&Value> = items.iter().filter(|i| i["baseDocumentId"] == "doc-resume").collect();
    assert_eq!(copies.len(), 2);
    assert_eq!(copies[0]["id"], "doc-resume-toss");
    assert_eq!(copies[0]["postingTitle"], "새벽항해 · 백엔드 엔지니어");
    assert_eq!(copies[1]["id"], "doc-resume-daangn");
    assert_eq!(copies[1]["postingTitle"], "너울길모빌리티 · 백엔드 엔지니어");
    let head = data("GET", "documents/doc-resume-toss");
    assert_eq!(head["data"]["baseDocumentId"], "doc-resume");
    assert_eq!(head["data"]["postingTitle"], "새벽항해 · 백엔드 엔지니어");
}

#[test]
fn the_pending_vault_requests_name_their_bot() {
    let body = data("GET", "vault/requests");
    let items = body["data"]["items"].as_array().expect("items");
    assert!(!items.is_empty());
    assert!(items.iter().all(|item| item["botId"] == "mock-vault"));
}

#[test]
fn only_the_vault_bot_streams_vault_requests() {
    let request = exact_runner::Request::get("https://api.test/api/v1/bots/mock-stage-change/messages/stream");
    assert!(frames(&request, NOW).iter().all(|frame| !frame.data.contains("request_secure_input")));
    let request = exact_runner::Request::get("https://api.test/api/v1/bots/mock-vault/messages/stream");
    assert!(frames(&request, NOW).iter().any(|frame| frame.data.contains("request_secure_input")));
}

#[test]
fn the_stage_change_bot_shows_an_approval_card() {
    let transcript = data("GET", "bots/mock-stage-change/transcript");
    let turns = transcript["data"].as_array().expect("turns");
    assert_eq!(turns.len(), 1);
    let events = turns[0]["events"].as_array().expect("events");
    let card = events.iter().find(|event| event["type"] == "approval").expect("approval card");
    assert_eq!(card["toolName"], "update_application_stage");
    assert_eq!(card["rows"][1]["value"], "서류 심사 → 면접");
    assert!(card["args"].get("fields").is_none());
}

#[test]
fn the_long_file_bot_lists_a_document_and_a_diff_card() {
    let bots = data("GET", "bots");
    let list = bots["data"].as_array().expect("bots");
    let bot = list.iter().find(|bot| bot["id"] == "mock-file").expect("mock-file bot");
    assert_eq!(bot["displayName"], "긴 파일 미리보기");

    let transcript = data("GET", "bots/mock-file/transcript");
    let turns = transcript["data"].as_array().expect("turns");
    assert_eq!(turns.len(), 1);
    let events = turns[0]["events"].as_array().expect("events");
    assert_eq!(events.len(), 3);

    let document = &events[0];
    assert_eq!(document["kind"], "paper");
    let card = &document["messages"][1]["updateComponents"]["components"][0];
    assert_eq!(card["component"], "PushDocument");
    assert_eq!(card["title"], "자기소개서 초안");
    assert_eq!(card["lines"].as_array().map(Vec::len), Some(26));
    assert!(card["lines"]
        .as_array()
        .is_some_and(|lines| lines.iter().all(|line| line.as_str().is_some_and(|text| !text.is_empty()))));

    let diff = &events[1];
    assert_eq!(diff["kind"], "diff");
    let card = &diff["messages"][1]["updateComponents"]["components"][0];
    assert_eq!(card["component"], "PushDiff");
    assert_eq!(card["title"], "이력서 변경");
    let lines = card["lines"].as_array().expect("diff lines");
    assert_eq!(lines.len(), 26);
    for sign in ["", "+", "-"] {
        assert!(lines.iter().any(|line| line["sign"] == sign), "missing sign {sign:?}");
    }
    assert!(lines.iter().all(|line| line["text"].as_str().is_some_and(|text| !text.is_empty())));

    let link = &events[2];
    assert_eq!(link["type"], "token");
    let text = link["text"].as_str().expect("link text");
    assert!(text.contains("[이력서 초안 v1](/documents/d1) · 미리보기"));
}

#[test]
fn the_brown_bot_has_a_dark_color_and_a_two_paragraph_reply() {
    let bots = data("GET", "bots");
    let list = bots["data"].as_array().expect("bots");
    let bot = list.iter().find(|bot| bot["id"] == "mock-brown").expect("mock-brown bot");
    assert_eq!(bot["displayName"], "브라운");
    assert_eq!(bot["color"], "brown");

    let transcript = data("GET", "bots/mock-brown/transcript");
    let turns = transcript["data"].as_array().expect("turns");
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0]["user"]["text"], "채용 공고 링크랑 파일명 확인해 줘");
    let answer = turns[0]["assistant"]["text"].as_str().expect("answer");
    assert_eq!(answer.split("\n\n").count(), 2);
    assert!(answer.contains("[새벽항해 채용](https://example.com/careers)"));
    assert!(answer.contains("https://example.com/careers/jobs"));
    assert!(answer.contains("`qa-1.txt`"));
}

#[test]
fn the_tool_error_bot_keeps_the_raw_code_in_the_event_and_the_reply_in_the_transcript() {
    let transcript = data("GET", "bots/mock-tool-error/transcript");
    let turns = transcript["data"].as_array().expect("turns");
    assert_eq!(turns.len(), 1);
    let events = turns[0]["events"].as_array().expect("events");
    assert_eq!(events[0]["state"], "err");
    assert_eq!(events[0]["result"]["error"], "VALIDATION_ERROR");
    assert_eq!(events[1]["text"], turns[0]["assistant"]["text"]);
}

#[test]
fn every_mock_transcript_lists_turns_newest_first() {
    let bots = data("GET", "bots");
    for bot in bots["data"].as_array().expect("bots") {
        let id = bot["id"].as_str().expect("bot id");
        let transcript = data("GET", &format!("bots/{id}/transcript"));
        let turns = transcript["data"].as_array().expect("turns");
        let times: Vec<&str> = turns.iter().map(|turn| turn["createdAt"].as_str().expect("createdAt")).collect();
        assert!(times.windows(2).all(|pair| pair[0] >= pair[1]), "{id} is not newest-first: {times:?}");
    }

    let carrot = data("GET", "bots/carrot/transcript");
    let ids: Vec<&str> = carrot["data"]
        .as_array()
        .expect("turns")
        .iter()
        .map(|turn| turn["id"].as_str().expect("turn id"))
        .collect();
    assert_eq!(ids, ["turn-carrot-2", "turn-carrot-1"]);
}

#[test]
fn every_read_the_screens_start_with_carries_data() {
    for path in ["me/profile", "me/settings", "me/memories", "billing", "applications"] {
        let value = data("GET", path);
        assert!(value["data"].is_object() || value["data"].is_array(), "{path}");
    }
    assert_eq!(data("GET", "me/bot-access")["data"]["status"], "ADMITTED");
    let plugins = data("GET", "code/plugins")["data"].as_array().cloned().unwrap_or_default();
    assert_eq!(plugins.len(), 3);
    assert_eq!(plugins[2]["id"], "push-app");
    assert_eq!(plugins[2]["installed"], true);
    assert_eq!(data("POST", "code/plugins/pstack/install")["data"]["installed"], true);
    assert_eq!(data("POST", "code/plugins/push-app/disable")["data"]["enabled"], false);
    assert!(data("GET", "bots/toss")["data"]["posting"].is_object());
}

#[test]
fn github_integration_is_not_connected_by_default_and_can_be_connected_or_unconfigured() {
    let status = data("GET", "integrations/github");
    assert_eq!(status["data"]["enabled"], true);
    assert_eq!(status["data"]["connected"], false);
    assert!(status["data"]["installationId"].is_null());
    let connected = data_with("GET", "integrations/github", &[("connected".into(), "1".into())]);
    assert_eq!(connected["data"]["connected"], true);
    assert_eq!(connected["data"]["accountLogin"], "mock-user");
    assert_eq!(connected["data"]["userAuthorized"], true);
    assert_eq!(connected["data"]["userLogin"], "mock-user");
    let other = data_with(
        "GET",
        "integrations/github",
        &[("connected".into(), "1".into()), ("login".into(), "other".into())],
    );
    assert_eq!(other["data"]["userLogin"], "other");
    let unauthorized = data_with(
        "GET",
        "integrations/github",
        &[("connected".into(), "1".into()), ("authorized".into(), "0".into())],
    );
    assert_eq!(unauthorized["data"]["userAuthorized"], false);
    assert!(unauthorized["data"]["userLogin"].is_null());
    let disabled = data_with("GET", "integrations/github", &[("enabled".into(), "0".into())]);
    assert_eq!(disabled["data"]["enabled"], false);
}

#[test]
fn github_install_returns_the_url_and_state() {
    let install = data("POST", "integrations/github/install");
    assert_eq!(install["data"]["state"], "mock-state");
    assert!(install["data"]["installUrl"].as_str().is_some_and(|url| url.contains("state=mock-state")));
}

#[test]
fn github_authorize_returns_the_url_and_state() {
    let authorize = data("POST", "integrations/github/authorize");
    assert_eq!(authorize["data"]["state"], "mock-auth-state");
    assert!(authorize["data"]["authorizeUrl"]
        .as_str()
        .is_some_and(|url| url.contains("state=mock-auth-state")));
}

#[test]
fn github_repos_list_visibility_and_default_branch_and_can_be_not_connected() {
    let repos = data("GET", "integrations/github/repos");
    let items = repos["data"].as_array().expect("repos");
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["fullName"], "mock-user/push-bot");
    assert_eq!(items[1]["private"], true);
    let response = response("GET", "integrations/github/repos", &[("connected".into(), "0".into())], None, NOW);
    assert_eq!(response.status, 409);
    let body: Value = serde_json::from_slice(&response.body).expect("mock json");
    assert_eq!(body["error"]["code"], "GITHUB_NOT_CONNECTED");
}

#[test]
fn github_disconnect_is_no_content() {
    let response = response("DELETE", "integrations/github", &[], None, NOW);
    assert_eq!(response.status, 204);
    assert!(response.body.is_empty());
}

#[test]
fn code_sessions_accept_a_new_session_and_list_workspace_files() {
    let session = data("POST", "code/sessions");
    assert_eq!(session["data"]["id"], "mock-code-1");
    let files = data_with("GET", "code/sessions/mock-code-1/files", &[("query".into(), "src".into())]);
    let items = files["data"].as_array().expect("files");
    assert!(items.iter().any(|f| f["path"] == "src/main.rs" && f["kind"] == "file"));
    assert!(items.iter().all(|f| f["path"].as_str().is_some_and(|p| p.contains("src"))));
}

#[test]
fn code_sessions_list_the_mock_sessions() {
    let sessions = data("GET", "code/sessions");
    let items = sessions["data"].as_array().expect("sessions");
    let expected = [
        ("mock-publish", "올리기 대기"),
        ("mock-publish-truncated", "올리기 diff 잘림"),
        ("mock-published", "올림 (내 계정)"),
        ("mock-published-app", "올림 (앱)"),
        ("mock-discarded", "버림"),
        ("mock-failed", "실패"),
        ("mock-actions", "작업 대기"),
        ("mock-actions-done", "작업 완료"),
        ("mock-actions-failed", "작업 실패"),
    ];
    assert_eq!(items.len(), expected.len());
    for (id, title) in expected {
        assert!(items.iter().any(|s| s["id"] == id && s["title"] == title), "{id} should be listed as {title}");
    }
}

#[test]
fn code_attachments_upload_and_show_on_the_session() {
    let response = response("POST", "code/attachments", &[], None, NOW);
    assert_eq!(response.status, 201);
    let body: Value = serde_json::from_slice(&response.body).expect("mock json");
    assert_eq!(body["data"]["id"], "mock-att-1");
    assert_eq!(body["data"]["kind"], "image");
    let session = data("GET", "code/sessions/mock-code-1");
    assert_eq!(session["data"]["messages"][0]["attachments"][0]["id"], "mock-att-1");
    assert_eq!(session["data"]["messages"][0]["attachments"][0]["sizeBytes"], 1024);
}

#[test]
fn code_files_can_show_github_not_connected_and_an_empty_repo() {
    let empty = data_with("GET", "code/sessions/mock-code-1/files", &[("query".into(), "__empty".into())]);
    assert_eq!(empty["data"].as_array().map(Vec::len), Some(0));
    let response = response(
        "GET",
        "code/sessions/mock-code-1/files",
        &[("query".into(), "__github_not_connected".into())],
        None,
        NOW,
    );
    assert_eq!(response.status, 409);
    let body: Value = serde_json::from_slice(&response.body).expect("mock json");
    assert_eq!(body["error"]["code"], "GITHUB_NOT_CONNECTED");
}

#[test]
fn a_chat_search_counts_the_mock_transcript_matches() {
    let q = vec![("q".to_string(), "이력서".to_string())];
    let found = data_with("GET", "bots/toss/transcript/matches", &q);
    let items = found["data"]["items"].as_array().expect("items");
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|item| item["turnId"] == "turn-toss-1"));
    assert_eq!(found["data"]["total"], 2);
    assert_eq!(
        data_with("GET", "bots/toss/transcript/matches", &[("q".into(), "없는말".into())])["data"]["total"],
        0
    );
}

#[test]
fn a_stream_reply_is_frames_the_chat_parser_reads() {
    let request = exact_runner::Request::get("https://api.test/api/v1/bots/toss/messages/stream");
    let frames = frames(&request, NOW);
    assert_eq!(frames.len(), 3);
    let values: Vec<Value> = frames.iter().map(|frame| serde_json::from_str(&frame.data).expect("a json frame")).collect();
    for value in &values[..2] {
        assert_eq!(value["type"], "token");
        assert!(value["seq"].as_f64().is_some() && value["at"].as_str().is_some() && value["turn"].as_str().is_some());
    }
    assert_eq!(values[2]["type"], "done");
    assert_eq!(values[2]["seq"], 3);
    assert_eq!(values[2]["turn"], values[0]["turn"]);
}

#[test]
fn a_generic_mock_send_uses_one_turn_for_its_user_message_tokens_and_done() {
    let mut request = exact_runner::Request::get("https://api.test/api/v1/bots/mock-turn-frames/messages/stream");
    request.method = "POST".into();
    request.body = json!({ "text": "안녕" }).to_string().into_bytes();
    let turn_of = |frame: &Message| {
        serde_json::from_str::<Value>(&frame.data).expect("a json frame")["turn"]
            .as_str()
            .expect("a turn")
            .to_string()
    };
    let first = frames(&request, NOW);
    let turns: Vec<String> = first.iter().map(turn_of).collect();
    assert!(turns.iter().all(|turn| turn == &turns[0]), "{turns:?}");
    assert!(turns[0].starts_with("mock-turn-"), "{turns:?}");
    let second = frames(&request, NOW + 1.0);
    assert_ne!(turn_of(&second[0]), turns[0]);
}

#[test]
fn a_generic_mock_transcript_includes_turns_sent_in_this_run() {
    let bot = "mock-sent-turns";
    let mut request = exact_runner::Request::get(&format!("https://api.test/api/v1/bots/{bot}/messages/stream"));
    request.method = "POST".into();
    let turn_of = |frame: &Message| {
        serde_json::from_str::<Value>(&frame.data).expect("a json frame")["turn"]
            .as_str()
            .expect("a turn")
            .to_string()
    };
    request.body = json!({ "text": "첫 번째" }).to_string().into_bytes();
    let first = frames(&request, NOW);
    request.body = json!({ "text": "두 번째" }).to_string().into_bytes();
    let second = frames(&request, NOW + 1.0);
    let first_turn = turn_of(&first[0]);
    let second_turn = turn_of(&second[0]);
    assert_ne!(first_turn, second_turn);

    let transcript = data("GET", &format!("bots/{bot}/transcript"));
    let turns = transcript["data"].as_array().expect("turns");
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[0]["id"].as_str(), Some(second_turn.as_str()));
    assert_eq!(turns[0]["user"]["text"], "두 번째");
    assert_eq!(
        turns[0]["assistant"]["text"],
        "확인했어요. 자료함과 프로필을 함께 보고 다음에 할 일을 정리해 드릴게요."
    );
    assert_eq!(turns[0]["events"][0]["text"], turns[0]["assistant"]["text"]);
    assert_eq!(turns[1]["id"].as_str(), Some(first_turn.as_str()));
    assert_eq!(turns[1]["user"]["text"], "첫 번째");
    assert_eq!(turns[1]["assistant"]["text"], turns[0]["assistant"]["text"]);
}

#[test]
fn a_posted_mock_stream_echoes_the_user_message_first() {
    let mut request = exact_runner::Request::get("https://api.test/api/v1/bots/mock-site-submit/messages/stream");
    request.method = "POST".into();
    request.body = json!({ "text": "지원해 줘" }).to_string().into_bytes();
    let frames = frames(&request, NOW);
    let first: Value = serde_json::from_str(&frames[0].data).expect("a json frame");
    assert_eq!(first["type"], "user_message");
    assert_eq!(first["text"], "지원해 줘");
    assert_eq!(first["masked"], false);
    let second: Value = serde_json::from_str(&frames[1].data).expect("a json frame");
    assert_eq!(second["type"], "approval");
}

#[test]
fn each_site_submit_bot_opens_with_one_card_and_answers_approvals() {
    let bots = data("GET", "bots");
    let list = bots["data"].as_array().expect("bots");
    for id in ["mock-site-4", "mock-site-7", "mock-site-0", "mock-site-no-rows"] {
        assert!(list.iter().any(|bot| bot["id"] == id), "{id}");
        let transcript = data("GET", &format!("bots/{id}/transcript"));
        let turns = transcript["data"].as_array().expect("turns");
        assert_eq!(turns.len(), 1, "{id}");
        let events = turns[0]["events"].as_array().expect("events");
        assert_eq!(events.len(), 1, "{id}");
        assert_eq!(events[0]["type"], "approval", "{id}");
        assert_eq!(events[0]["id"], id, "{id}");
        let summary = events[0]["summary"].as_str().expect("summary");
        if id == "mock-site-no-rows" {
            assert_eq!(summary, SITE_SUBMIT_TITLE);
        } else {
            assert_eq!(summary, SITE_SUBMIT_SUMMARY);
        }
    }
    let approved = data_body("POST", "bots/mock-site-4/approvals/mock-site-4", &json!({ "optionId": "approve" }));
    assert_eq!(approved["data"]["status"], "APPROVED");
    let rejected = data_body("POST", "bots/mock-site-7/approvals/mock-site-7", &json!({ "optionId": "reject" }));
    assert_eq!(rejected["data"]["status"], "REJECTED");
}

#[test]
fn tests_never_enable_the_mock() {
    assert!(!enabled());
}
