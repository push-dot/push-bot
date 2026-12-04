mod constants;

pub use constants::{
    FAILED_MARKETING, FAILED_MEMORY_REMOVE, FAILED_MEMORY_UPDATE, FAILED_REFERENCE, LANGS, READ_FILES_KEY, READ_FILES_LABEL, RETRY_BODY, THEMES,
};

use crate::features::terms::{Business, LegalOperator};
use super::time::Local;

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

pub fn support_mail(op: &LegalOperator) -> String {
    format!("{}{}", constants::MAILTO, op.contact_email())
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
    } = b;
    vec![
        format!("상호 {trade_name}"),
        format!("대표자 {representative}"),
        format!("사업자등록번호 {business_number}"),
        format!("통신판매업 신고번호 {mail_order_number}"),
        format!("주소 {address}"),
        format!("대표전화 {phone}"),
        format!("이메일 {contact_email}"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::terms::Business;
    use crate::domain::time::Zone;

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
    fn row_labels() {
        assert_eq!(tone_row_label("그대로"), "말투 그대로");
        assert_eq!(failed_text(FAILED_MARKETING), "알림 수신 설정을 바꾸지 못했어요. 잠시 뒤에 다시 해 주세요.");
    }

    #[test]
    fn business_lines_list_a_business_operator_and_none_for_an_individual() {
        let business = LegalOperator::Business(Business {
            trade_name: "데브씨와이준".into(),
            ..Business::default()
        });
        assert_eq!(business_lines(&business)[0], "상호 데브씨와이준");
        let person = LegalOperator::Individual {
            display_name: "홍길동".into(),
            contact_email: "a@b.c".into(),
        };
        assert_eq!(business_lines(&person), Vec::<String>::new());
        assert_eq!(support_mail(&person), "mailto:a@b.c");
    }
}
