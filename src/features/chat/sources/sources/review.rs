use crate::app::steps::Fetched;
use crate::features::chat::{review_view, ReviewKind, ReviewLine, ReviewSign};
use crate::shapes;
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use serde_json::Value as Json;

fn review_sign(sign: ReviewSign) -> &'static str {
    match sign {
        ReviewSign::Plus => "+",
        ReviewSign::Minus => "-",
        ReviewSign::None => "",
    }
}

fn review_kind(kind: ReviewKind) -> &'static str {
    match kind {
        ReviewKind::Title => "title",
        ReviewKind::Headline => "headline",
        ReviewKind::Section => "section",
        ReviewKind::Role => "role",
        ReviewKind::Text => "text",
    }
}

pub(super) fn review_page(language: &str, lines: &[ReviewLine]) -> shapes::ReviewPage {
    shapes::ReviewPage {
        title: crate::shared::utils::catalog::catalog_text(language, "chat.review.title", &[]),
        rows: review_view(language, lines)
            .into_iter()
            .map(|r| shapes::ReviewRow {
                key: r.key,
                kind: review_kind(r.row.kind).into(),
                sign: review_sign(r.row.sign).into(),
                parts: r
                    .row
                    .parts
                    .into_iter()
                    .map(|p| shapes::ReviewPart {
                        text: p.text,
                        strong: p.strong,
                    })
                    .collect(),
                text: r.text,
                date: r.row.date,
                pull: r.pull,
                label: r.label,
            })
            .collect(),
    }
}

pub(super) fn change_state(got: &Fetched) -> Result<&'static str, ApiFailure> {
    match got {
        Ok(v) => Ok(if v.as_ref().and_then(|v| v.get("undone")).and_then(Json::as_bool).unwrap_or_default() {
            "done"
        } else {
            "open"
        }),
        Err(f) if f.kind == ErrorKind::NotFound => Ok("gone"),
        Err(f) => Err(f.clone()),
    }
}
