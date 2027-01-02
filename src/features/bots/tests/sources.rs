use std::cell::Cell;
use std::rc::Rc;

use exact_runner::Value;
use serde_json::json;

use crate::app::runtime::Start;
use crate::app::world::{signed_in, World};
use crate::features::bots::{shape, start};
use crate::shapes::{self, ContractValue};
use crate::shared::testing::reply;
use exact_runner::{FailureKind, Outcome};

fn run(world: &mut World, source: &str, args: &[Value]) -> Option<u64> {
    match start(&mut world.app, &mut world.store, source, args).unwrap().unwrap() {
        Start::Flow(flow) => Some(world.spawn_boxed(flow)),
        Start::Now(_) => None,
    }
}

#[test]
fn a_form_opened_again_while_a_consented_create_is_out_starts_clean() {
    let open = Rc::new(Cell::new(false));
    let gate = open.clone();
    let mut world = World::new(&signed_in(), move |r: &exact_runner::Request| {
        match (r.method.as_str(), r.url.ends_with("/bots")) {
            ("POST", true) => gate
                .get()
                .then(|| reply(403, json!({ "error": { "code": "BOT_LIMIT_REACHED", "message": "x" } }))),
            _ => Some(reply(200, json!({ "data": {} }))),
        }
    });
    run(&mut world, "newBotOpened", &[]);
    let created = run(&mut world, "createBotConsented", &[Value::str("p1"), Value::str("teal")]).unwrap();
    world.settle();
    run(&mut world, "newBotOpened", &[]);
    open.set(true);
    world.settle();
    let reply = shapes::CreateReply::from_value(&shape(world.done.remove(&created).unwrap()).unwrap()).unwrap();
    assert_eq!((reply.ok, reply.code.as_str()), (false, "BOT_LIMIT_REACHED"));
    let Start::Now(taken) = start(&mut world.app, &mut world.store, "takeCreateOutcome", &[]).unwrap().unwrap() else {
        panic!("taken now")
    };
    assert_eq!(
        shapes::CreateReply::from_value(&taken).unwrap(),
        shapes::CreateReply {
            ok: true,
            ..Default::default()
        }
    );
}

#[test]
fn a_first_list_that_cannot_reach_the_server_says_it_failed() {
    let mut world = World::new(&signed_in(), |_| {
        Some(Outcome::Failed {
            kind: FailureKind::Network,
            message: "offline".into(),
        })
    });
    let id = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    let home = shapes::BotsData::from_value(&shape(world.done.remove(&id).unwrap()).unwrap()).unwrap();
    assert_eq!((home.loaded, home.failed), (false, true));
}

#[test]
fn an_aborted_list_keeps_the_home_loading_instead_of_showing_an_error() {
    let shot = Rc::new(Cell::new(false));
    let gate = shot.clone();
    let mut world = World::new(&signed_in(), move |_: &exact_runner::Request| {
        Some(if gate.get() {
            reply(200, json!({ "data": [] }))
        } else {
            Outcome::Failed {
                kind: FailureKind::Aborted,
                message: "the app aborted the fetch".into(),
            }
        })
    });
    let first = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    let home = shapes::BotsData::from_value(&shape(world.done.remove(&first).unwrap()).unwrap()).unwrap();
    assert_eq!((home.loaded, home.failed), (false, false));
    shot.set(true);
    let second = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    assert!(
        shapes::BotsData::from_value(&shape(world.done.remove(&second).unwrap()).unwrap())
            .unwrap()
            .loaded
    );
}

#[test]
fn a_list_that_is_not_a_list_fails_the_home_as_the_typescript_throw_did() {
    let mut world = World::new(&signed_in(), |_: &exact_runner::Request| Some(reply(200, json!({ "data": { "bots": [] } }))));
    let id = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    let home = shapes::BotsData::from_value(&shape(world.done.remove(&id).unwrap()).unwrap()).unwrap();
    assert_eq!((home.loaded, home.failed), (false, true));
}

