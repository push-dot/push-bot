use super::schemas::{page as page_of, Page};
use crate::shared::api::errors::{malformed_failure, ApiFailure};
use crate::features::applications::constants::PAGE_SIZE;
use crate::app::flow::{Got, Need, Next};
use crate::shared::infra::http::{envelope, Method, Options};

pub fn fetch(cursor: Option<&str>) -> Next {
    let mut query = vec![("limit".to_string(), PAGE_SIZE.to_string()), ("applied".into(), "true".into())];
    if let Some(cursor) = cursor {
        query.push(("cursor".into(), cursor.into()));
    }
    Next::Need(Need::Api(Method::Get, "applications".into(), Options { query, ..Options::default() }))
}

pub fn page_from(got: Got) -> Result<Page, ApiFailure> {
    match got {
        Got::Api(Ok(response)) => envelope(&response).and_then(|body| page_of(&body).ok_or_else(|| malformed_failure(response.status))),
        Got::Api(Err(failure)) => Err(failure),
        _ => Ok(Page {
            items: vec![],
            next_cursor: None,
            total: None,
        }),
    }
}
