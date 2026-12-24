use exact_runner::Store;
use serde_json::Value;

use super::one;
use super::shape::view as shape_view;
use crate::app::flow::{Flow, Got, Next};
use crate::app::steps::Steps;
use crate::app::App;
use crate::features::materials::api::{get_chat_materials, page as page_of};
use crate::features::materials::{materials_view, MaterialTab};
use crate::shapes::ContractValue;
use crate::shared::api::errors::malformed_failure;
use crate::shared::infra::language::app_language;

pub struct ChatMaterials {
    steps: Steps,
}

impl ChatMaterials {
    pub fn new(bot: &str) -> ChatMaterials {
        let steps = Steps::new(vec![get_chat_materials(bot)], |app, store, now, got| {
            let raw = match one(got) {
                Ok(v) => v.unwrap_or(Value::Null),
                Err(failure) => return Err(failure),
            };
            let Some(page) = page_of(&raw) else {
                return Err(malformed_failure(200));
            };
            let view = materials_view(app_language(app), &page, MaterialTab::All, "", &app.time_zone(store).at(now));
            Ok(shape_view(&view).to_value())
        });
        ChatMaterials { steps }
    }
}

impl Flow for ChatMaterials {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        self.steps.step(app, store, now, got)
    }
}