#[test]
fn a_failed_read_after_a_list_fails_the_home_so_it_keeps_the_list_as_fo_mobile_does() {
    let down = Rc::new(Cell::new(false));
    let failing = down.clone();
    let mut world = World::new(&signed_in(), move |_: &exact_runner::Request| {
        Some(if failing.get() {
            reply(500, json!({ "error": { "code": "X", "message": "x" } }))
        } else {
            reply(200, json!({ "data": [] }))
        })
    });
    let first = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    assert!(
        shapes::BotsData::from_value(&shape(world.done.remove(&first).unwrap()).unwrap())
            .unwrap()
            .loaded
    );
    down.set(true);
    let again = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    assert!(shape(world.done.remove(&again).unwrap()).is_err());
}

#[test]
fn a_list_answered_across_a_sign_out_and_in_does_not_count_for_the_new_session() {
    let down = Rc::new(Cell::new(false));
    let failing = down.clone();
    let mut world = World::new(&signed_in(), move |_: &exact_runner::Request| {
        Some(if failing.get() {
            reply(500, json!({ "error": { "code": "X", "message": "x" } }))
        } else {
            reply(200, json!({ "data": [] }))
        })
    });
    let first = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    assert!(
        shapes::BotsData::from_value(&shape(world.done.remove(&first).unwrap()).unwrap())
            .unwrap()
            .loaded
    );
    let late = run(&mut world, "bots", &[]).unwrap();
    let session = crate::shared::infra::secret::Sessions::read(&world.store).unwrap().unwrap();
    world.app.auth.sessions.clear(&mut world.store).unwrap();
    world.app.auth.sessions.save(&mut world.store, &session).unwrap();
    world.settle();
    world.done.remove(&late);
    down.set(true);
    let next = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    let home = shapes::BotsData::from_value(&shape(world.done.remove(&next).unwrap()).unwrap()).unwrap();
    assert_eq!((home.loaded, home.failed), (false, true));
}

#[test]
fn a_sign_out_forgets_that_a_list_was_shown() {
    let down = Rc::new(Cell::new(false));
    let failing = down.clone();
    let mut world = World::new(&signed_in(), move |_: &exact_runner::Request| {
        Some(if failing.get() {
            reply(500, json!({ "error": { "code": "X", "message": "x" } }))
        } else {
            reply(200, json!({ "data": [] }))
        })
    });
    let first = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    assert!(
        shapes::BotsData::from_value(&shape(world.done.remove(&first).unwrap()).unwrap())
            .unwrap()
            .loaded
    );
    down.set(true);
    let kept = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    assert!(shape(world.done.remove(&kept).unwrap()).is_err());
    let session = crate::shared::infra::secret::Sessions::read(&world.store).unwrap().unwrap();
    world.app.auth.sessions.clear(&mut world.store).unwrap();
    world.app.auth.sessions.save(&mut world.store, &session).unwrap();
    let next = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    let home = shapes::BotsData::from_value(&shape(world.done.remove(&next).unwrap()).unwrap()).unwrap();
    assert_eq!((home.loaded, home.failed), (false, true));
}

#[test]
fn a_bot_in_a_phase_this_app_does_not_know_is_left_out() {
    let bot = |phase: &str| json!({ "id": "b1", "kind": "company", "displayName": "토스", "lastActivityAt": "2026-12-03T00:00:00Z", "activity": { "phase": phase, "since": "2026-12-03T00:00:00Z" } });
    assert!(crate::shared::api::contract::read::bot(&bot("dreaming")).is_none());
    assert!(crate::shared::api::contract::read::bot(&bot("queued")).is_some());
}

