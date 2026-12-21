use crate::features::my::constants::*;
use crate::features::terms::{Business, LegalOperator};
use crate::shared::utils::text::encode_uri_component;
use crate::shared::utils::time::Local;

pub struct SupportContext<'a> {
    pub version: &'a str,
    pub build: &'a str,
    pub screen: &'a str,
    pub os: &'a str,
    pub diagnostics: &'a str,
}

pub fn support_body(context: &SupportContext<'_>) -> String {
    let mut lines = vec![
        String::new(),
        "(여기에 내용을 적어 주세요)".to_string(),
        String::new(),
        format!("앱 버전: {}", context.version),
        format!("빌드: {}", context.build),
        format!("화면: {}", context.screen),
        format!("OS 버전: {}", context.os),
    ];
    let diagnostics = context.diagnostics.trim();
    if !diagnostics.is_empty() {
        lines.push("시작 진단:".into());
        lines.push(diagnostics.into());
    }
    lines.join("\n")
}

pub fn tone_row_label(label: &str) -> String {
    format!("말투 {label}")
}

pub fn failed_text(title: &str) -> String {
    format!("{title}. {RETRY_BODY}")
}

pub fn marketing_result(on: bool, iso: Option<&str>, now: &Local) -> String {
    let d = iso.filter(|i| !i.is_empty()).and_then(|i| now.zone.parse(i)).unwrap_or(*now);
    let answer = if on { "받기로" } else { "받지 않기로" };
    format!("{}년 {}월 {}일, Push 혜택·이벤트 알림을 {answer} 했어요", d.year, d.month, d.day)
}

pub fn marketing_opt_in_notice(iso: Option<&str>, now: &Local) -> String {
    let d = iso.filter(|i| !i.is_empty()).and_then(|i| now.zone.parse(i)).unwrap_or(*now);
    format!("{}년 {}월 {}일, 광고성 정보 수신에 동의했어요", d.year, d.month, d.day)
}

pub fn phone_text(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    let local = digits.strip_prefix("82").map(|rest| format!("0{rest}")).unwrap_or(digits);
    if local.len() == 11 && local.starts_with("010") {
        format!("{}-{}-{}", &local[0..3], &local[3..7], &local[7..])
    } else if raw.is_empty() {
        String::new()
    } else {
        raw.to_string()
    }
}

pub fn paid_lines() -> Vec<String> {
    crate::features::billing::SUBSCRIPTION_TERMS
        .into_iter()
        .chain(crate::features::billing::CREDIT_TERMS)
        .map(str::to_string)
        .collect()
}

pub fn support_mail(op: &LegalOperator, context: &SupportContext<'_>) -> String {
    format!("{}{}?body={}", MAILTO, op.contact_email(), encode_uri_component(&support_body(context)))
}

