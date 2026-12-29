const REFUSED: [&str; 14] = [
    "주민등록번호",
    "주민등록",
    "주민번호",
    "주민번호뒷자리",
    "카드번호",
    "신용카드",
    "체크카드",
    "카드비밀번호",
    "카드비번",
    "cvc",
    "cvv",
    "cardnumber",
    "creditcard",
    "rrn",
];

fn squeeze(label: &str) -> String {
    label.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn is_identity_label(label: &str) -> bool {
    let squeezed = squeeze(label);
    [
        "여권",
        "운전면허",
        "외국인등록",
        "passport",
        "driverlicense",
        "driverslicense",
        "alienregistration",
    ]
    .iter()
    .any(|word| squeezed.contains(word))
}

fn holds_ssn(label: &str) -> bool {
    squeeze(label).contains("socialsecurity") || label.split(|c: char| !c.is_alphanumeric()).any(|part| part.eq_ignore_ascii_case("ssn"))
}

pub fn is_refused_label(label: &str) -> bool {
    let squeezed = squeeze(label);
    REFUSED.iter().any(|word| squeezed.contains(word)) || is_identity_label(label) || holds_ssn(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_resident_registration_and_card_numbers() {
        for label in [
            "주민등록번호",
            "주민 등록 번호 뒷자리",
            "주민번호",
            "신용카드 번호",
            "카드번호",
            "카드 비밀번호",
            "Card Number",
            "CVC",
            "체크카드",
        ] {
            assert!(is_refused_label(label), "{label}");
        }
    }

    #[test]
    fn refuses_identity_documents() {
        for label in [
            "여권번호",
            "운전면허번호",
            "외국인등록번호",
            "Passport",
            "Driver's License",
            "Alien Registration",
        ] {
            assert!(is_refused_label(label), "{label}");
        }
    }

    #[test]
    fn allows_other_secrets() {
        for label in ["사람인 비밀번호", "인증 코드", "API 키"] {
            assert!(!is_refused_label(label), "{label}");
        }
    }

    #[test]
    fn refuses_a_social_security_number() {
        for label in ["SSN", "ssn", "social security", "Social Security", "socialsecurity"] {
            assert!(is_refused_label(label), "{label}");
        }
    }

    #[test]
    fn allows_words_that_only_look_like_ssn() {
        for label in ["Password", "className", "session"] {
            assert!(!is_refused_label(label), "{label}");
        }
    }
}