#[test]
fn on_a_native_runner_a_profile_asks_its_two_reads_at_once_and_pairs_each_reply_by_fetch() {
    use exact_runner::{Answer, DataSource, Target};
    let mut bot = crate::PushBot::default();
    let mut s = crate::shared::testing::store(&[(
        "session",
        &json!({ "accessToken": "a", "refreshToken": "r", "accessExpiresAt": 9e15 }).to_string(),
    )]);
    let target = Target::Resource(3);
    let Answer::Later(first) = bot.answer_for(target, &mut s, "botProfile", &[Value::str("push")]).unwrap() else {
        panic!("a request")
    };
    let more = bot.more_for(target);
    let mut asked: Vec<_> = std::iter::once(first).chain(more).collect();
    assert_eq!(
        asked.iter().map(|r| r.url.rsplit("/v1/").next().unwrap().to_string()).collect::<Vec<_>>(),
        ["bots/push", "bots"]
    );
    let detail =
        json!({ "data": { "id": "push", "kind": "push", "displayName": "Push Bot", "lastActivityAt": "2026-12-03T00:00:00Z", "posting": null, "fit": null } });
    let replies = [reply(200, json!({ "data": [] })), reply(200, detail)];
    asked.reverse();
    let mut answers = vec![];
    for (request, reply) in asked.iter().zip(replies) {
        answers.push(bot.parse_fetch_for(target, request.fetch, &mut s, "botProfile", &[], reply).unwrap());
    }
    assert!(answers[0].is_none());
    let Some(Answer::Now(value)) = answers.pop().unwrap() else {
        panic!("an answer")
    };
    let profile = shapes::ProfileData::from_value(&value).unwrap();
    assert_eq!((profile.loaded, profile.id.as_str(), profile.push), (true, "push", true));
}

#[test]
fn a_call_held_on_a_refresh_leaves_a_newer_call_on_its_target_its_own_replies() {
    use exact_runner::{Answer, DataSource, Target};
    let mut bot = crate::PushBot::default();
    let mut s = crate::shared::testing::store(&[(
        "session",
        &json!({ "accessToken": "a", "refreshToken": "r", "accessExpiresAt": 9e15 }).to_string(),
    )]);
    let ask = |bot: &mut crate::PushBot, s: &mut _, target| {
        let Answer::Later(first) = bot.answer_for(target, s, "botProfile", &[Value::str("push")]).unwrap() else {
            panic!("a request")
        };
        std::iter::once(first).chain(bot.more_for(target)).collect::<Vec<_>>()
    };
    let (refreshing, held, fresh) = (Target::Resource(4), Target::Resource(3), Target::Resource(3));
    let mut last = None;
    for request in ask(&mut bot, &mut s, refreshing) {
        last = bot
            .parse_fetch_for(refreshing, request.fetch, &mut s, "botProfile", &[], reply(401, json!({})))
            .unwrap();
    }
    assert!(matches!(last, Some(Answer::Later(ref r)) if r.url.ends_with("auth/refresh")), "{last:?}");
    bot.0.app.library.replies.changed();
    for request in ask(&mut bot, &mut s, held) {
        last = bot
            .parse_fetch_for(held, request.fetch, &mut s, "botProfile", &[], reply(401, json!({})))
            .unwrap();
    }
    assert!(matches!(last, Some(Answer::Later(ref r)) if r.continuation.is_some()), "{last:?}");
    let detail =
        json!({ "data": { "id": "push", "kind": "push", "displayName": "Push Bot", "lastActivityAt": "2026-12-03T00:00:00Z", "posting": null, "fit": null } });
    let replies = [reply(200, detail), reply(200, json!({ "data": [] })), reply(200, json!({ "data": [] }))];
    for (request, reply) in ask(&mut bot, &mut s, fresh).iter().zip(replies) {
        last = bot.parse_fetch_for(fresh, request.fetch, &mut s, "botProfile", &[], reply).unwrap();
    }
    let Some(Answer::Now(value)) = last else {
        panic!("the newer call answers: {last:?}")
    };
    assert_eq!(shapes::ProfileData::from_value(&value).unwrap().id, "push");
}

#[test]
fn a_reply_for_a_fetch_no_call_owns_is_refused_and_the_newer_call_on_its_target_keeps_waiting_for_its_own() {
    use exact_runner::{Answer, DataSource, Target};
    let mut bot = crate::PushBot::default();
    let mut s = crate::shared::testing::store(&[(
        "session",
        &json!({ "accessToken": "a", "refreshToken": "r", "accessExpiresAt": 9e15 }).to_string(),
    )]);
    let target = Target::Resource(3);
    let ask = |bot: &mut crate::PushBot, s: &mut _| {
        let Answer::Later(first) = bot.answer_for(target, s, "botProfile", &[Value::str("push")]).unwrap() else {
            panic!("a request")
        };
        std::iter::once(first).chain(bot.more_for(target)).collect::<Vec<_>>()
    };
    let old = ask(&mut bot, &mut s);
    bot.forgotten(&s, &[]);
    let new = ask(&mut bot, &mut s);
    let stray = bot.parse_fetch_for(target, old[0].fetch, &mut s, "botProfile", &[], reply(200, json!({ "data": [] })));
    assert!(matches!(stray, Err(exact_runner::DataError::Unavailable(_))), "{stray:?}");
    let detail =
        json!({ "data": { "id": "push", "kind": "push", "displayName": "Push Bot", "lastActivityAt": "2026-12-03T00:00:00Z", "posting": null, "fit": null } });
    let replies = [reply(200, detail), reply(200, json!({ "data": [] })), reply(200, json!({ "data": [] }))];
    let mut last = None;
    for (request, reply) in new.iter().zip(replies) {
        last = bot.parse_fetch_for(target, request.fetch, &mut s, "botProfile", &[], reply).unwrap();
    }
    assert!(matches!(last, Some(Answer::Now(_))), "{last:?}");
}

