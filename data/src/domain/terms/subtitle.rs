use super::constants::OPERATOR_DOCUMENTS;

pub enum LegalOperator {
    Individual { display_name: &'static str },
    Business,
}

pub const LEGAL_OPERATOR: LegalOperator = LegalOperator::Business;

pub fn legal_subtitle(kind: &str, effective: &str, operator: &LegalOperator) -> String {
    match operator {
        LegalOperator::Individual { display_name } if OPERATOR_DOCUMENTS.contains(&kind) => {
            format!("{effective} · 운영자 {display_name}")
        }
        _ => effective.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERSON: LegalOperator = LegalOperator::Individual { display_name: "홍길동" };

    #[test]
    fn only_an_individual_operator_is_named_and_only_on_its_two_documents() {
        assert_eq!(
            legal_subtitle("privacyPolicy", "시행일 2026년 11월 9일 · 버전 1.0", &LEGAL_OPERATOR),
            "시행일 2026년 11월 9일 · 버전 1.0"
        );
        assert_eq!(legal_subtitle("privacyPolicy", "시행일", &PERSON), "시행일 · 운영자 홍길동");
        assert_eq!(legal_subtitle("marketingConsent", "시행일", &PERSON), "시행일");
    }
}
