use exact_runner::{DataError, Store, Value};

use super::{
    delete_secret, delete_site, get_secrets, get_sites, method_change_body, method_label, other_method, patch_site, site_line, FAILED_DELETE,
    FAILED_DISCONNECT, FAILED_LOAD, FAILED_METHOD, METHOD_GOOGLE,
};
use crate::app::flow::{Flow, Reply};
use crate::app::runtime::Start;
use crate::app::steps::{Fetch, Steps};
use crate::app::App;
use crate::features::auth::failed as data_failed;
use crate::features::my::ago_text;
use crate::shapes::{self, ContractValue};
use crate::shared::api::contract::read::{flag, list, opt_text, text};
use crate::shared::api::errors::ApiFailure;
use serde_json::Value as Json;

pub const SOURCES: [&str; 4] = ["vaultList", "vaultDelete", "vaultSetMethod", "vaultDisconnect"];

fn arg(args: &[Value], at: usize) -> String {
    args.get(at).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn flow(f: impl Flow + 'static) -> Option<Result<Start, DataError>> {
    Some(Ok(Start::Flow(Box::new(f))))
}

fn reply(ok: bool, error: &str) -> Value {
    shapes::VaultReply { ok, error: error.into() }.to_value()
}

fn write(fetch: Fetch, failed: &'static str) -> Steps {
    Steps::new(vec![fetch], move |_, _, _, got| {
        Ok(if got[0].is_ok() { reply(true, "") } else { reply(false, failed) })
    })
}

fn rows(data: Option<&Json>) -> Option<&Json> {
    data.and_then(|d| d.get("items").or(Some(d)))
}

pub fn list_value(secrets: Option<Json>, sites: Option<Json>, now: f64, zone: crate::shared::utils::time::Zone) -> shapes::VaultList {
    let google = sites.as_ref().is_some_and(|s| flag(s, "googleConnected"));
    let used = |at: Option<String>, none: &str, suffix: &str| at.map_or_else(|| none.to_string(), |iso| format!("{} {suffix}", ago_text(&iso, now, zone)));
    shapes::VaultList {
        loaded: true,
        failed: secrets.is_none() && sites.is_none(),
        secrets: list(rows(secrets.as_ref()), |m| {
            let (name, domain) = m.get("site").map(|s| (text(s, "name"), text(s, "domain"))).unwrap_or_default();
            let used = used(opt_text(m, "lastUsedAt"), "아직 쓰지 않았어요", "사용");
            let site = site_line(&name, &domain);
            Some(shapes::VaultSecret {
                secret_ref: text(m, "secretRef"),
                label: text(m, "label"),
                note: if site.is_empty() { used } else { format!("{site} · {used}") },
                delete_title: super::delete_title(&text(m, "label")),
            })
        }),
        sites: list(rows(sites.as_ref()), |m| {
            let method = text(m, "method");
            let to = other_method(&method);
            let (name, domain) = (text(m, "name"), text(m, "domain"));
            Some(shapes::VaultSite {
                disconnect_title: super::disconnect_title(&name, &domain),
                domain,
                name,
                method_label: method_label(&method).into(),
                change_to: to.into(),
                can_change: to != METHOD_GOOGLE || google,
                change_body: method_change_body(to),
                note: used(opt_text(m, "lastLoginAt"), "아직 로그인하지 않았어요", "로그인"),
                method,
            })
        }),
    }
}

pub fn start(_app: &mut App, _store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    match source {
        "vaultList" => flow(
            Steps::new(vec![get_secrets(), get_sites()], |app, store, now, got| {
                let ok = |at: usize| got[at].clone().ok().flatten();
                Ok(list_value(ok(0), ok(1), now, app.time_zone(store)).to_value())
            })
            .parallel(),
        ),
        "vaultDelete" => flow(write(delete_secret(&arg(args, 0)), FAILED_DELETE)),
        "vaultSetMethod" => flow(write(patch_site(&arg(args, 0), &arg(args, 1)), FAILED_METHOD)),
        "vaultDisconnect" => flow(write(delete_site(&arg(args, 0)), FAILED_DISCONNECT)),
        _ => None,
    }
}

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Answer(answer) => answer.map_err(|f: ApiFailure| data_failed(&f.message)),
        _ => Err(data_failed(FAILED_LOAD)),
    }
}
