use exact_runner::{Store, Value};
use serde_json::json;

use crate::app::flow::{Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::features::auth::SHARE_DIR;
use crate::features::files::file_name_of;
use crate::shapes::{self, ContractValue};
use crate::shared::infra::language::app_text;

pub const DIR: &str = "app:/cache/share/feedback";

const FAILED_TITLE: &str = "my.screenshot.failedTitle";
const FAILED_BODY: &str = "common.tryAgainLater";

fn answer(value: impl ContractValue) -> Next {
    Next::Done(Reply::Answer(Ok(value.to_value())))
}

fn saved(ok: bool, path: String, name: String, error_title: String, error_body: String) -> Next {
    answer(shapes::SavedFile {
        ok,
        path,
        name,
        error_title,
        error_body,
    })
}

pub struct StageScreenshot {
    path: String,
    name: String,
    step: u8,
}

impl StageScreenshot {
    pub fn new(path: &str, name: &str) -> StageScreenshot {
        StageScreenshot {
            path: path.into(),
            name: name.into(),
            step: 0,
        }
    }
}

impl Flow for StageScreenshot {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match self.step {
            0 => {
                self.step = 1;
                if !self.path.starts_with("app:/tmp/picked/") || self.name.is_empty() {
                    return saved(
                        false,
                        String::new(),
                        self.name.clone(),
                        app_text(app, FAILED_TITLE, &[]),
                        app_text(app, FAILED_BODY, &[]),
                    );
                }
                Next::Need(Need::Storage("fs.rm", json!({ "path": DIR })))
            }
            1 => {
                self.step = 2;
                Next::Need(Need::Storage("fs.mkdir", json!({ "path": SHARE_DIR })))
            }
            2 => {
                self.step = 3;
                Next::Need(Need::Storage("fs.mkdir", json!({ "path": DIR })))
            }
            3 => {
                self.step = 4;
                let name = file_name_of(&self.name);
                Next::Need(Need::Storage(
                    "fs.copyFile",
                    json!({ "path": self.path, "destination": format!("{DIR}/{name}") }),
                ))
            }
            _ => match got {
                Got::Storage(Ok(_)) => {
                    let name = file_name_of(&self.name);
                    saved(true, format!("{DIR}/{name}"), name, String::new(), String::new())
                }
                _ => saved(
                    false,
                    String::new(),
                    self.name.clone(),
                    app_text(app, FAILED_TITLE, &[]),
                    app_text(app, FAILED_BODY, &[]),
                ),
            },
        }
    }
}

#[derive(Debug, Default)]
pub struct ClearScreenshot {
    started: bool,
}

impl Flow for ClearScreenshot {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, _got: Got) -> Next {
        if !self.started {
            self.started = true;
            return Next::Need(Need::Storage("fs.rm", json!({ "path": DIR })));
        }
        answer(shapes::Done { ok: true })
    }
}

pub fn start(source: &str, args: &[Value]) -> Option<Box<dyn Flow>> {
    let text = |at: usize| args.get(at).and_then(Value::as_str).unwrap_or_default();
    match source {
        "feedbackScreenshot" => Some(Box::new(StageScreenshot::new(text(0), text(1)))),
        "feedbackScreenshotClear" => Some(Box::new(ClearScreenshot::default())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use exact_runner::Value;
    use serde_json::json;

    use super::*;
    use crate::app::runtime::Start;
    use crate::app::world::{World, BASE};
    use crate::shared::testing::reply;

    fn run(world: &mut World, source: &str, args: &[Value]) -> Reply {
        let start = crate::features::my::start(&mut world.app, &mut world.store, source, args)
            .expect("a feedback source")
            .expect("a feedback flow");
        match start {
            Start::Flow(flow) => {
                let id = world.spawn_boxed(flow);
                world.settle();
                world.done.remove(&id).expect("the feedback flow finished")
            }
            Start::Now(_) => panic!("expected a flow"),
        }
    }

    fn saved_of(reply: Reply) -> shapes::SavedFile {
        match reply {
            Reply::Answer(Ok(value)) => shapes::SavedFile::from_value(&value).expect("a saved file"),
            other => panic!("expected a saved file answer, got {other:?}"),
        }
    }

    #[test]
    fn a_picked_photo_is_copied_into_the_share_folder_and_cancel_removes_it() {
        let mut world = World::new(&[], |_request| Some(reply(200, json!({ "data": {} }))));
        world.stored.insert("app:/tmp/picked/1.png".into(), b"png".to_vec());
        let staged = saved_of(run(
            &mut world,
            "feedbackScreenshot",
            &[Value::str("app:/tmp/picked/1.png"), Value::str("사진.png")],
        ));
        assert!(staged.ok);
        assert_eq!(staged.path, "app:/cache/share/feedback/사진.png");
        assert_eq!(
            world.stored.get("app:/cache/share/feedback/사진.png").map(Vec::as_slice),
            Some(b"png".as_slice())
        );
        assert!(matches!(run(&mut world, "feedbackScreenshotClear", &[]), Reply::Answer(Ok(_))));
        assert!(!world.stored.keys().any(|path| path.starts_with(DIR)));
    }

    #[test]
    fn settings_fill_the_support_mail_with_diagnostics_but_no_account_identifier() {
        let mut world = World::new(&[], |request| {
            let path = request.url.replace(BASE, "");
            let body = if path.ends_with("/me/settings") || path.ends_with("/me/consents") {
                json!({ "data": {} })
            } else {
                json!({ "data": {} })
            };
            Some(reply(200, body))
        });
        world.app.user_id = "user-123".into();
        world.app.version = "1.2.3".into();
        world.app.build = "45".into();
        world.stored.insert(
            crate::app::diagnostics::FILE.into(),
            br#"{"runs":[{"startedAt":1,"appVersion":"1.2.3","build":"45","steps":[{"step":"access","ms":12,"code":"network"}]}]}"#.to_vec(),
        );
        let value = match run(&mut world, "meSettings", &[]) {
            Reply::Answer(Ok(value)) => value,
            other => panic!("expected settings, got {other:?}"),
        };
        let settings = shapes::MySettings::from_value(&value).expect("settings");
        assert!(settings.support_body.contains("앱 버전: 1.2.3"));
        assert!(settings.support_body.contains("빌드: 45"));
        assert!(settings.support_body.contains("화면: 마이"));
        assert!(settings.support_body.contains("access 12ms network"));
        assert!(settings.support_url.starts_with("mailto:support@push.devcyjoon.tech?body="));
        for secret in ["user-123", "accountId", "userId", "accessToken"] {
            assert!(!settings.support_body.contains(secret), "{secret} leaked");
            assert!(!settings.support_url.contains(secret), "{secret} leaked");
        }
    }

    #[test]
    fn a_path_outside_the_picked_folder_is_refused() {
        let mut world = World::new(&[], |_request| Some(reply(200, json!({ "data": {} }))));
        let staged = saved_of(run(
            &mut world,
            "feedbackScreenshot",
            &[Value::str("app:/data/secret.png"), Value::str("secret.png")],
        ));
        assert!(!staged.ok);
        assert!(staged.path.is_empty());
        assert!(!world.stored.keys().any(|path| path.starts_with(DIR)));
    }
}
