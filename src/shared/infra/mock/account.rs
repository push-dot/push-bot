use serde_json::{json, Value};

use super::DAY;
use crate::shared::utils::constants::LEGAL_VERSION;
use crate::shared::utils::time::iso_string;

pub(super) fn admitted() -> Value {
    json!({ "data": { "status": "ADMITTED", "phoneVerified": true, "invitesLeft": 2 } })
}

pub(super) fn legal() -> Value {
    let document = |path: &str| {
        json!({
            "version": LEGAL_VERSION,
            "effectiveOn": "2027-01-20",
            "url": format!("https://push.devcyjoon.tech/{path}/{LEGAL_VERSION}"),
        })
    };
    json!({ "data": {
        "version": LEGAL_VERSION,
        "effectiveOn": "2027-01-20",
        "documents": {
            "termsOfService": document("terms"),
            "privacyPolicy": document("privacy"),
            "privacyConsent": document("privacy-consent"),
            "marketingConsent": document("marketing-consent"),
            "paidTerms": document("paid-terms"),
        },
        "previous": null,
    } })
}

pub(super) fn consents(now: f64) -> Value {
    let at = iso_string(now - 30.0 * DAY);
    json!({
        "data": {
            "terms": {
                "version": LEGAL_VERSION,
                "termsValid": true,
                "age14At": at,
                "serviceTermsAt": at,
                "privacyAt": at,
                "marketing": false,
                "marketingAt": null
            },
            "conversationMemory": { "enabled": true }
        }
    })
}

pub(super) fn profile() -> Value {
    json!({
        "data": {
            "userId": "mock-user",
            "displayName": "김서연",
            "headline": "백엔드 개발자를 준비하고 있어요",
            "intro": "결제와 정산 시스템을 만드는 백엔드 개발자를 준비하고 있어요. 작은 개선을 오래 쌓는 습관을 들이고 있어요.",
            "tenureYears": 0,
            "avatarUrl": null,
            "skills": ["Kotlin", "Spring Boot", "PostgreSQL", "Kafka", "AWS"],
            "careers": [
                {
                    "company": "새벽항해",
                    "role": "백엔드 인턴",
                    "startedOn": "2025-06-02",
                    "endedOn": "2025-12-26",
                    "description": "결제 정산 배치의 실패 알림을 정리해 재처리 시간을 줄였어요."
                },
                {
                    "company": "도담결소프트",
                    "role": "서버 개발 인턴",
                    "startedOn": "2024-07-01",
                    "endedOn": "2024-08-30",
                    "description": "사내 검색 API 응답 시간을 재는 스크립트를 만들었어요."
                }
            ]
        }
    })
}

pub(super) fn career_evidence_item(id: &str, status: &str, now: f64) -> Value {
    let pending = status == "PENDING";
    json!({
        "id": id,
        "revision": 1,
        "kind": "PROJECT",
        "title": if pending { "Push Bot 프로젝트" } else { "검색 API 개선" },
        "sourceText": if pending {
            "Code 세션에서 로그인 흐름을 고쳤어요. 저장소: example.com/ada/app PR: https://example.com/ada/app/pull/7 바뀐 파일 2개: src/a.ts, src/b.ts"
        } else {
            "검색 API 응답 시간을 절반으로 줄였어요."
        },
        "sourceUrl": if pending { json!("https://example.com/ada/app/pull/7") } else { json!("https://example.com/ada/app") },
        "skills": ["Rust"],
        "verificationStatus": status,
        "provenance": {
            "sourceId": null,
            "projectEvidenceId": null,
            "contentHash": "",
            "sourceLocation": null,
            "codeSessionId": "mock-session",
            "prUrl": if pending { json!("https://example.com/ada/app/pull/7") } else { Value::Null }
        },
        "supersedesId": null,
        "archived": false,
        "createdAt": iso_string(now - DAY),
        "updatedAt": iso_string(now - DAY)
    })
}

pub(super) fn career_evidence_list(now: f64) -> Value {
    json!({
        "data": [
            career_evidence_item("mock-career-1", "PENDING", now),
            career_evidence_item("mock-career-2", "USER_PROVIDED", now)
        ],
        "page": { "nextCursor": null, "hasMore": false }
    })
}

pub(super) fn career_evidence_archived(id: &str, now: f64) -> Value {
    let mut item = career_evidence_item(id, "PENDING", now);
    item["archived"] = json!(true);
    item["revision"] = json!(2);
    item
}

pub(super) fn settings() -> Value {
    json!({
        "data": {
            "defaultTone": "as_is",
            "aiAccessMode": "AUTO",
            "locale": "ko",
            "profilePublic": true,
            "notifyDeadline": true,
            "notifyOffer": true,
            "notifyComment": false,
            "notifyAiDone": true,
            "notifyApplicationStage": true,
            "allowAiReadMyFiles": true
        }
    })
}

pub(super) fn memories(now: f64) -> Value {
    json!({
        "data": [
            { "id": "mem-1", "text": "결제·정산 백엔드 3년차예요.", "updatedAt": iso_string(now - 2.0 * DAY) },
            { "id": "mem-2", "text": "다음 이직은 핀테크나 커머스 백엔드를 보고 있어요.", "updatedAt": iso_string(now - 9.0 * DAY) },
            { "id": "mem-3", "text": "이력서는 간결한 문장을 좋아해요.", "updatedAt": iso_string(now - 21.0 * DAY) }
        ]
    })
}

pub(super) fn billing(now: f64) -> Value {
    json!({
        "data": {
            "plan": "PRO",
            "monthlyMicroCredits": 600000,
            "spentMicroCredits": 234000,
            "creditsRefillAt": iso_string(now + 11.0 * DAY),
            "topupMicroCredits": 9000000,
            "paymentsEnabled": true,
            "usageByBot": [
                { "id": "toss", "name": "새벽항해", "usedMicroCredits": 96000 },
                { "id": "carrot", "name": "너울길모빌리티", "usedMicroCredits": 60000 },
                { "id": "musinsa", "name": "온결헬스", "usedMicroCredits": 48000 },
                { "id": "push", "name": "Push Bot", "usedMicroCredits": 30000 }
            ]
        }
    })
}
