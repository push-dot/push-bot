use exact_runner::Outcome;

use super::upload::{accept_upload, fail_upload_reply};
use crate::app::App;
use crate::features::chat::constants::KEPT_UPLOAD_MS;
use crate::features::files::uploaded;
use crate::shared::utils::constants::HTTP_UNAUTHORIZED;

pub type Upload = (String, String);

pub(super) fn upload_held(app: &mut App, bot: &str) -> bool {
    let chat = app.chat();
    let s = chat.sessions.of(bot);
    let waiting = s.sending_accept_at > 0.0;
    let local = s.sending_id.clone();
    waiting && chat.uploads.values().any(|(held, sending)| held == bot && *sending == local)
}

pub fn upload_leaving(app: &mut App) -> Option<Upload> {
    app.chat().leaving.take()
}

pub fn keep_upload(app: &mut App, token: u64, upload: Upload, now: f64) -> bool {
    let chat = app.chat();
    let s = chat.sessions.of(&upload.0);
    if s.sending_id != upload.1 || s.sending.is_none() {
        return false;
    }
    s.sending_accept_at = now + KEPT_UPLOAD_MS;
    chat.uploads.retain(|_, held| *held != upload);
    chat.uploads.insert(token, upload);
    true
}

pub fn take_aborted_uploads(app: &mut App) -> Vec<u64> {
    std::mem::take(&mut app.chat().aborted)
}

pub fn upload_landed(app: &mut App, token: u64, now: f64, outcome: Outcome) -> bool {
    let Some((bot, local)) = app.chat().uploads.remove(&token) else {
        return false;
    };
    let s = app.chat().sessions.of(&bot);
    if s.sending_id != local || !s.send_interrupted || !s.sending.as_ref().is_some_and(|sending| sending.file.is_some()) {
        return false;
    }
    s.version += 1.0;
    s.sending_accept_at = 0.0;
    if matches!(&outcome, Outcome::Response(response) if response.status == HTTP_UNAUTHORIZED) {
        return true;
    }
    match uploaded(outcome) {
        Ok(made) => {
            if let Some(scan) = accept_upload(app, &bot, &local, &made).1 {
                app.chat().sessions.of(&bot).orphans.insert(scan.body_path);
            }
        }
        Err(failure) => fail_upload_reply(app, &bot, now, &failure),
    }
    true
}
