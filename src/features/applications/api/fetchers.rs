use super::schemas::{page as page_of, Page};
use crate::app::flow::api;
use crate::app::flow::{Got, Need, Next};
use crate::features::applications::constants::PAGE_SIZE;
use crate::shared::api::errors::{malformed_failure, ApiFailure};
use crate::shared::infra::http::{envelope, Method, Options};
use crate::shared::utils::text::encode_uri_component;
use serde_json::{json, Value};

pub fn fetch(cursor: Option<&str>) -> Next {
    let mut query = vec![("limit".to_string(), PAGE_SIZE.to_string()), ("applied".into(), "true".into())];
    if let Some(cursor) = cursor {
        query.push(("cursor".into(), cursor.into()));
    }
    Next::Need(Need::Api(Method::Get, "applications".into(), Options { query, ..Options::default() }))
}

fn path(id: &str) -> String {
    format!("applications/{}", encode_uri_component(id))
}

pub fn detail(id: &str) -> Next {
    api(Method::Get, path(id), None)
}

pub fn sent(id: &str) -> Next {
    api(Method::Get, format!("{}/sent", path(id)), None)
}

pub fn withdraw(id: &str, revision: f64) -> Next {
    api(
        Method::Patch,
        path(id),
        Some(json!({ "expectedRevision": revision as i64, "stage": "WITHDRAWN" })),
    )
}

pub fn raw_page_from(got: Got) -> Result<(Value, Page), ApiFailure> {
    match got {
        Got::Api(Ok(response)) => {
            let body = envelope(&response)?;
            let page = page_of(&body).ok_or_else(|| malformed_failure(response.status))?;
            Ok((body, page))
        }
        Got::Api(Err(failure)) => Err(failure),
        _ => Ok((
            Value::Null,
            Page {
                items: vec![],
                next_cursor: None,
                total: None,
            },
        )),
    }
}

pub fn page_from(got: Got) -> Result<Page, ApiFailure> {
    raw_page_from(got).map(|(_, page)| page)
}
