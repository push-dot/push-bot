use exact_runner::Store;

use super::owned::ChatFlow;
use super::sweep::next_delete;
use crate::app::flow::{Got, Next, Reply};
use crate::app::App;
use crate::features::files::{refusal_of, Picked, Read, ScanReader, ScannedUpload, UploadPurpose};
use crate::features::materials::Staged;
use crate::shapes::{self, ContractValue};
use crate::shared::infra::language::app_language;
use crate::shared::utils::catalog::catalog_text;

pub struct Attach {
    bot: String,
    picked: Picked,
    id: String,
    reader: Option<ScanReader>,
    ended: Option<(bool, String, String)>,
}

impl Attach {
    pub fn new(bot: String, picked: Picked) -> Attach {
        Attach {
            bot,
            picked,
            id: String::new(),
            reader: None,
            ended: None,
        }
    }

    fn answer(&self, ok: bool, title: String, body: String, notice: String) -> Next {
        Next::Done(Reply::Answer(Ok(shapes::Uploaded {
            ok,
            id: String::new(),
            name: self.picked.name.clone(),
            error_title: title,
            error_body: body,
            notice,
        }
        .to_value())))
    }

    fn end(&mut self, app: &mut App, ok: bool, title: String, body: String) -> Next {
        if !ok {
            app.library().stage.forget_file(&self.picked.path);
        }
        self.ended = Some((ok, title, body));
        self.finish(app)
    }

    fn finish(&mut self, app: &mut App) -> Next {
        next_delete(app).unwrap_or_else(|| {
            let (ok, title, body) = self.ended.clone().unwrap_or_default();
            self.answer(ok, title, body, String::new())
        })
    }

    fn refused(&mut self, app: &mut App, title: &str, body: &str, args: &[(&str, &str)]) -> Next {
        let language = app_language(app);
        let (title, body) = (catalog_text(language, title, &[]), catalog_text(language, body, args));
        self.end(app, false, title, body)
    }

    fn stage_raw(&self, app: &mut App) {
        app.library().stage.stage(
            &self.bot,
            Staged {
                kind: "picked".into(),
                id: "file".into(),
                title: self.picked.name.clone(),
                file: Some(self.picked.clone()),
                scan: None,
            },
        );
    }

    fn stage_scan(&self, app: &mut App, scan: ScannedUpload) {
        app.library().stage.stage(
            &self.bot,
            Staged {
                kind: "picked".into(),
                id: "file".into(),
                title: self.picked.name.clone(),
                file: Some(self.picked.clone()),
                scan: Some(scan),
            },
        );
    }
}

impl ChatFlow for Attach {
    fn bot(&self) -> Option<&str> {
        Some(&self.bot)
    }

    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        if self.ended.is_some() {
            return self.finish(app);
        }
        if self.reader.is_none() {
            self.id = app.library().files.next_id(now);
            if let Some(refusal) = refusal_of(app_language(app), &self.picked, UploadPurpose::Chat) {
                return self.end(app, false, refusal.title, refusal.body);
            }
        }
        let reader = self.reader.get_or_insert_with(|| ScanReader::new(self.picked.clone(), self.id.clone()));
        match reader.step(now, got, app.web) {
            Read::Need(need) => Next::Need(need),
            Read::Raw => {
                self.stage_raw(app);
                self.end(app, true, String::new(), String::new())
            }
            Read::Body(scan) => {
                self.stage_scan(app, scan);
                self.end(app, true, String::new(), String::new())
            }
            Read::PageLimit(count) => {
                let count = count.to_string();
                self.refused(app, "files.rejected.title", "files.scan.pageLimit", &[("count", &count)])
            }
            Read::PicturePageLimit(count) => {
                let count = count.to_string();
                self.refused(app, "files.rejected.title", "files.scan.picturePageLimit", &[("count", &count)])
            }
            Read::TooLong => self.refused(app, "files.rejected.title", "files.scan.tooLong", &[]),
            Read::Unreadable => self.refused(app, "files.unreadable.title", "files.unreadable.body", &[]),
            Read::WriteFailed => self.refused(app, "files.failed.title", "files.failed.retry", &[]),
            Read::Cancelled => self.end(app, false, String::new(), String::new()),
        }
    }
}
