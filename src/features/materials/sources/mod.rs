mod constants;
mod docs;
#[cfg(test)]
mod docs_tests;
mod feed;
#[cfg(test)]
pub(crate) mod kit;
mod once;
#[cfg(test)]
pub(crate) mod parity;
mod reads;
mod shape;
mod sources;
mod stage;
#[cfg(test)]
mod tests;
pub(crate) mod wire;

use exact_runner::Value;

pub use constants::MAX_ATTACHMENTS;
pub use feed::Feed;
pub use stage::{Stage, Staged};

use crate::infra::flow::Flow;

#[derive(Debug, Default)]
pub struct Library {
    sign_in: u64,
    pub materials: Feed,
    pub stage: Stage,
    pub applications: crate::features::applications::Feed,
    pub files: crate::features::files::Shared,
}

impl Library {
    pub fn sync(&mut self, sign_in: u64) {
        if self.sign_in != sign_in {
            self.sign_in = sign_in;
            self.materials.clear();
            self.stage.clear();
            self.applications.clear();
        }
    }
}

fn text(args: &[Value], i: usize) -> String {
    args.get(i).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn number(args: &[Value], i: usize) -> f64 {
    args.get(i).and_then(Value::as_number).unwrap_or_default()
}

pub const SOURCES: [&str; 17] = [
    "materials",
    "moreMaterials",
    "materialDetail",
    "removeMaterial",
    "restoreMaterial",
    "addLink",
    "linkDraft",
    "titleInfo",
    "botChoices",
    "stageAttachment",
    "docView",
    "docName",
    "docPreview",
    "setBaseDoc",
    "renameDoc",
    "duplicateDoc",
    "convertDoc",
];

pub fn flow(source: &str, args: &[Value]) -> Option<Box<dyn Flow>> {
    let (a, b, c) = (text(args, 0), text(args, 1), text(args, 2));
    Some(match source {
        "materials" => Box::new(feed::Load::new(&a, &b, number(args, 2))),
        "moreMaterials" => Box::new(feed::More::new(&a, &b, number(args, 2))),
        "materialDetail" => Box::new(sources::detail(&a, &b)),
        "removeMaterial" => Box::new(sources::remove(&a, &b, &c)),
        "restoreMaterial" => Box::new(sources::restore(&a, &b)),
        "addLink" => Box::new(sources::add_link(&a, &b)),
        "linkDraft" => Box::new(sources::link_draft(&a, &b)),
        "titleInfo" => Box::new(sources::title_info(&a)),
        "botChoices" => Box::new(sources::bot_choices()),
        "stageAttachment" => Box::new(sources::stage(&a, &b, &c, &text(args, 3))),
        "docView" => Box::new(docs::View::new(&a, &b, &c)),
        "docName" => Box::new(docs::Name::new(&a, &b)),
        "docPreview" => Box::new(docs::Paper::new(&a, &b)),
        "setBaseDoc" => Box::new(docs::set_base(&a)),
        "renameDoc" => Box::new(docs::Rename::new(&a, &b, &c)),
        "duplicateDoc" => Box::new(docs::Duplicate::new(&a)),
        "convertDoc" => Box::new(docs::convert(&a)),
        _ => return None,
    })
}
