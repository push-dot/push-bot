use exact_data::crypto::{digest, Sha};
use exact_runner::{Outcome, Request};
use serde_json::{json, Value};

use super::constants::{EAS_PROJECT_ID, EXPO_TOKEN_URL};
use super::http::json_of;
use crate::shared::api::errors::{kind_of_status, network_failure, redact, ApiFailure, ErrorKind};
use crate::shared::utils::constants::{HTTP_ERROR, INVALID_RESPONSE};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expo {
    pub project_id: String,
    pub development: bool,
}

fn device_id(installation: &str) -> String {
    let mut bytes: Vec<u8> = digest(Sha::Sha256, installation.as_bytes())[..16].to_vec();
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

fn phone_environment_over_build_setting(device: &Value, stated: bool) -> Result<bool, String> {
    match device.get("environment") {
        None | Some(Value::Null) => Ok(stated),
        Some(read) if read == "development" => Ok(true),
        Some(read) if read == "production" => Ok(false),
        Some(read) => Err(format!(
            "subscription.apple.environment must be \"development\", \"production\" or null, not {read}"
        )),
    }
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

pub fn request(subscription: &Value, expo: &Expo) -> Result<Request, String> {
    let apple = subscription.get("apple").filter(|a| !text(a, "deviceToken").is_empty());
    let android = subscription
        .get("android")
        .filter(|a| !text(a, "token").is_empty() && !text(a, "installationId").is_empty());
    let (kind, platform, token, device, development) = match (apple, android) {
        (Some(a), _) => (
            "apns",
            "Apple",
            text(a, "deviceToken"),
            a,
            phone_environment_over_build_setting(a, expo.development)?,
        ),
        (None, Some(a)) => ("fcm", "Android", text(a, "token"), a, false),
        (None, None) => return Err("Expo push needs an APNs device token, or an Android FCM token and installationId".into()),
    };
    if expo.project_id.is_empty() {
        return Err("PUSH_BOT_EAS_PROJECT_ID is required for Expo push".into());
    }
    if text(device, "appId").is_empty() {
        return Err(format!("{platform} push subscription must name its application id"));
    }
    if text(device, "installationId").is_empty() {
        return Err(format!("{platform} push subscription must name its installationId"));
    }
    let body = json!({
        "type": kind,
        "deviceId": device_id(text(device, "installationId")),
        "development": development,
        "appId": text(device, "appId"),
        "deviceToken": token,
        "projectId": expo.project_id,
    });
    Ok(Request::post_json(EXPO_TOKEN_URL, &body.to_string()))
}

fn error_field(body: &[u8], field: &str) -> Option<String> {
    json_of(body)?.get("errors")?.as_array()?.first()?.get(field)?.as_str().map(str::to_string)
}

pub fn token_of(outcome: Outcome) -> Result<String, ApiFailure> {
    match outcome {
        Outcome::Response(r) if (200..300).contains(&r.status) => json_of(&r.body)
            .and_then(|b| b["data"]["expoPushToken"].as_str().filter(|t| !t.is_empty()).map(str::to_string))
            .ok_or_else(|| ApiFailure {
                kind: ErrorKind::Server,
                status: r.status,
                code: INVALID_RESPONSE.into(),
                message: "Expo push token exchange returned no expoPushToken".into(),
                user_message: None,
                details: None,
            }),
        Outcome::Response(r) => Err(ApiFailure {
            kind: kind_of_status(r.status),
            status: r.status,
            code: error_field(&r.body, "code").map(|code| redact(&code)).unwrap_or_else(|| HTTP_ERROR.into()),
            message: error_field(&r.body, "message")
                .map(|detail| redact(&detail))
                .unwrap_or_else(|| format!("Expo push token exchange failed ({})", r.status)),
            user_message: None,
            details: None,
        }),
        Outcome::Failed { message, .. } => Err(network_failure(&redact(&message))),
        _ => Err(network_failure("Expo push token exchange failed")),
    }
}

pub fn eas_project_id(from_env: &str) -> String {
    if from_env.is_empty() {
        EAS_PROJECT_ID.into()
    } else {
        from_env.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::testing::{body_of, reply};

    fn apple(token: &str) -> Value {
        json!({ "apple": { "deviceToken": token, "appId": "app.push.bot", "installationId": "i1" }, "android": null })
    }

    fn expo() -> Expo {
        Expo {
            project_id: "p1".into(),
            development: true,
        }
    }

    #[test]
    fn an_apns_subscription_asks_expo_for_its_token_with_the_installation_s_device_id() {
        let request = request(&apple("aa"), &expo()).unwrap();
        assert_eq!(request.url, "https://exp.host/--/api/v2/push/getExpoPushToken");
        assert_eq!(request.headers, vec![("content-type".to_string(), "application/json".to_string())]);
        let body = body_of(&request);
        let id = device_id("i1");
        assert_eq!(
            (
                body["type"].as_str(),
                body["deviceId"].as_str(),
                body["development"].as_bool(),
                body["appId"].as_str(),
                body["deviceToken"].as_str(),
                body["projectId"].as_str()
            ),
            (Some("apns"), Some(id.as_str()), Some(true), Some("app.push.bot"), Some("aa"), Some("p1"))
        );
        assert_eq!((id.len(), &id[14..15]), (36, "4"));
    }

    #[test]
    fn no_project_or_no_device_token_is_an_error_like_get_expo_push_token_async_throws() {
        assert!(request(&apple("aa"), &Expo::default())
            .unwrap_err()
            .contains("PUSH_BOT_EAS_PROJECT_ID is required for Expo push"));
        assert!(request(&json!({ "apple": null, "android": null }), &expo()).is_err());
    }

    #[test]
    fn an_http_error_keeps_only_the_status_and_expo_code_message_without_token_values() {
        let apns = "ab".repeat(32);
        let body = json!({ "errors": [{ "code": "VALIDATION_ERROR", "message": format!("bad ExponentPushToken[secret] {apns}") }], "debug": "unavailable" });
        let error = token_of(reply(400, body)).unwrap_err();
        assert_eq!((error.status, error.code.as_str()), (400, "VALIDATION_ERROR"));
        assert!(error.message.starts_with("bad "), "{error:?}");
        assert!(!error.message.contains("ExponentPushToken"), "{error:?}");
        assert!(!error.message.contains(&apns), "{error:?}");
        assert!(!error.message.contains("unavailable"), "{error:?}");
    }

    #[test]
    fn the_reply_gives_the_token_or_the_failure() {
        assert_eq!(
            token_of(reply(200, json!({ "data": { "expoPushToken": "ExponentPushToken[aa]" } }))),
            Ok("ExponentPushToken[aa]".into())
        );
        assert!(token_of(reply(200, json!({ "data": {} }))).is_err());
        let error = token_of(reply(500, json!("down"))).unwrap_err();
        assert_eq!((error.status, error.code.as_str()), (500, "HTTP_ERROR"));
        assert!(error.log_reason().contains("HTTP 500"), "{error:?}");
    }
}
