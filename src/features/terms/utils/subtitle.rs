use crate::features::terms::constants::OPERATOR_DOCUMENTS;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Business {
    pub trade_name: String,
    pub representative: String,
    pub business_number: String,
    pub mail_order_number: String,
    pub address: String,
    pub phone: String,
    pub contact_email: String,
    pub hosting_provider: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LegalOperator {
    Individual { display_name: String, contact_email: String },
    Business(Business),
}

impl LegalOperator {
    pub fn contact_email(&self) -> &str {
        match self {
            LegalOperator::Individual { contact_email, .. } | LegalOperator::Business(Business { contact_email, .. }) => contact_email,
        }
    }
}

pub fn legal_subtitle(kind: &str, effective: &str, operator: &LegalOperator) -> String {
    match operator {
        LegalOperator::Individual { display_name, .. } if OPERATOR_DOCUMENTS.contains(&kind) => {
            format!("{effective} · 운영자 {display_name}")
        }
        _ => effective.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_individual_operator_is_named_and_only_on_its_two_documents() {
        let person = LegalOperator::Individual {
            display_name: "홍길동".into(),
            contact_email: "a@b.c".into(),
        };
        assert_eq!(
            legal_subtitle(
                "privacyPolicy",
                "시행일 2026년 11월 9일 · 버전 1.0",
                &LegalOperator::Business(Business::default())
            ),
            "시행일 2026년 11월 9일 · 버전 1.0"
        );
        assert_eq!(legal_subtitle("privacyPolicy", "시행일", &person), "시행일 · 운영자 홍길동");
        assert_eq!(legal_subtitle("marketingConsent", "시행일", &person), "시행일");
    }
}
