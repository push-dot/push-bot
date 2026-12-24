use exact_runner::Value;

use crate::app::steps::Steps;
use crate::features::code::api::{
    code_keys, delete_code_key, get_code_keys, get_sessions, sessions_counted, CodeKeysWire, SessionWire, COMPANY_ANTHROPIC, COMPANY_OPENAI,
};
use crate::shapes::{self, ContractValue};
use crate::shared::utils::catalog::catalog_text;

const COMPANIES: [(&str, &str, &str); 2] = [(COMPANY_ANTHROPIC, "Anthropic", "anthropic/"), (COMPANY_OPENAI, "OpenAI", "openai/")];
const STATUS_REFUSED: &str = "REFUSED";
const REASON_PLAN_REQUIRED: &str = "PLAN_REQUIRED";

fn page(language: &str, wire: &CodeKeysWire) -> shapes::CodeKeys {
    let rows: Vec<shapes::CodeKeyRow> = COMPANIES
        .iter()
        .filter_map(|(company, name, _)| {
            let key = wire.keys.iter().find(|key| key.company == *company);
            (wire.available || key.is_some()).then(|| shapes::CodeKeyRow {
                company: company.to_string(),
                name: name.to_string(),
                saved: key.is_some(),
                last4: key.map(|key| key.last4.clone()).unwrap_or_default(),
                note: match key {
                    Some(key) if key.status == STATUS_REFUSED => catalog_text(language, "codeKeys.refused", &[]),
                    _ => String::new(),
                },
            })
        })
        .collect();
    let blocked = match (wire.available, wire.reason.as_deref()) {
        _ if rows.is_empty() => String::new(),
        (true, _) => String::new(),
        (false, Some(REASON_PLAN_REQUIRED)) => catalog_text(language, "codeKeys.planRequired", &[]),
        (false, _) => catalog_text(language, "codeKeys.unusable", &[]),
    };
    shapes::CodeKeys {
        shown: !rows.is_empty(),
        blocked,
        rows,
    }
}

fn runs_on_key(session: &SessionWire, company: &str) -> bool {
    let prefix = COMPANIES.iter().find(|(id, ..)| *id == company).map(|(.., prefix)| *prefix);
    session.status == "running"
        && session.key_source == "OWN_KEY"
        && prefix.zip(session.model.as_deref()).is_some_and(|(prefix, model)| model.starts_with(prefix))
}

pub fn list() -> Steps {
    Steps::new(vec![get_code_keys()], |app, _, _, mut got| {
        let body = got.remove(0)?.unwrap_or_default();
        Ok(page(&app.language, &code_keys(&body)).to_value())
    })
}

pub fn runs(company: String) -> Steps {
    Steps::new(vec![get_sessions()], move |_, _, _, mut got| {
        let body = got.remove(0)?.unwrap_or_default();
        let running = sessions_counted(&body).0.iter().any(|session| runs_on_key(session, &company));
        Ok(shapes::CodeKeyRuns { running }.to_value())
    })
}

pub fn delete(language: &str, company: &str) -> Steps {
    let failed = catalog_text(language, "codeKeys.delete.failed", &[]);
    Steps::new(vec![delete_code_key(company)], move |_, _, _, mut got| {
        let ok = got.remove(0).is_ok();
        let reply: Value = shapes::ReplyShapes {
            ok,
            error: if ok { String::new() } else { failed.clone() },
        }
        .to_value();
        Ok(reply)
    })
}
