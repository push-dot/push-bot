use super::{consent, drive, flag, flow, google, notion, now_value, text, DriveConnect, GoogleReconnect, NotionConnect, GOOGLE_STATUS_FAILED};
use crate::app::runtime::Start;
use crate::app::steps::{Fetched, Steps};
use crate::app::App;
use crate::features::my::api::{
    delete_drive, delete_drive_file, delete_google, delete_notion, delete_notion_page, get_drive_integration, get_google_integration, get_notion_integration,
    get_notion_search, google_integration, post_drive_import, post_notion_import, sync_google,
};
use crate::features::my::{consent_version_is_current, google_connection_state, google_synced_text_in, GoogleLinkState};
use crate::shapes::{self, ContractValue};
use crate::shared::infra::language::app_text;
use crate::shared::utils::time::Zone;
use exact_data::crypto::random_uuid;
use exact_runner::{DataError, Store, Value};

fn google_integration_value(app: &App, got: Fetched, now: f64, zone: Zone) -> Value {
    let value = match got {
        Ok(Some(body)) => {
            let wire = google_integration(&body);
            let state = google_connection_state(&wire);
            let consent_current = wire.consent_required && consent_version_is_current(&wire.consent_version);
            shapes::GoogleConnection {
                enabled: wire.enabled,
                connected: wire.connected,
                state: state.as_str().into(),
                status: state.text_in(&app.language),
                synced: google_synced_text_in(&app.language, wire.last_synced_at.as_deref(), now, zone),
                gmail_disabled: wire.gmail_status == "DISABLED",
                error: String::new(),
                consent_required: wire.consent_required,
                consent_version: wire.consent_version,
                consent_current,
            }
        }
        Ok(None) => shapes::GoogleConnection {
            enabled: false,
            connected: false,
            state: GoogleLinkState::Disconnected.as_str().into(),
            status: app_text(app, "common.notConnected", &[]),
            synced: String::new(),
            gmail_disabled: false,
            error: String::new(),
            consent_required: false,
            consent_version: String::new(),
            consent_current: false,
        },
        Err(_) => shapes::GoogleConnection {
            enabled: false,
            connected: false,
            state: GoogleLinkState::Disconnected.as_str().into(),
            status: app_text(app, "common.notConnected", &[]),
            synced: String::new(),
            gmail_disabled: false,
            error: app_text(app, GOOGLE_STATUS_FAILED, &[]),
            consent_required: false,
            consent_version: String::new(),
            consent_current: false,
        },
    };
    value.to_value()
}

pub(super) fn start(app: &mut App, store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    match source {
        "meGoogleIntegration" => flow(Steps::new(vec![get_google_integration()], |app, store, now, mut got| {
            let zone = app.time_zone(store);
            Ok(google_integration_value(app, got.remove(0), now, zone))
        })),
        "meGoogleReconnect" => flow(GoogleReconnect::new()),
        "meGoogleSync" => flow(Steps::new(vec![sync_google()], |_, _, _, mut got| Ok(google::sync_value(got.remove(0))))),
        "meGoogleDisconnect" => flow(Steps::new(vec![delete_google()], |app, _, _, mut got| {
            Ok(google::disconnect_value(&app.language, got.remove(0)))
        })),
        "connectionConsent" => flow(consent::ConnectionConsent::new(text(args, 0))),
        "connectionConsentGrant" => now_value(consent::grant_value(app)),
        "setConnectionConsentGrant" => now_value(consent::set_grant(app, &text(args, 0), &text(args, 1))),
        "consumeConnectionConsent" => now_value(consent::use_grant(app, &text(args, 0), &text(args, 1))),
        "clearConnectionConsent" => now_value(consent::clear_grant(app)),
        "notionIntegration" => flow(Steps::new(vec![get_notion_integration()], |_, _, _, mut got| {
            notion::integration_value(got.remove(0))
        })),
        "notionConnect" => flow(NotionConnect::new()),
        "notionDisconnect" => flow(Steps::new(vec![delete_notion()], |app, _, _, mut got| {
            Ok(notion::disconnect_value(&app.language, got.remove(0)))
        })),
        "notionSearch" => {
            let query: String = text(args, 0).chars().take(200).collect();
            let cursor = text(args, 1);
            let append = flag(args, 2);
            app.notion_search_seq = app.notion_search_seq.wrapping_add(1);
            let seq = app.notion_search_seq;
            flow(Steps::new(vec![get_notion_search(&query, &cursor)], move |app, store, now, mut got| {
                let zone = app.time_zone(store);
                let stale = seq < app.notion_search_seq;
                Ok(notion::search_value(app, zone, now, seq, append, stale, got.remove(0)))
            }))
        }
        "notionSavePages" => {
            let pages = args.first().and_then(Vec::<String>::from_value).unwrap_or_default();
            let removed = args.get(1).and_then(Vec::<String>::from_value).unwrap_or_default();
            flow(notion::NotionSavePages::new(pages, removed))
        }
        "notionImportPage" => {
            let page_id = text(args, 0);
            let mut key = text(args, 1);
            let now = store.clock_ms();
            app.notion_importing.retain(|(_, at)| now - *at < notion::IMPORT_GUARD_MS);
            if app.notion_importing.iter().any(|(id, _)| id == &page_id) {
                return now_value(
                    shapes::NotionImportRow {
                        page_id,
                        ok: false,
                        error: String::new(),
                        reconnect: false,
                        to_connections: false,
                        skipped: true,
                        source_id: String::new(),
                        title: String::new(),
                        text: String::new(),
                        key,
                    }
                    .to_value(),
                );
            }
            if key.is_empty() {
                match random_uuid(store) {
                    Ok(uuid) => key = uuid,
                    Err(_) => {
                        return now_value(
                            shapes::NotionImportRow {
                                page_id: page_id.clone(),
                                ok: false,
                                error: app_text(app, notion::IMPORT_FAILED, &[]),
                                reconnect: false,
                                to_connections: false,
                                skipped: false,
                                source_id: String::new(),
                                title: String::new(),
                                text: String::new(),
                                key: String::new(),
                            }
                            .to_value(),
                        );
                    }
                }
            }
            app.notion_importing.push((page_id.clone(), now));
            let fetch = post_notion_import(&page_id).header("Idempotency-Key", &key);
            let steps = Steps::new(vec![fetch], move |app, _, _, mut got| {
                Ok(notion::import_row(&app.language, &page_id, &key, got.remove(0)))
            });
            flow(notion::NotionImportPage::new(text(args, 0), steps))
        }
        "notionDeletePage" => flow(Steps::new(vec![delete_notion_page(&text(args, 0))], |app, _, _, mut got| {
            Ok(notion::delete_page_value(&app.language, got.remove(0)))
        })),
        "driveIntegration" => flow(Steps::new(vec![get_drive_integration()], |_, _, _, mut got| {
            drive::integration_value(got.remove(0))
        })),
        "driveConnect" => flow(DriveConnect::new()),
        "driveImport" => {
            let file_id = text(args, 0);
            flow(Steps::new(vec![post_drive_import(&file_id)], |app, _, _, mut got| {
                Ok(drive::import_value(&app.language, got.remove(0)))
            }))
        }
        "driveRemoveFile" => {
            let file_id = text(args, 0);
            flow(Steps::new(vec![delete_drive_file(&file_id)], |app, _, _, mut got| {
                Ok(drive::remove_value(&app.language, got.remove(0)))
            }))
        }
        "driveDisconnect" => flow(Steps::new(vec![delete_drive()], |app, _, _, mut got| {
            Ok(drive::disconnect_value(&app.language, got.remove(0)))
        })),
        _ => None,
    }
}
