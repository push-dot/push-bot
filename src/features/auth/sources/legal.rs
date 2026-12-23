use exact_runner::Store;
use serde_json::Value;

use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::auth::api::get_legal;
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::malformed_failure;
use crate::shared::utils::catalog::catalog_text;

pub struct Legal {
    pub language: String,
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).filter(|text| !text.is_empty()).map(str::to_string)
}

fn web_url(value: &Value, key: &str) -> Option<String> {
    let url = text(value, key)?;
    let rest = url.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    (authority == "push.devcyjoon.tech").then_some(url)
}

fn document(value: &Value) -> Option<shapes::LegalDocument> {
    Some(shapes::LegalDocument {
        version: text(value, "version")?,
        effective_on: text(value, "effectiveOn")?,
        url: web_url(value, "url")?,
    })
}

fn previous(value: &Value) -> Option<shapes::LegalPrevious> {
    Some(shapes::LegalPrevious {
        version: text(value, "version")?,
        effective_on: text(value, "effectiveOn")?,
        terms_of_service_url: web_url(value, "termsOfServiceUrl")?,
        privacy_policy_url: web_url(value, "privacyPolicyUrl")?,
    })
}

fn date_text(language: &str, date: &str) -> Option<String> {
    let mut parts = date.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let month = month.parse::<u32>().ok()?;
    let day = day.parse::<u32>().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(catalog_text(
        language,
        "my.date.ymd",
        &[("year", year), ("month", &month.to_string()), ("day", &day.to_string())],
    ))
}

fn parse(value: &Value, language: &str) -> Option<shapes::LegalDocuments> {
    let documents = value.get("documents")?;
    let effective_on = text(value, "effectiveOn")?;
    let previous = match value.get("previous") {
        None | Some(Value::Null) => None,
        Some(value) => Some(previous(value)?),
    };
    Some(shapes::LegalDocuments {
        version: text(value, "version")?,
        effective_on: effective_on.clone(),
        date_text: date_text(language, &effective_on)?,
        documents: shapes::LegalDocumentSet {
            terms_of_service: document(documents.get("termsOfService")?)?,
            privacy_policy: document(documents.get("privacyPolicy")?)?,
            privacy_consent: document(documents.get("privacyConsent")?)?,
            marketing_consent: document(documents.get("marketingConsent")?)?,
            paid_terms: document(documents.get("paidTerms")?)?,
        },
        previous,
    })
}

#[cfg(test)]
mod tests {
    use exact_runner::Request;
    use serde_json::{json, Value};

    use super::*;
    use crate::app::world::{signed_in, World, BASE};
    use crate::shared::testing::reply;

    fn document(path: &str, version: &str) -> Value {
        json!({
            "version": version,
            "effectiveOn": "2027-03-01",
            "url": format!("https://push.devcyjoon.tech/{path}/{version}"),
        })
    }

    fn legal() -> Value {
        json!({
            "version": "1.4",
            "effectiveOn": "2027-03-01",
            "documents": {
                "termsOfService": document("terms", "1.4"),
                "privacyPolicy": document("privacy", "1.4"),
                "privacyConsent": document("privacy-consent", "1.4"),
                "marketingConsent": document("marketing-consent", "1.4"),
                "paidTerms": document("paid-terms", "1.3"),
            },
            "previous": {
                "version": "1.3",
                "effectiveOn": "2027-01-20",
                "termsOfServiceUrl": "https://push.devcyjoon.tech/terms/1.3",
                "privacyPolicyUrl": "https://push.devcyjoon.tech/privacy/1.3",
            }
        })
    }

    #[test]
    fn the_server_version_date_documents_and_previous_are_read() {
        let parsed = parse(&legal(), "ko").expect("legal");
        assert_eq!(parsed.version, "1.4");
        assert_eq!(parsed.date_text, "2027년 3월 1일");
        assert_eq!(parsed.documents.terms_of_service.url, "https://push.devcyjoon.tech/terms/1.4");
        let previous = parsed.previous.expect("previous");
        assert_eq!(previous.version, "1.3");
        assert_eq!(previous.terms_of_service_url, "https://push.devcyjoon.tech/terms/1.3");
    }

    #[test]
    fn an_address_outside_the_https_push_host_fails_the_whole_answer() {
        let mut value = legal();
        value["documents"]["termsOfService"]["url"] = json!("https://example.com/terms/1.4");
        assert!(parse(&value, "ko").is_none());
        let mut value = legal();
        value["documents"]["privacyPolicy"]["url"] = json!("http://push.devcyjoon.tech/privacy/1.4");
        assert!(parse(&value, "ko").is_none());
        let mut value = legal();
        value["previous"]["privacyPolicyUrl"] = json!("https://push.devcyjoon.tech.evil.example/privacy/1.3");
        assert!(parse(&value, "ko").is_none());
    }

    #[test]
    fn the_legal_flow_reads_the_public_route_and_answers_the_shape() {
        let mut world = World::new(&signed_in(), |request: &Request| {
            assert_eq!(request.url, format!("{BASE}/legal"));
            Some(reply(200, json!({ "data": legal() })))
        });
        let reply = world.run(Legal { language: "en".into() });
        let Reply::Answer(Ok(value)) = reply else {
            panic!("expected legal, got {reply:?}");
        };
        let parsed = shapes::LegalDocuments::from_value(&value).expect("legal shape");
        assert_eq!(parsed.version, "1.4");
        assert_eq!(parsed.date_text, "3/1/2027");
        assert!(world.calls.iter().all(|call| call.path == "/legal"));
    }
}

impl Flow for Legal {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => get_legal(),
            got => {
                let language = if self.language.is_empty() {
                    app.language.clone()
                } else {
                    self.language.clone()
                };
                let result = match data_of(got) {
                    Ok(Some(value)) => parse(&value, &language).map(|legal| legal.to_value()).ok_or_else(|| malformed_failure(200)),
                    Ok(None) => Err(malformed_failure(200)),
                    Err(failure) => Err(failure),
                };
                Next::Done(Reply::Answer(result))
            }
        }
    }
}