fn notice_answer(world: &mut World) -> shapes::NoticeData {
    let id = run(world, "currentNotice", &[]).unwrap();
    world.settle();
    shapes::NoticeData::from_value(&shape(world.done.remove(&id).unwrap()).unwrap()).unwrap()
}

#[test]
fn the_banner_shows_the_server_notice_until_that_notice_is_closed() {
    let body =
        json!({ "data": { "key": "terms-1.1", "title": "약관이 바뀌어요", "body": "", "url": "https://push.example/terms", "effectiveOn": "2027-01-05" } });
    let mut world = World::new(&signed_in(), move |r: &exact_runner::Request| {
        r.url.ends_with("/me/notice").then(|| reply(200, body.clone()))
    });
    let shown = notice_answer(&mut world);
    assert_eq!((shown.shown, shown.key.as_str()), (true, "terms-1.1"));
    assert!(shown.title.starts_with('약'));
    assert!(matches!(
        start(&mut world.app, &mut world.store, "dismissNotice", &[Value::str("terms-1.1")])
            .unwrap()
            .unwrap(),
        Start::Now(_)
    ));
    assert_eq!(world.store.get("notice"), Some("terms-1.1"));
    assert!(!notice_answer(&mut world).shown);
}

#[test]
fn no_notice_or_a_failed_read_shows_no_banner() {
    let mut empty = World::new(&signed_in(), |_: &exact_runner::Request| Some(reply(200, json!({ "data": null }))));
    assert_eq!(notice_answer(&mut empty), shapes::NoticeData::default());
    let mut failed = World::new(&signed_in(), |_: &exact_runner::Request| {
        Some(reply(500, json!({ "error": { "code": "INTERNAL", "message": "x" } })))
    });
    assert_eq!(notice_answer(&mut failed), shapes::NoticeData::default());
}

#[test]
fn routines_read_the_contract_list_and_cancel_deletes() {
    let mut world = World::new(&signed_in(), |r: &exact_runner::Request| {
        let path = r.url.replace(crate::app::world::BASE, "");
        match (r.method.as_str(), path.as_str()) {
            ("GET", "/bots/b1/routines") => Some(reply(
                200,
                json!({"data": {"routines": [{
                    "id": "r1",
                    "botId": "b1",
                    "kind": "check",
                    "intervalMinutes": 240,
                    "enabled": true,
                    "consecutiveFailures": 0,
                    "disabledReason": null,
                    "lastRunAt": null,
                    "nextRunAt": "2026-12-22T00:00:00Z"
                }]}}),
            )),
            ("DELETE", "/routines/r1") => Some(reply(200, json!({"data": {"deleted": true}}))),
            _ => Some(reply(404, json!({"error": {"code": "NOT_FOUND", "message": ""}}))),
        }
    });
    let id = run(&mut world, "botRoutines", &[Value::str("b1")]).unwrap();
    world.settle();
    let value = shape(world.done.remove(&id).unwrap()).unwrap();
    let parsed = shapes::BotRoutines::from_value(&value).unwrap();
    assert_eq!(parsed.items.len(), 1);
    assert_eq!(parsed.items[0].id, "r1");
    assert_eq!(parsed.items[0].interval_minutes, 240.0);
    assert!(parsed.items[0].enabled);

    let id = run(&mut world, "deleteRoutine", &[Value::str("r1")]).unwrap();
    world.settle();
    let reply = shapes::Reply::from_value(&shape(world.done.remove(&id).unwrap()).unwrap()).unwrap();
    assert!(reply.ok);
    assert_eq!(world.paths(), ["GET /bots/b1/routines", "DELETE /routines/r1"]);
}

