use serde_json::Value as Json;

use crate::contract::read::{number, opt_number, opt_text, text};
use crate::contract::LinkKind;
use crate::domain::me::{BillingLike, BotUsageWire, PlanKey};
use crate::domain::quick_start::{MentionDoc, MentionLink, MentionPosting, PickDoc, PickPosting, QsDoc, QsOffer, QsPerson, QsPosting, QsProfile};

pub fn posting(v: &Json) -> Option<QsPosting> {
    v.as_object()?;
    Some(QsPosting {
        id: text(v, "id"),
        company: text(v, "company"),
        title: text(v, "title"),
        location: text(v, "location"),
        career_min: number(v, "careerMin"),
        career_max: opt_number(v, "careerMax"),
    })
}

pub fn pick_posting(v: &Json) -> Option<PickPosting> {
    Some(PickPosting {
        posting: posting(v)?,
        deadline: opt_text(v, "deadline"),
    })
}

pub fn offer(v: &Json) -> Option<QsOffer> {
    v.as_object()?;
    let p = &v["posting"];
    Some(QsOffer {
        id: text(v, "id"),
        status: text(v, "status"),
        message: text(v, "message"),
        created_at: text(v, "createdAt"),
        sender_name: text(&v["sender"], "displayName"),
        posting: p.is_object().then(|| (text(p, "company"), text(p, "title"))),
    })
}

pub fn person(v: &Json) -> Option<QsPerson> {
    v.as_object()?;
    Some(QsPerson {
        user_id: text(v, "userId"),
        display_name: text(v, "displayName"),
        headline: text(v, "headline"),
    })
}

pub fn doc(v: &Json) -> Option<QsDoc> {
    v.as_object()?;
    Some(QsDoc {
        id: text(v, "id"),
        file_name: text(v, "fileName"),
    })
}

pub fn pick_doc(v: &Json) -> Option<PickDoc> {
    v.as_object()?;
    Some(PickDoc {
        id: text(v, "id"),
        file_name: text(v, "fileName"),
        size: number(v, "size"),
        created_at: text(v, "createdAt"),
    })
}

pub fn profile(v: &Json) -> Option<QsProfile> {
    v.as_object()?;
    Some(QsProfile {
        careers: v["careers"].as_array().cloned().unwrap_or_default(),
        skills: v["skills"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .map(str::to_string)
            .collect(),
    })
}

pub fn mention_posting(v: &Json) -> Option<MentionPosting> {
    v.as_object()?;
    Some(MentionPosting {
        id: text(v, "id"),
        company: text(v, "company"),
        title: text(v, "title"),
        location: text(v, "location"),
    })
}

pub fn mention_doc(v: &Json) -> Option<MentionDoc> {
    v.as_object()?;
    Some(MentionDoc {
        id: text(v, "id"),
        file_name: text(v, "fileName"),
        size: number(v, "size"),
        created_at: text(v, "createdAt"),
        origin: opt_text(v, "origin"),
    })
}

pub fn mention_link(v: &Json) -> Option<MentionLink> {
    v.as_object()?;
    Some(MentionLink {
        id: text(v, "id"),
        title: text(v, "title"),
        url: text(v, "url"),
        kind: crate::materials::wire::link_kind(v.get("kind").and_then(Json::as_str)).unwrap_or(LinkKind::Other),
    })
}

pub fn billing(v: &Json) -> BillingLike {
    BillingLike {
        plan: v.get("plan").and_then(Json::as_str).and_then(PlanKey::of),
        monthly_micro_credits: number(v, "monthlyMicroCredits"),
        spent_micro_credits: number(v, "spentMicroCredits"),
        credits_refill_at: opt_text(v, "creditsRefillAt"),
        payments_enabled: v.get("paymentsEnabled").and_then(Json::as_bool),
        usage_by_bot: v.get("usageByBot").and_then(Json::as_array).map(|list| {
            list.iter()
                .map(|u| BotUsageWire {
                    id: text(u, "id"),
                    name: text(u, "name"),
                    used_micro_credits: number(u, "usedMicroCredits"),
                })
                .collect()
        }),
    }
}
