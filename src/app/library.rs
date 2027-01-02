use exact_runner::{DataError, Value};

use crate::app::cache::Refusals;
use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::features::materials::{Feed, Stage};

#[derive(Debug, Default)]
pub struct Library {
    sign_in: u64,
    cache_clear_pending: bool,
    pub refusals: Refusals,
    pub kept_home: std::collections::BTreeMap<&'static str, (u64, u64, f64, serde_json::Value)>,
    pub intents: crate::app::intents::Intents,
    pub replies: crate::app::replies::Replies,
    pub materials: Feed,
    pub stage: Stage,
    pub applications: crate::features::applications::Feed,
    pub files: crate::features::files::Shared,
    pub views: crate::app::kept_views::Views,
}

impl Library {
    pub fn sync(&mut self, sign_in: u64) {
        self.views.sync(sign_in);
        if self.sign_in != sign_in {
            self.sign_in = sign_in;
            self.cache_clear_pending = true;
            self.materials.clear();
            self.stage.clear();
            self.applications.clear();
            self.kept_home.clear();
            self.intents.clear();
        }
    }

    pub fn take_cache_clear(&mut self) -> bool {
        std::mem::take(&mut self.cache_clear_pending)
    }
}

pub fn flow(source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    crate::features::materials::flow(source, args)
        .or_else(|| crate::features::applications::flow(source, args))
        .or_else(|| crate::features::files::flow(source, args))
        .or_else(|| crate::app::intents::flow(source, args))
        .map(|flow| Ok(Start::Flow(flow)))
}

pub fn owns(source: &str) -> bool {
    [
        &crate::features::materials::SOURCES[..],
        &crate::features::applications::SOURCES[..],
        &crate::features::files::SOURCES[..],
        &crate::app::intents::SOURCES[..],
    ]
    .iter()
    .any(|sources| sources.contains(&source))
        || crate::app::kept_views::owns(source)
}

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(answer) => answer.map_err(|f| crate::features::auth::failed(&f.message)),
        _ => Err(crate::features::auth::failed("not a library answer")),
    }
}