#[test]
fn a_first_list_is_given_up_after_eight_seconds_and_says_it_failed() {
    let limit = Rc::new(Cell::new(None));
    let seen = limit.clone();
    let mut world = World::new(&signed_in(), move |request| {
        if request.url.ends_with("/bots") {
            seen.set(request.timeout_ms);
        }
        Some(Outcome::Failed {
            kind: FailureKind::Timeout,
            message: "timed out".into(),
        })
    });
    let silent = Rc::new(Cell::new(true));
    let held = silent.clone();
    world.hold = Box::new(move |_| held.get());
    let id = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    assert!(!world.done.contains_key(&id));
    silent.set(false);
    world.settle();
    assert_eq!(limit.get(), Some(8_000));
    let home = shapes::BotsData::from_value(&shape(world.done.remove(&id).unwrap()).unwrap()).unwrap();
    assert_eq!((home.loaded, home.failed), (false, true));
}

#[test]
fn with_an_expired_token_and_no_server_the_first_list_fails_without_waiting_for_a_renewal() {
    let expired = [(
        "session",
        json!({ "accessToken": "a", "refreshToken": "r", "accessExpiresAt": 1.0 }).to_string(),
    )];
    let mut world = World::new(&expired, |request| {
        (!request.url.ends_with("/auth/refresh")).then(|| Outcome::Failed {
            kind: FailureKind::Timeout,
            message: "timed out".into(),
        })
    });
    let id = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    let home = shapes::BotsData::from_value(&shape(world.done.remove(&id).unwrap()).unwrap()).unwrap();
    assert_eq!((home.loaded, home.failed), (false, true));
    assert_eq!(world.paths(), ["GET /bots"]);
}

fn ask(world: &mut World, source: &str, args: &[Value]) -> Value {
    match run(world, source, args) {
        Some(id) => {
            world.settle();
            shape(world.done.remove(&id).unwrap()).unwrap()
        }
        None => panic!("{source} answered at once"),
    }
}

fn home_kept(world: &mut World) -> shapes::BotsHomeKept {
    shapes::BotsHomeKept::from_value(&ask(world, "botsHomeKept", &[])).unwrap()
}

fn kept_files(world: &World) -> usize {
    world.stored.keys().filter(|key| key.starts_with(crate::app::cache::DIR)).count()
}

fn a_company_list() -> Outcome {
    reply(
        200,
        json!({ "data": [{ "id": "b1", "kind": "company", "displayName": "푸시", "color": "teal", "revision": 1, "lastActivityAt": "2026-12-03T00:00:00Z" }] }),
    )
}

fn after_a_read_as_u1(then: Rc<Cell<u16>>) -> World {
    let mut world = World::new(&signed_in(), move |_| {
        Some(match then.get() {
            200 => a_company_list(),
            0 => Outcome::Failed {
                kind: FailureKind::Network,
                message: "offline".into(),
            },
            status => reply(status, json!({ "error": { "code": "X", "message": "x" } })),
        })
    });
    world.app.user_id = "u1".into();
    ask(&mut world, "bots", &[]);
    world
}

#[test]
fn the_kept_home_answers_the_bots_of_the_last_read_without_asking_the_server() {
    let server = Rc::new(Cell::new(200));
    let mut world = after_a_read_as_u1(server.clone());
    server.set(0);
    let asked = world.calls.len();
    let kept = home_kept(&mut world);
    assert_eq!(kept.data.companies.iter().map(|bot| bot.id.as_str()).collect::<Vec<_>>(), ["b1"]);
    assert!(!kept.saved_line.is_empty());
    assert_eq!(world.calls.len(), asked);
}

#[test]
fn a_phone_with_nothing_kept_answers_no_bots() {
    let mut world = World::new(&signed_in(), |_| Some(a_company_list()));
    world.app.user_id = "u1".into();
    assert!(!home_kept(&mut world).data.loaded);
}

