use exact_runner::Store;
use serde_json::Value;

use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::auth::api::get_legal;
use crate::features::auth::{newer, picked};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::malformed_failure;
use crate::shared::infra::constants::{LEGAL_SECRET, TERMS_SEEN_SECRET};
use crate::shared::infra::secret::kept;
use crate::shared::utils::catalog::catalog_text;

pub struct Legal {
    pub language: String,
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).filter(|text| !text.is_empty()).map(str::to_string)
}

fn accepted(authority: &str, draft: &str) -> bool {
    authority == "push.devcyjoon.tech" || (!draft.is_empty() && authority == draft)
}

fn https_url(url: &str, draft: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    accepted(authority, draft).then(|| url.to_string())
}

fn web_url(value: &Value, key: &str) -> Option<String> {
    https_url(&text(value, key)?, env!("PUSH_BOT_LEGAL_DRAFT_HOST"))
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
    let version = text(value, "version")?;
    let effective_on = text(value, "effectiveOn")?;
    let previous = match value.get("previous") {
        None | Some(Value::Null) => None,
        Some(value) => Some(previous(value)?),
    };
    Some(shapes::LegalDocuments {
        version: version.clone(),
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
        countries: !newer("1.5", &version),
    })
}

const FRESH_MS: f64 = 10.0 * 60.0 * 1000.0;

pub(super) fn forget_legal(app: &mut App) {
    app.auth.legal = None;
}

fn kept_legal(app: &App) -> Option<shapes::LegalDocuments> {
    parse(&app.auth.legal.as_ref()?.0, "ko")
}

pub fn mark_terms_seen(store: &mut Store, version: &str) {
    let _ = store.set(TERMS_SEEN_SECRET, version);
}

pub fn legal_links(app: &App, store: &Store, known: &str) -> shapes::LegalLinks {
    let Some(legal) = kept_legal(app) else { return shapes::LegalLinks::default() };
    let agreed = if known.is_empty() { app.auth.entry.agreed_version() } else { known };
    let url = |kind: &str| picked(&legal, agreed, kind).url;
    let update = !agreed.is_empty() && newer(&legal.version, agreed);
    let seen = kept(store, TERMS_SEEN_SECRET).is_some_and(|mark| mark == legal.version);
    shapes::LegalLinks {
        terms_of_service: url("termsOfService"),
        privacy_policy: url("privacyPolicy"),
        privacy_consent: url("privacyConsent"),
        marketing_consent: url("marketingConsent"),
        paid_terms: url("paidTerms"),
        update,
        update_sheet: update && !seen,
        update_version: legal.version.clone(),
        update_date: date_text(&app.language, &legal.effective_on).unwrap_or_default(),
    }
}

pub fn shown_version(app: &App, kind: &str, known: &str) -> (String, Option<String>) {
    let agreed = if known.is_empty() { app.auth.entry.agreed_version() } else { known };
    match kept_legal(app) {
        Some(legal) => {
            let shown = picked(&legal, agreed, kind);
            (shown.version, Some(shown.effective_on))
        }
        None => (agreed.to_string(), None),
    }
}

#[derive(Default)]
pub struct Links {
    pub version: String,
    pub asked: bool,
}

impl Flow for Links {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if !self.asked {
            self.asked = true;
            if app.auth.legal.is_none() {
                app.auth.legal = kept(store, LEGAL_SECRET)
                    .and_then(|text| serde_json::from_str(&text).ok())
                    .map(|value| (value, None));
            }
            let fresh = app.auth.legal.as_ref().and_then(|(_, at)| *at).is_some_and(|at| now - at < FRESH_MS);
            if !fresh {
                return get_legal();
            }
        } else if let Ok(Some(value)) = data_of(got) {
            if parse(&value, "ko").is_some() {
                let _ = store.set(LEGAL_SECRET, &value.to_string());
                app.auth.legal = Some((value, Some(now)));
            }
        }
        Next::Done(Reply::Answer(Ok(legal_links(app, store, &self.version).to_value())))
    }
}

#[cfg(test)]
mod tests {
    use exact_runner::Request;
    use serde_json::{json, Value};

