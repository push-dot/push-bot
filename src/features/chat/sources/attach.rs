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
    staged: bool,
}

impl Attach {
    pub fn new(bot: String, picked: Picked) -> Attach {
        Attach {
            bot,
            picked,
            id: String::new(),
            reader: None,
            staged: false,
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

    fn unreadable(&self, app: &App) -> Next {
        let language = app_language(app);
        self.answer(
            false,
            catalog_text(language, "files.unreadable.title", &[]),
            catalog_text(language, "files.unreadable.body", &[]),
            String::new(),
        )
    }

    fn page_limit(&self, app: &App, count: usize) -> Next {
        let language = app_language(app);
        let count = count.to_string();
        self.answer(
            false,
            catalog_text(language, "files.rejected.title", &[]),
            catalog_text(language, "files.scan.pageLimit", &[("count", &count)]),
            String::new(),
        )
    }

    fn too_long(&self, app: &App) -> Next {
        let language = app_language(app);
        self.answer(
            false,
            catalog_text(language, "files.rejected.title", &[]),
            catalog_text(language, "files.scan.tooLong", &[]),
            String::new(),
        )
    }

    fn write_failed(&self, app: &App) -> Next {
        let language = app_language(app);
        self.answer(
            false,
            catalog_text(language, "files.failed.title", &[]),
            catalog_text(language, "files.failed.retry", &[]),
            String::new(),
        )
    }

    fn cancelled(&self) -> Next {
        self.answer(false, String::new(), String::new(), String::new())
    }

    fn finish(&mut self, app: &mut App) -> Next {
        self.staged = true;
        next_delete(app).unwrap_or_else(|| self.answer(true, String::new(), String::new(), String::new()))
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
        if self.staged {
            return self.finish(app);
        }
        if self.reader.is_none() {
            self.id = app.library().files.next_id(now);
            if let Some(refusal) = refusal_of(app_language(app), &self.picked, UploadPurpose::Chat) {
                return self.answer(false, refusal.title, refusal.body, String::new());
            }
        }
        let reader = self.reader.get_or_insert_with(|| ScanReader::new(self.picked.clone(), self.id.clone()));
        match reader.step(now, got) {
            Read::Need(need) => Next::Need(need),
            Read::Raw => {
                self.stage_raw(app);
                self.finish(app)
            }
            Read::Body(scan) => {
                self.stage_scan(app, scan);
                self.finish(app)
            }
            Read::PageLimit(count) => self.page_limit(app, count),
            Read::TooLong => self.too_long(app),
            Read::Unreadable => self.unreadable(app),
            Read::Cancelled => self.cancelled(),
            Read::WriteFailed => self.write_failed(app),
        }
    }
}
