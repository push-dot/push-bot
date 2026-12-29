use serde_json::Value as Json;

use super::bot::{
    AllowedSite, AppNotification, Bot, BotActivity, BotColor, BotDetail, BotFit, BotKind, BotLimit, BotOutcome, BotPosting, BotRef, LastMessage, LimitTable,
    LinkPreview, NotificationTarget, PostingWire,
};

pub fn text(v: &Json, name: &str) -> String {
    v.get(name).and_then(Json::as_str).unwrap_or_default().to_string()
}

pub fn opt_text(v: &Json, name: &str) -> Option<String> {
    v.get(name).and_then(Json::as_str).map(str::to_string)
}

pub fn number(v: &Json, name: &str) -> f64 {
    v.get(name).and_then(Json::as_f64).unwrap_or_default()
}

pub fn opt_number(v: &Json, name: &str) -> Option<f64> {
    v.get(name).and_then(Json::as_f64)
}

pub fn flag(v: &Json, name: &str) -> bool {
    v.get(name).and_then(Json::as_bool).unwrap_or_default()
}

pub fn list<T>(v: Option<&Json>, read: impl Fn(&Json) -> Option<T>) -> Vec<T> {
    list_counted(v, read).0
}

pub fn list_counted<T>(v: Option<&Json>, read: impl Fn(&Json) -> Option<T>) -> (Vec<T>, usize) {
    let mut kept = Vec::new();
    let mut dropped = 0;
    for item in v.and_then(Json::as_array).into_iter().flatten() {
        match read(item) {
            Some(value) => kept.push(value),
            None => dropped += 1,
        }
    }
    (kept, dropped)
}

fn kind(v: &Json) -> BotKind {
    if v.get("kind").and_then(Json::as_str) == Some("push") {
        BotKind::Push
    } else {
        BotKind::Company
    }
}

fn color(v: &Json) -> Option<BotColor> {
    v.get("color").and_then(Json::as_str).and_then(BotColor::of)
}

fn activity(v: &Json) -> Option<BotActivity> {
    let since = text(v, "since");
    Some(match v.get("phase")?.as_str()? {
        "queued" => BotActivity::Queued {
            since,
            ahead: number(v, "ahead"),
        },
        "thinking" => BotActivity::Thinking {
            since,
            label: opt_text(v, "label"),
        },
        "working" => BotActivity::Working {
            since,
            label: text(v, "label"),
        },
        "waiting" => BotActivity::Waiting {
            since,
            waiting_for: text(v, "for"),
            card_id: text(v, "cardId"),
            card_title: text(v, "cardTitle"),
            expires_at: opt_text(v, "expiresAt"),
        },
        _ => return None,
    })
}

pub fn bot(v: &Json) -> Option<Bot> {
    v.as_object()?;
    let activity = match v.get("activity") {
        Some(a) if a.is_object() => Some(activity(a)?),
        _ => None,
    };
    Some(Bot {
        id: text(v, "id"),
        kind: kind(v),
        display_name: text(v, "displayName"),
        company_name: text(v, "companyName"),
        color: color(v),
        posting_id: opt_text(v, "postingId"),
        notifications_muted: flag(v, "notificationsMuted"),
        revision: number(v, "revision"),
        created_at: text(v, "createdAt"),
        last_activity_at: text(v, "lastActivityAt"),
        last_message: v.get("lastMessage").filter(|m| m.is_object()).map(|m| LastMessage {
            preview: text(m, "preview"),
            at: text(m, "at"),
            from_bot: flag(m, "fromBot"),
        }),
        unread: flag(v, "unread"),
        activity,
        outcome: v.get("outcome").filter(|o| o.is_object()).map(|o| BotOutcome {
            kind: text(o, "kind"),
            at: text(o, "at"),
        }),
    })
}

pub fn bot_ref(v: &Json) -> BotRef {
    BotRef {
        id: text(v, "id"),
        kind: kind(v),
        display_name: text(v, "displayName"),
        color: color(v),
    }
}

pub fn bot_detail(v: &Json) -> Option<BotDetail> {
    Some(BotDetail {
        bot: bot(v)?,
        posting: v.get("posting").filter(|p| p.is_object()).map(|p| BotPosting {
            id: text(p, "id"),
            title: text(p, "title"),
            deadline: opt_text(p, "deadline"),
            closed: flag(p, "closed"),
        }),
        fit: v.get("fit").and_then(|f| f.get("score")).and_then(Json::as_f64).map(|score| BotFit { score }),
        material_count: opt_number(v, "materialCount"),
        allowed_sites: v.get("allowedSites").filter(|s| s.is_array()).map(|s| {
            list(Some(s), |a| {
                Some(AllowedSite {
                    id: text(a, "id"),
                    host: text(a, "host"),
                    allowed_at: text(a, "allowedAt"),
                    kind: text(a, "kind"),
                })
            })
        }),
    })
}

pub fn bot_limit(v: &Json) -> Option<BotLimit> {
    let table = v.get("table")?;
    Some(BotLimit {
        plan: text(v, "plan"),
        max: opt_number(v, "max"),
        used: number(v, "used"),
        table: LimitTable {
            free: number(table, "FREE"),
            pro: number(table, "PRO"),
            ultra: opt_number(table, "ULTRA"),
        },
    })
}