    use super::*;
    use crate::app::runtime::Start;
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
    fn a_draft_host_matches_exactly_and_an_http_address_is_refused() {
        let draft = "draft.example.com";
        assert!(accepted(draft, draft));
        assert!(accepted("push.devcyjoon.tech", ""));
        assert!(!accepted("draft.example.com.evil.test", draft));
        assert!(!accepted("xdraft.example.com", draft));
        assert!(!accepted("draft.example.com:8443", draft));
        assert!(https_url("http://draft.example.com/terms", draft).is_none());
        assert_eq!(
            https_url("https://draft.example.com/terms/1.3", draft).as_deref(),
            Some("https://draft.example.com/terms/1.3")
        );
    }

    #[test]
    fn a_fresh_legal_answer_is_reused_and_an_old_one_is_read_again() {
        let mut world = World::new(&signed_in(), |request: &Request| {
            assert_eq!(request.url, format!("{BASE}/legal"));
            Some(reply(200, json!({ "data": legal() })))
        });
        assert!(matches!(world.run(Legal { language: "ko".into() }), Reply::Answer(Ok(_))));
        assert_eq!(world.calls.len(), 1);
        assert!(matches!(world.run(Legal { language: "ko".into() }), Reply::Answer(Ok(_))));
        assert_eq!(world.calls.len(), 1);
        world.now += 1500.0;
        world.app.auth.legal.as_mut().unwrap().1 = Some(world.now - FRESH_MS - 1.0);
        assert!(matches!(world.run(Legal { language: "ko".into() }), Reply::Answer(Ok(_))));
        assert_eq!(world.calls.len(), 2);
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

    fn links_after(world: &mut World) -> shapes::LegalLinks {
        let Reply::Answer(Ok(value)) = world.run(Links::default()) else {
            panic!("expected links");
        };
        shapes::LegalLinks::from_value(&value).expect("links shape")
    }

    fn url(path: &str) -> String {
        format!("https://push.devcyjoon.tech/{path}")
    }

    fn world_answering_legal() -> World {
        World::new(&signed_in(), |_: &Request| Some(reply(200, json!({ "data": legal() }))))
    }

    #[test]
    fn an_account_behind_the_newer_version_opens_the_previous_terms_and_privacy_policy() {
        let mut world = world_answering_legal();
        world.app.auth.entry.agree_to("1.3");
        let links = links_after(&mut world);
        assert_eq!(links.terms_of_service, url("terms/1.3"));
        assert_eq!(links.privacy_policy, url("privacy/1.3"));
        assert_eq!(links.privacy_consent, url("privacy-consent/1.4"));
        assert_eq!(links.marketing_consent, url("marketing-consent/1.4"));
        assert_eq!(links.paid_terms, url("paid-terms/1.3"));
    }

    #[test]
    fn agreeing_to_the_newer_version_changes_the_links_at_once_without_a_second_read() {
        let mut world = world_answering_legal();
        world.app.auth.entry.agree_to("1.3");
        links_after(&mut world);
        world.app.auth.entry.agree_to("1.4");
        let links = links_after(&mut world);
        assert_eq!(links.terms_of_service, url("terms/1.4"));
        assert_eq!(links.privacy_policy, url("privacy/1.4"));
        assert_eq!(world.calls.len(), 1);
    }

    #[test]
    fn an_unknown_agreed_version_or_no_previous_opens_the_newest() {
        let mut world = world_answering_legal();
        assert_eq!(links_after(&mut world).terms_of_service, url("terms/1.4"));
        let mut value = legal();
        value["previous"] = Value::Null;
        let mut world = World::new(&signed_in(), move |_: &Request| Some(reply(200, json!({ "data": value.clone() }))));
        world.app.auth.entry.agree_to("1.3");
        assert_eq!(links_after(&mut world).terms_of_service, url("terms/1.4"));
    }

    #[test]
    fn without_an_answer_the_stored_one_is_used_and_without_either_there_is_no_address() {
        let mut world = World::new(&signed_in(), |_: &Request| Some(reply(500, json!({}))));
        assert_eq!(links_after(&mut world), shapes::LegalLinks::default());
        let _ = world.store.set(LEGAL_SECRET, &legal().to_string());
        assert_eq!(links_after(&mut world).terms_of_service, url("terms/1.4"));
    }

    #[test]
    fn a_stored_answer_that_cannot_be_read_counts_as_none() {
        let mut world = World::new(&signed_in(), |_: &Request| Some(reply(500, json!({}))));
        let _ = world.store.set(LEGAL_SECRET, "{broken");
        assert_eq!(links_after(&mut world), shapes::LegalLinks::default());
    }

    #[test]
    fn an_update_is_offered_only_to_an_account_known_to_be_behind() {
        let mut world = world_answering_legal();
        assert!(!links_after(&mut world).update);
        world.app.auth.entry.agree_to("1.4");
        assert!(!links_after(&mut world).update);
        world.app.auth.entry.agree_to("1.3");
        let links = links_after(&mut world);
        assert!(links.update && links.update_sheet);
        assert_eq!(links.update_version, "1.4");
    }

    #[test]
    fn a_seen_sheet_is_kept_per_version_without_the_user_id() {
        let mut world = world_answering_legal();
        world.app.auth.entry.agree_to("1.3");
        mark_terms_seen(&mut world.store, "1.4");
        let links = links_after(&mut world);
        assert!(links.update && !links.update_sheet);
        mark_terms_seen(&mut world.store, "1.3");
        assert!(links_after(&mut world).update_sheet);
    }

    fn links_asked(world: &mut World, version: Option<&str>) -> shapes::LegalLinks {
        let args = [exact_runner::Value::Option(version.map(|v| std::rc::Rc::new(exact_runner::Value::str(v))))];
        let start = crate::features::auth::start(&mut world.app, &mut world.store, "legalLinks", &args);
        let Some(Ok(Start::Flow(flow))) = start else {
            panic!("expected a links flow")
        };
        let id = world.spawn_boxed(flow);
        world.settle();
        let Some(Reply::Answer(Ok(value))) = world.done.remove(&id) else {
            panic!("expected links");
        };
        shapes::LegalLinks::from_value(&value).expect("links shape")
    }

    #[test]
    fn a_kept_agreed_version_counts_before_the_consents_are_read() {
        let mut world = world_answering_legal();
        let links = links_asked(&mut world, Some("1.3"));
        assert!(links.update && links.update_sheet);
        assert_eq!(links.terms_of_service, url("terms/1.3"));
        assert_eq!(links.privacy_policy, url("privacy/1.3"));
        world.app.auth.entry.agree_to("1.4");
        let links = links_asked(&mut world, None);
        assert!(!links.update);
        assert_eq!(links.terms_of_service, url("terms/1.4"));
    }

    #[test]
    fn a_terms_document_follows_the_kept_agreed_version_before_the_consents_are_read() {
        let mut world = world_answering_legal();
        links_after(&mut world);
        assert_eq!(shown_version(&world.app, "termsOfService", "1.3").0, "1.3");
        assert_eq!(shown_version(&world.app, "termsOfService", "").0, "1.4");
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("1.10", "1.9"));
        assert!(!newer("1.9", "1.10"));
        assert!(!newer("1.4", "1.4"));
    }