pub fn business_lines(op: &LegalOperator) -> Vec<String> {
    let LegalOperator::Business(b) = op else { return vec![] };
    let Business {
        trade_name,
        representative,
        business_number,
        mail_order_number,
        address,
        phone,
        contact_email,
        hosting_provider,
    } = b;
    vec![
        format!("상호 {trade_name}"),
        format!("대표자 {representative}"),
        format!("사업자등록번호 {business_number}"),
        format!("통신판매업 신고번호 {mail_order_number}"),
        format!("주소 {address}"),
        format!("대표전화 {phone}"),
        format!("이메일 {contact_email}"),
        format!("호스팅서비스 제공자 {hosting_provider}"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::terms::Business;
    use crate::shared::utils::time::Zone;

    const KST: Zone = Zone::new(540);

    #[test]
    fn marketing_result_names_the_day_and_the_answer() {
        let now = KST.parse("2026-12-04T10:00").unwrap();
        let at = KST.parse("2026-11-09T12:00").unwrap().ms;
        let iso = format!("{}Z", utc_iso(at));
        assert_eq!(
            marketing_result(true, Some(&iso), &now),
            "2026년 11월 9일, Push 혜택·이벤트 알림을 받기로 했어요"
        );
        assert_eq!(
            marketing_result(false, Some(&iso), &now),
            "2026년 11월 9일, Push 혜택·이벤트 알림을 받지 않기로 했어요"
        );
        let jan = KST.date(2026, 1, 2);
        assert_eq!(
            marketing_result(false, None, &jan),
            "2026년 1월 2일, Push 혜택·이벤트 알림을 받지 않기로 했어요"
        );
        assert_eq!(
            marketing_result(true, Some("someday"), &jan),
            "2026년 1월 2일, Push 혜택·이벤트 알림을 받기로 했어요"
        );
    }

    fn utc_iso(ms: f64) -> String {
        let d = Zone::new(0).at(ms);
        format!("{}-{:02}-{:02}T{:02}:{:02}:00.000", d.year, d.month, d.day, d.hour, d.minute)
    }

    #[test]
    fn marketing_opt_in_notice_names_the_day() {
        let now = KST.parse("2026-12-04T10:00").unwrap();
        let at = KST.parse("2026-11-09T12:00").unwrap().ms;
        let iso = format!("{}Z", utc_iso(at));
        assert_eq!(marketing_opt_in_notice(Some(&iso), &now), "2026년 11월 9일, 광고성 정보 수신에 동의했어요");
        let jan = KST.date(2026, 1, 2);
        assert_eq!(marketing_opt_in_notice(None, &jan), "2026년 1월 2일, 광고성 정보 수신에 동의했어요");
    }

    #[test]
    fn row_labels() {
        assert_eq!(tone_row_label("그대로"), "말투 그대로");
        assert_eq!(failed_text(FAILED_MARKETING), "알림 설정을 바꾸지 못했어요. 잠시 뒤에 다시 해 주세요.");
    }

    #[test]
    fn business_lines_list_a_business_operator_and_none_for_an_individual() {
        let business = LegalOperator::Business(Business {
            trade_name: "데브씨와이준".into(),
            hosting_provider: "Cloudflare, Inc., HOSTINGER PTE LTD".into(),
            ..Business::default()
        });
        assert_eq!(business_lines(&business)[0], "상호 데브씨와이준");
        assert_eq!(
            business_lines(&business).last().map(String::as_str),
            Some("호스팅서비스 제공자 Cloudflare, Inc., HOSTINGER PTE LTD")
        );
        let person = LegalOperator::Individual {
            display_name: "홍길동".into(),
            contact_email: "a@b.c".into(),
        };
        assert_eq!(business_lines(&person), Vec::<String>::new());
        let context = SupportContext {
            version: "1.2.3",
            build: "45",
            screen: "마이",
            os: "ios 26.0",
            diagnostics: "",
        };
        assert_eq!(
            support_mail(&person, &context),
            format!("mailto:a@b.c?body={}", encode_uri_component(&support_body(&context)))
        );
    }

    #[test]
    fn a_support_body_starts_with_room_to_write_and_carries_app_info_only() {
        let context = SupportContext {
            version: "1.2.3",
            build: "45",
            screen: "마이",
            os: "ios 26.0",
            diagnostics: "startedAt 1 app 1.2.3 (45)\naccess 12ms network",
        };
        let body = support_body(&context);
        assert!(body.starts_with("\n(여기에 내용을 적어 주세요)\n"));
        for expected in [
            "앱 버전: 1.2.3",
            "빌드: 45",
            "화면: 마이",
            "OS 버전: ios 26.0",
            "시작 진단:\nstartedAt 1 app 1.2.3 (45)\naccess 12ms network",
        ] {
            assert!(body.contains(expected), "{expected} missing from {body}");
        }
        for secret in ["accountId", "userId", "010-1234-5678", "user@example.com", "accessToken", "refreshToken"] {
            assert!(!body.contains(secret), "{secret} leaked into {body}");
        }
        let without = SupportContext { diagnostics: "", ..context };
        assert!(!support_body(&without).contains("시작 진단"));
    }

    #[test]
    fn a_korean_mobile_number_is_shown_with_hyphens_and_anything_else_is_kept() {
        assert_eq!(phone_text("01012345678"), "010-1234-5678");
        assert_eq!(phone_text("+82 10-1234-5678"), "010-1234-5678");
        assert_eq!(phone_text(""), "");
        assert_eq!(phone_text("02-123-4567"), "02-123-4567");
    }

    #[test]
    fn paid_lines_are_the_subscription_terms_then_the_credit_terms() {
        let lines = paid_lines();
        assert_eq!(lines.len(), 10);
        assert_eq!(lines[0], "PRO와 ULTRA는 1개월 구독이에요. 해지하지 않으면 매달 같은 금액이 자동으로 결제돼요.");
        assert_eq!(lines[6], "크레딧은 한 번만 결제하는 상품이에요. 사용 기한이 없고 플랜이 끝나도 남아 있어요.");
    }
}
