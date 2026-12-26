mod career;
mod chat;
pub(super) mod docs;
mod feed;
mod kept;
mod listed;
mod materials;
mod shape;
mod stage;
mod versions;

use exact_runner::Value;

pub use feed::Feed;
pub use stage::{Stage, Staged};

use crate::app::diagnostics::DropLog;
use crate::app::flow::Flow;
use crate::app::steps::Fetched;
use crate::shapes::{self, ContractValue};

fn text(args: &[Value], i: usize) -> String {
    args.get(i).and_then(Value::as_str).unwrap_or_default().to_string()
}

pub(super) fn one(got: Vec<Fetched>) -> Fetched {
    got.into_iter().next().unwrap_or(Ok(None))
}

fn number(args: &[Value], i: usize) -> f64 {
    args.get(i).and_then(Value::as_number).unwrap_or_default()
}

pub const SOURCES: [&str; 30] = [
    "materials",
    "materialsKept",
    "moreMaterials",
    "chatMaterials",
    "docVersions",
    "docVersionDiff",
    "restoreVersion",
    "materialDetail",
    "removeMaterial",
    "restoreMaterial",
    "addLink",
    "linkDraft",
    "titleInfo",
    "botChoices",
    "stageAttachment",
    "docView",
    "docMarks",
    "docName",
    "docListed",
    "docPreview",
    "docShareLink",
    "docShareRevoke",
    "setBaseDoc",
    "renameDoc",
    "duplicateDoc",
    "convertDoc",
    "careerEvidence",
    "careerEvidenceItem",
    "saveCareerEvidence",
    "archiveCareerEvidence",
];

pub fn flow(source: &str, args: &[Value]) -> Option<Box<dyn Flow>> {
    let (a, b, c) = (text(args, 0), text(args, 1), text(args, 2));
    Some(match source {
        "materials" => Box::new(DropLog::new(feed::Load::new(&a, &b, number(args, 2)))),
        "materialsKept" => Box::new(kept::Kept::new(shape::tab_of(&a)?, &a, &b)),
        "moreMaterials" => Box::new(feed::More::new(&a, &b, number(args, 2))),
        "chatMaterials" => Box::new(chat::ChatMaterials::new(&a)),
        "docVersions" => Box::new(versions::Versions::new(&a)),
        "docVersionDiff" => Box::new(versions::Compare::new(&a, &b)),
        "restoreVersion" => Box::new(versions::Restore::new(&a, &b)),
        "materialDetail" => Box::new(materials::detail(&a, &b)),
        "removeMaterial" => Box::new(materials::remove(&a, &b, &c)),
        "restoreMaterial" => Box::new(materials::restore(&a, &b)),
        "addLink" => Box::new(materials::add_link(&a, &b)),
        "linkDraft" => Box::new(materials::link_draft(&a, &b)),
        "titleInfo" => Box::new(materials::title_info(&a)),
        "botChoices" => Box::new(materials::bot_choices()),
        "stageAttachment" => Box::new(materials::stage(&a, &b, &c, &text(args, 3))),
        "docView" => Box::new(docs::View::new(&a, &b, &c)),
        "docName" => Box::new(docs::Name::new(&a, &b)),
        "docListed" => Box::new(listed::Listed::new(&a, &b)),
        "docMarks" => Box::new(docs::marks(
            args.first().and_then(Vec::<shapes::DocSection>::from_value).unwrap_or_default(),
            args.get(1).and_then(Vec::<shapes::ProfileCareer>::from_value).unwrap_or_default(),
            args.get(2).and_then(Vec::<shapes::ProfileProject>::from_value).unwrap_or_default(),
        )),
        "docPreview" => Box::new(docs::paper(&a, &b)),
        "docShareLink" => Box::new(docs::share_link(&a)),
        "docShareRevoke" => Box::new(docs::revoke_share(&a)),
        "setBaseDoc" => Box::new(docs::set_base(&a)),
        "renameDoc" => Box::new(docs::Rename::new(&a, &b, &c)),
        "duplicateDoc" => Box::new(docs::Duplicate::new(&a)),
        "convertDoc" => Box::new(docs::convert(&a)),
        "careerEvidence" => Box::new(career::list(number(args, 0))),
        "careerEvidenceItem" => Box::new(career::item(&a)),
        "saveCareerEvidence" => Box::new(career::save(
            &a,
            number(args, 1),
            &b,
            &c,
            &text(args, 4),
            &text(args, 5),
            args.get(6).and_then(Vec::<String>::from_value).unwrap_or_default(),
        )),
        "archiveCareerEvidence" => Box::new(career::archive(&a, number(args, 1))),
        _ => return None,
    })
}