pub fn link_preview(v: &Json) -> LinkPreview {
    if v.get("status").and_then(Json::as_str) != Some("found") {
        return LinkPreview::NotAPosting;
    }
    LinkPreview::Found {
        posting_id: text(v, "postingId"),
        company: text(v, "company"),
        title: text(v, "title"),
        deadline: opt_text(v, "deadline"),
        career_min: opt_number(v, "careerMin"),
        career_max: opt_number(v, "careerMax"),
        location: opt_text(v, "location"),
        host: text(v, "host"),
    }
}

pub fn posting(v: &Json) -> Option<PostingWire> {
    v.as_object()?;
    Some(PostingWire {
        id: text(v, "id"),
        company: text(v, "company"),
        title: text(v, "title"),
        deadline: opt_text(v, "deadline"),
        career_min: number(v, "careerMin"),
        career_max: opt_number(v, "careerMax"),
    })
}

pub fn notification(v: &Json) -> Option<AppNotification> {
    v.as_object()?;
    let target = v.get("target").cloned().unwrap_or_default();
    Some(AppNotification {
        id: text(v, "id"),
        notification_type: text(v, "type"),
        title: text(v, "title"),
        body: text(v, "body"),
        target: NotificationTarget {
            kind: text(&target, "kind"),
            id: text(&target, "id"),
        },
        read_at: opt_text(v, "readAt"),
        created_at: text(v, "createdAt"),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferNotice {
    None,
    Required,
    Updated,
}

pub fn notice_version(consents: &Json) -> &'static str {
    match consents.get("aiTransfer").and_then(|t| t.get("noticeVersion")).and_then(Json::as_str) {
        None | Some("") | Some(crate::shared::utils::constants::AI_NOTICE_FIRST) => crate::shared::utils::constants::AI_NOTICE_FIRST,
        _ => crate::shared::utils::constants::AI_NOTICE_NEWEST,
    }
}

pub fn known_notice(text: &str) -> &'static str {
    if text == crate::shared::utils::constants::AI_NOTICE_NEWEST {
        crate::shared::utils::constants::AI_NOTICE_NEWEST
    } else {
        crate::shared::utils::constants::AI_NOTICE_FIRST
    }
}

pub fn update_offered(consents: &Json) -> bool {
    let Some(transfer) = consents.get("aiTransfer") else {
        return false;
    };
    transfer.get("updateOffered").and_then(Json::as_bool) == Some(true)
        && transfer.get("aiTransferValid").and_then(Json::as_bool) == Some(true)
        && notice_version(consents) == crate::shared::utils::constants::AI_NOTICE_NEWEST
}

pub fn transfer_notice(consents: &Json) -> TransferNotice {
    let transfer = consents.get("aiTransfer");
    if let Some(valid) = transfer.and_then(|t| t.get("aiTransferValid")).and_then(Json::as_bool) {
        if valid {
            return TransferNotice::None;
        }
        let version = transfer.and_then(|t| t.get("version")).and_then(Json::as_str).unwrap_or_default();
        return if version.is_empty() {
            TransferNotice::Required
        } else {
            TransferNotice::Updated
        };
    }
    let off = match transfer {
        Some(transfer) => transfer.get("at").and_then(Json::as_str).is_none_or(|at| at.is_empty()),
        None => true,
    };
    if off {
        TransferNotice::Required
    } else {
        TransferNotice::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_notice_follows_validity_and_the_saved_version() {
        let cases = [
            (json!({}), TransferNotice::Required),
            (json!({ "aiTransfer": { "aiTransferValid": false } }), TransferNotice::Required),
            (json!({ "aiTransfer": { "aiTransferValid": false, "version": "1.0" } }), TransferNotice::Updated),
            (json!({ "aiTransfer": { "aiTransferValid": true, "version": "2.0" } }), TransferNotice::None),
            (
                json!({ "aiTransfer": { "version": "1.0", "at": "2026-12-21T00:00:00Z" } }),
                TransferNotice::None,
            ),
            (json!({ "aiTransfer": { "version": null, "at": null } }), TransferNotice::Required),
            (json!({ "referenceData": true }), TransferNotice::Required),
        ];
        for (consents, expected) in cases {
            assert_eq!(transfer_notice(&consents), expected, "{consents}");
        }
    }

    #[test]
    fn the_notice_version_is_2_0_unless_the_server_names_another() {
        assert_eq!(notice_version(&json!({})), "2.0");
        assert_eq!(notice_version(&json!({ "aiTransfer": {} })), "2.0");
        assert_eq!(notice_version(&json!({ "aiTransfer": { "noticeVersion": "" } })), "2.0");
        assert_eq!(notice_version(&json!({ "aiTransfer": { "noticeVersion": "2.0" } })), "2.0");
        assert_eq!(notice_version(&json!({ "aiTransfer": { "noticeVersion": "2.1" } })), "2.1");
        assert_eq!(notice_version(&json!({ "aiTransfer": { "noticeVersion": "2.2" } })), "2.1");
        assert_eq!(known_notice("2.1"), "2.1");
        assert_eq!(known_notice("2.2"), "2.0");
        assert_eq!(known_notice(""), "2.0");
        assert!(update_offered(
            &json!({ "aiTransfer": { "noticeVersion": "2.1", "updateOffered": true, "aiTransferValid": true } })
        ));
        assert!(!update_offered(
            &json!({ "aiTransfer": { "noticeVersion": "2.1", "updateOffered": true, "aiTransferValid": false } })
        ));
        assert!(!update_offered(
            &json!({ "aiTransfer": { "noticeVersion": "2.0", "updateOffered": true, "aiTransferValid": true } })
        ));
        assert!(!update_offered(&json!({})));
    }
}