#[test]
fn the_home_kept_for_another_account_is_not_shown_and_is_removed() {
    let mut world = after_a_read_as_u1(Rc::new(Cell::new(200)));
    world.app.user_id = "u2".into();
    assert!(!home_kept(&mut world).data.loaded);
    assert_eq!(kept_files(&world), 0);
}

#[test]
fn a_refused_list_takes_the_kept_home_away_and_a_server_error_does_not() {
    for (status, kept) in [(401, false), (403, false), (500, true)] {
        let server = Rc::new(Cell::new(200));
        let mut world = after_a_read_as_u1(server.clone());
        server.set(status);
        let id = run(&mut world, "bots", &[]).unwrap();
        world.settle();
        world.done.remove(&id);
        assert_eq!(home_kept(&mut world).data.loaded, kept, "{status}");
    }
}

#[test]
fn bots_agenda_and_notice_read_at_once_are_all_kept() {
    let mut world = World::new(&signed_in(), |r: &exact_runner::Request| {
        Some(if r.url.ends_with("/bots") {
            a_company_list()
        } else {
            reply(200, json!({ "data": { "counts": { "needsMe": 0, "inProgress": 0, "doneToday": 0 } } }))
        })
    });
    world.app.user_id = "u1".into();
    for source in ["bots", "agenda", "currentNotice"] {
        run(&mut world, source, &[]);
    }
    world.settle();
    let saved = String::from_utf8_lossy(&world.stored[&format!("{}/u1.json", crate::app::cache::DIR)]).to_string();
    for name in ["\"bots\":", "\"agenda\":", "\"notice\":"] {
        assert!(saved.contains(name), "{name} {saved}");
    }
}

fn saved_home(world: &World) -> String {
    String::from_utf8_lossy(&world.stored[&format!("{}/u1.json", crate::app::cache::DIR)]).to_string()
}

#[test]
fn only_what_the_home_shows_is_written_to_the_phone() {
    let token = "sk-test-aaaaaaaaaaaaaaaaaaaaaaaa";
    let mut world = World::new(&signed_in(), move |r: &exact_runner::Request| {
        Some(if r.url.ends_with("/bots") {
            let bot = json!({ "id": "b1", "kind": "company", "displayName": "푸시", "createdAt": "2026-12-01T00:00:00Z", "postingUrl": "https://example.com/1",
                "lastActivityAt": "2026-12-03T00:00:00Z", "lastMessage": { "preview": token, "at": "x" },
                "activity": { "phase": "waiting", "since": "2026-12-03T00:00:00Z", "cardTitle": token, "cardId": "c1" } });
            reply(200, json!({ "data": [bot], "limit": { "plan": "FREE" } }))
        } else if r.url.ends_with("/notice") {
            reply(200, json!({ "data": { "key": "n1", "title": "공지", "extra": token } }))
        } else {
            let counts = json!({ "needsMe": 1, "inProgress": 0, "doneToday": 0 });
            reply(
                200,
                json!({ "data": { "counts": counts, "sections": [{ "section": "needsMe", "items": [{ "token": token }], "nextCursor": null }] } }),
            )
        })
    });
    world.app.user_id = "u1".into();
    for source in ["bots", "agenda", "currentNotice"] {
        run(&mut world, source, &[]);
    }
    world.settle();
    let saved = saved_home(&world);
    for absent in ["limit", "createdAt", "postingUrl", "cardId", "extra", "needsMe\",", token] {
        assert!(!saved.contains(absent), "{absent} {saved}");
    }
    assert!(saved.contains("\"sections\":[]") && saved.contains("[redacted]"), "{saved}");
}

#[test]
fn a_sign_out_and_a_401_empty_the_home_held_in_memory() {
    let server = Rc::new(Cell::new(200));
    let mut world = after_a_read_as_u1(server.clone());
    assert!(!world.app.library.kept_home.is_empty());
    server.set(401);
    let id = run(&mut world, "bots", &[]).unwrap();
    world.settle();
    world.done.remove(&id);
    assert!(world.app.library.kept_home.is_empty());

    let mut world = after_a_read_as_u1(Rc::new(Cell::new(200)));
    world.run(crate::features::auth::SignOut::default());
    assert!(world.app.library.kept_home.is_empty());
}
