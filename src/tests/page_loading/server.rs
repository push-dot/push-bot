use exact_runner::{Outcome, Response};
use serde_json::{json, Value as Json};

fn reply(status: u16, body: Json) -> Outcome {
    Outcome::Response(Response {
        status,
        headers: vec![],
        body: body.to_string().into_bytes(),
    })
}

pub fn missing() -> Outcome {
    reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "no made-up answer" } }))
}
pub fn answered(method: &str, url: &str) -> Option<Outcome> {
    let path = url.split("/api/v1").nth(1).unwrap_or(url).split('?').next().unwrap_or_default();
    if method != "GET" {
        return Some(reply(200, json!({ "data": {} })));
    }
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let data = read(&parts)?;
    Some(reply(
        200,
        json!({ "data": data, "page": { "nextCursor": null, "hasMore": false }, "live": null }),
    ))
}

const AT: &str = "2026-12-03T00:00:00Z";

fn read(parts: &[&str]) -> Option<Json> {
    account(parts)
        .or_else(|| bots(parts))
        .or_else(|| code(parts))
        .or_else(|| materials(parts))
        .or_else(|| mine(parts))
}

fn account(parts: &[&str]) -> Option<Json> {
    Some(match parts {
        ["me", "consents"] => {
            json!({"updatedAt": AT, "terms": {"version":"1.3","age14At":"x","serviceTermsAt":"x","privacyAt":"x","marketing":false,"marketingAt":null}, "conversationMemory": {"enabled":true,"version":"1.0","at": AT}})
        }
        ["me", "bot-access"] => json!({"status":"ADMITTED","phoneVerified":true,"invitesLeft":2}),
        ["me", "bot-access", "invites"] => json!([{"code":"ABCDEFGH","url":"https://short.example/invite/ABCDEFGH","createdAt": AT,"usedAt":null}]),
        ["legal"] => legal(),
        ["me", "notice"] => json!({"notice": null}),
        ["me", "contact"] => json!({"phone":"010-0000-0000"}),
        ["auth", "me"] => json!({"provider":"phone"}),
        _ => return None,
    })
}

fn legal() -> Json {
    let document = |path: &str| json!({"version":"1.3","effectiveOn":"2027-01-20","url": format!("https://push.devcyjoon.tech/{path}/1.3")});
    json!({"version":"1.3","effectiveOn":"2027-01-20","documents": {
        "termsOfService": document("terms"), "privacyPolicy": document("privacy"), "privacyConsent": document("privacy-consent"),
        "marketingConsent": document("marketing-consent"), "paidTerms": document("paid-terms")}})
}

fn bot() -> Json {
    json!({"id":"b1","kind":"company","displayName":"Made-up","companyName":"Made-up","color":"violet","postingId":"p1","notificationsMuted":false,"revision":1,"createdAt": AT,"lastActivityAt": AT,"lastMessage":null,"unread":false,"activity":null,"outcome":null,"posting":{"id":"p1","title":"Made-up job","deadline":"2027-12-20","closed":false},"fit":{"score":82},"materialCount":1,"allowedSites":[{"id":"g1","host":"short.example","createdAt": AT}]})
}

fn bots(parts: &[&str]) -> Option<Json> {
    Some(match parts {
        ["bots"] => json!([bot()]),
        ["bots", _] => bot(),
        ["bots", _, "transcript"] => {
            json!([{"id":"t1","createdAt": AT,"user":{"id":"m1","body":"Hello","createdAt": AT,"attachments":[]},"assistant":{"id":"m2","body":"Hi","createdAt": AT,"status":"done","sources":[]}}])
        }
        ["bots", _, "routines"] => json!({"routines":[{"id":"r1","kind":"POSTING_WATCH","intervalMinutes":60,"enabled":true,"nextRunAt": AT}]}),
        ["me", "agenda"] => json!({"counts":{"needsMe":0,"inProgress":0,"doneToday":0},"sections":[]}),
        _ => return None,
    })
}

fn code(parts: &[&str]) -> Option<Json> {
    let session = || json!({"id":"s1","title":"Made-up session","status":"idle","keySource":"CREDITS","messages":[{"id":"m1","role":"user","body":"Hello"},{"id":"m2","role":"assistant","body":"Hi"}],"events":[]});
    Some(match parts {
        ["code", "sessions"] => json!([session()]),
        ["code", "sessions", _] => session(),
        ["code", "sessions", _, "publish"] => {
            json!({"id":"pub1","status":"PENDING","repo":"made-up/repo","branch":"change","baseBranch":"main","title":"Made-up change","summary":"","files":[],"totals":{"files":0,"added":0,"removed":0},"diff":"","createdAt": AT})
        }
        ["code", "sessions", _, "actions"] => json!([]),
        ["code", "plugins"] => {
            json!([{"id":"pl1","name":"Made-up plugin","description":"One","kind":"skill","installed":true,"enabled":true,"ready":true,"version":"1","permissions":[],"addedPermissions":[]}])
        }
        ["me", "code-keys"] => {
            json!({"available":true,"reason":null,"serverCreditsPer30Min":1,"keys":[],"companies":[{"company":"ANTHROPIC","available":true},{"company":"OPENAI","available":true}]})
        }
        ["me", "code-limits"] => {
            json!({"limits":[{"limit":"WEEK","usedPercent":10,"endsAt":"2027-12-20T00:00:00Z"}],"purchasedMicroCredits":0,"blocked":null,"ownKey":null})
        }
        _ => return None,
    })
}

