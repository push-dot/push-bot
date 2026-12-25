use exact_runner::Store;

use crate::app::flow::{Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::materials::file_view;
use crate::shapes::{self, ContractValue};
use crate::shared::infra::language::app_language;

pub struct Listed {
    kind: String,
    id: String,
}

impl Listed {
    pub fn new(kind: &str, id: &str) -> Listed {
        Listed {
            kind: kind.into(),
            id: id.into(),
        }
    }
}

impl Flow for Listed {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, _got: Got) -> Next {
        let file = self.kind == "file";
        let listed = app.library().materials.title(file, &self.id).map(str::to_string);
        let title = match &listed {
            Some(title) if file => file_view(app_language(app), &self.id, title).title,
            Some(title) => title.clone(),
            None => String::new(),
        };
        Next::Done(Reply::Answer(Ok(shapes::DocName {
            found: listed.is_some(),
            title,
        }
        .to_value())))
    }
}