    #[test]
    fn countries_open_from_1_5_on() {
        let mut value = legal();
        assert!(!parse(&value, "ko").expect("1.4").countries);
        value["version"] = json!("1.5");
        assert!(parse(&value, "ko").expect("1.5").countries);
        value["version"] = json!("1.10");
        assert!(parse(&value, "ko").expect("1.10").countries);
    }
}

impl Flow for Legal {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let language = if self.language.is_empty() {
            app.language.clone()
        } else {
            self.language.clone()
        };
        match got {
            Got::Start => {
                if app.auth.legal.is_none() {
                    app.auth.legal = kept(store, LEGAL_SECRET)
                        .and_then(|text| serde_json::from_str(&text).ok())
                        .map(|value| (value, None));
                }
                let fresh = app.auth.legal.as_ref().and_then(|(_, at)| *at).is_some_and(|at| now - at < FRESH_MS);
                if fresh {
                    if let Some(legal) = app.auth.legal.as_ref().and_then(|(value, _)| parse(value, &language)) {
                        return Next::Done(Reply::Answer(Ok(legal.to_value())));
                    }
                }
                get_legal()
            }
            got => {
                let result = match data_of(got) {
                    Ok(Some(value)) => {
                        let parsed = parse(&value, &language);
                        if parsed.is_some() {
                            let _ = store.set(LEGAL_SECRET, &value.to_string());
                            app.auth.legal = Some((value, Some(now)));
                        }
                        parsed.map(|legal| legal.to_value()).ok_or_else(|| malformed_failure(200))
                    }
                    Ok(None) => Err(malformed_failure(200)),
                    Err(failure) => Err(failure),
                };
                Next::Done(Reply::Answer(result))
            }
        }
    }
}
