use crate::shared::infra::constants::IDEMPOTENCY_KEY_HEADER;
use unicode_normalization::UnicodeNormalization;

use crate::app::flow::{api, Need, Next};
use crate::features::files::constants::FILE_NAME_HEADER;
use crate::features::files::types::Picked;
use crate::features::files::utils::{mime_of, upload_name, SOURCE_UPLOAD_KIND};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::constants::CONTENT_TYPE_HEADER;
use crate::shared::infra::http::{data, Exchange, Method, Options, Step};
use crate::shared::utils::text::encode_uri_component;
use exact_runner::Outcome;
use serde_json::Value;

pub fn document(reference: &str) -> Next {
    api(Method::Get, format!("documents/{}", encode_uri_component(reference)), None)
}

pub fn download(path: String, query: Vec<(String, String)>, target: String) -> Next {
    let options = Options {
        query,
        body_to: Some(target),
        ..Options::default()
    };
    Next::Need(Need::Api(Method::Get, path, options))
}

pub fn device_upload_need(content_type: &str, path: &str) -> Need {
    Need::Api(
        Method::Post,
        "sources".into(),
        Options {
            headers: vec![(CONTENT_TYPE_HEADER.into(), content_type.into())],
            body_from: Some(path.to_string()),
            ..Options::default()
        },
    )
}

pub fn keyed(mut need: Need, key: &str) -> Need {
    if let Need::Api(_, _, options) = &mut need {
        if !key.is_empty() {
            options.headers.push((IDEMPOTENCY_KEY_HEADER.into(), key.into()));
        }
    }
    need
}

pub fn uploaded(outcome: Outcome) -> Result<Option<Value>, ApiFailure> {
    match Exchange::new(Method::Post, "sources", Options::default(), String::new).landed(outcome) {
        Step::Done(result) => result.and_then(|response| data(&response)),
        _ => Ok(None),
    }
}

pub fn upload_need(picked: &Picked) -> Need {
    let name = upload_name(&picked.name.nfc().collect::<String>());
    Need::Api(
        Method::Post,
        "sources".into(),
        Options {
            query: vec![("kind".into(), SOURCE_UPLOAD_KIND.into())],
            headers: vec![
                (CONTENT_TYPE_HEADER.into(), mime_of(picked)),
                (FILE_NAME_HEADER.into(), encode_uri_component(&name)),
            ],
            body_from: Some(picked.path.clone()),
            ..Options::default()
        },
    )
}
