use serde_json::json;

use super::{Step, Upload};
use crate::app::flow::{Need, Next, Reply};
use crate::app::App;
use crate::features::code::api::{inline_upload_need, multipart_file, upload_need};
use crate::features::code::constants::ATTACHMENT_WRITE_BYTES;
use crate::shapes::{self, ContractValue};
use crate::shared::utils::sensitive::mask;

impl Upload {
    pub(super) fn send(&mut self, app: &mut App, now: f64, name: &str, mime: &str, bytes: &[u8]) -> Next {
        self.body = multipart_file(&self.boundary, &mask(name, now).text, mime, bytes);
        if app.web {
            self.at = Step::Posting;
            return Next::Need(inline_upload_need(&self.boundary, std::mem::take(&mut self.body)));
        }
        self.body_path = format!("app:/tmp/picked/upload-{}.multipart", app.library().files.next_id(now));
        self.write(0)
    }

    fn write(&mut self, from: usize) -> Next {
        let to = self.body.len().min(from + ATTACHMENT_WRITE_BYTES);
        let op = if from == 0 { "fs.writeFile" } else { "fs.appendFile" };
        self.at = Step::Writing(to);
        Next::Need(Need::Storage(op, json!({ "path": self.body_path, "bytes": &self.body[from..to] })))
    }

    pub(super) fn written(&mut self, to: usize) -> Next {
        if to < self.body.len() {
            return self.write(to);
        }
        self.body = Vec::new();
        self.at = Step::Posting;
        Next::Need(upload_need(&self.boundary, &self.body_path))
    }

    pub(super) fn silently(&mut self) -> Next {
        let done = self.shape_value(false, String::new(), self.name.clone(), String::new(), self.size, String::new(), String::new());
        let reply = Reply::Answer(Ok(done.clone().to_value()));
        self.cleanup_with(reply, done)
    }

    pub(super) fn without_body(&mut self, next: Next) -> Next {
        let Next::Done(Reply::Answer(Ok(value))) = &next else {
            return next;
        };
        if self.body_path.is_empty() {
            return next;
        }
        self.final_reply = shapes::CodeUpload::from_value(value);
        self.body = Vec::new();
        self.at = Step::Removing;
        Next::Need(Need::Storage("fs.rm", json!({ "path": std::mem::take(&mut self.body_path) })))
    }
}