fn document() -> Json {
    json!({"id":"d1","revision":1,"status":"ACTIVE","title":"Made-up document","kind":"RESUME","applicationId":"a1","template":null,"language":null,"content":{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Made-up text"}]}]},"blocks":[{"id":"b1","text":"Made-up text"}]})
}

fn file() -> Json {
    json!({"kind":"file","id":"f1","title":"made-up.pdf","mimeType":"application/pdf","size":1234,"pageCount":1,"origin":"AI","createdBy":null,"updatedAt": AT,"usedBy":[]})
}

fn materials(parts: &[&str]) -> Option<Json> {
    let evidence = || json!({"id":"e1","revision":1,"kind":"PROJECT","title":"Made-up work","sourceText":"Made-up text","skills":[],"verificationStatus":"UNVERIFIED","createdAt": AT,"updatedAt": AT});
    Some(match parts {
        ["materials"] => {
            json!({"counts":{"doc":1,"bookmark":0,"link":0},"sections":[{"section":"doc","items":[file()],"nextCursor":null},{"section":"bookmark","items":[],"nextCursor":null},{"section":"link","items":[],"nextCursor":null}]})
        }
        ["materials", _, _] => file(),
        ["documents", _] => document(),
        ["documents", _, "versions"] => {
            json!([{"id":"v2","changeNote":"Second","createdAt": AT,"content": document()["content"]},{"id":"v1","changeNote":"First","createdAt": AT,"content": document()["content"]}])
        }
        ["documents", _, "versions", _, "diff"] => json!({"unified":"@@ -1 +1 @@\n-old\n+new\n"}),
        ["career-evidence"] => json!([evidence()]),
        ["career-evidence", _] => evidence(),
        ["sources"] => json!([{"id":"f1","fileName":"made-up.pdf","size":1234,"createdAt": AT,"origin":"UPLOAD"}]),
        ["me", "bookmarks"] => json!([{"id":"p1","company":"Made-up","title":"Made-up job","location":"Seoul","careerMin":0,"careerMax":5,"deadline":null}]),
        ["me", "links"] => json!([{"id":"l1","title":"Made-up link","url":"https://short.example/a","kind":"blog"}]),
        _ => return None,
    })
}

fn application() -> Json {
    json!({"id":"a1","jobId":"job-1","company":"Made-up","title":"Made-up job","stage":"APPLIED","revision":1,"sentToCompany":true,"appliedAt": AT,"createdAt": AT,"postingId":"p1"})
}

fn mine(parts: &[&str]) -> Option<Json> {
    Some(match parts {
        ["me", "profile"] => {
            json!({"userId":"u1","displayName":"Made-up person","headline":"Engineer","tenureYears":3,"intro":"Hello","careers":[{"company":"Made-up","role":"Engineer","startedOn":"2020-03-01","endedOn":null,"description":""}],"skills":["Rust"]})
        }
        ["me", "settings"] => {
            json!({"locale":"ko","defaultTone":"as_is","notifyDeadline":true,"notifyOffer":true,"notifyComment":true,"notifyAiDone":true,"notifyApplicationStage":true,"aiAccessMode":"AUTO","allowAiReadMyFiles":true,"profilePublic":true})
        }
        ["me", "memories"] => json!([{"id":"m1","text":"Made-up memory","createdAt": AT,"updatedAt": AT}]),
        ["me", "memory-topics"] => json!([{"id":"t1","name":"Made-up topic","createdAt": AT}]),
        ["applications"] => json!([application()]),
        ["applications", _] => application(),
        ["applications", _, "sent"] => {
            json!({"copy":"KEPT","documents":[{"id":"d1","title":"Made-up document","content": document()["content"]}],"files":[],"profile":{"headline":"Engineer","careers":[]}})
        }
        ["billing"] => {
            json!({"plan":"PRO","monthlyMicroCredits":9000000,"spentMicroCredits":1000000,"creditsRefillAt":"2027-12-05T00:00:00Z","paymentsEnabled":true,"usageByBot":[{"id":"b1","name":"Made-up","usedMicroCredits":1000000}],"source":"APP_STORE","sourceBundleId":"app.push.bot"})
        }
        ["ai", "usage", "summary"] => {
            json!({"from": AT,"to": AT,"totalMicroCredits":1,"models":[],"buckets":[{"start":AT,"models":[],"settledMicroCredits":1,"writeOffMicroCredits":0,"totalMicroCredits":1}]})
        }
        ["integrations", "google"] => {
            json!({"enabled":true,"connected":true,"gmailStatus":"CONNECTED","calendarStatus":"CONNECTED","needsReauth":false,"lastSyncedAt": AT,"consentRequired":false,"consentVersion":"1.0"})
        }
        ["integrations", "notion"] => {
            json!({"enabled":true,"connected":true,"needsReauth":false,"pageIds":["n1"],"consentRequired":false,"consentVersion":"1.0"})
        }
        ["integrations", "notion", "search"] => json!([{"id":"n1","title":"Made-up page","untitled":false,"picked":false,"url":"https://short.example/n"}]),
        ["integrations", "drive"] => {
            json!({"enabled":true,"connected":true,"needsReauth":false,"files":[{"id":"g1","name":"made-up.pdf","mimeType":"application/pdf","status":"READY","sourceId":"f1","pickedAt": AT}],"consentRequired":false,"consentVersion":"1.0"})
        }
        ["integrations", "github"] => json!({"connected":true,"installed":true,"login":"made-up","repositories":1}),
        ["vault", "secrets"] => json!({"items":[{"secretRef":"s1","label":"Made-up login","site":{"name":"Made-up","domain":"short.example"}}]}),
        ["vault", "sites"] => json!({"items":[{"name":"Made-up","domain":"short.example"}]}),
        ["vault", "requests"] => {
            json!({"items":[{"requestId":"r1","botId":"b1","title":"Made-up login","site":{"name":"Made-up","domain":"short.example"},"type":"secureInput","kind":"password","label":"Made-up password","status":"pending"}]})
        }
        _ => return None,
    })
}
