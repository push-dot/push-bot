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

pub fn is_refused_label(label: &str) -> bool {
    let squeezed = squeeze(label);
    REFUSED.iter().any(|word| squeezed.contains(word))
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
    fn allows_other_secrets() {
        for label in ["사람인 비밀번호", "인증 코드", "여권번호", "운전면허번호", "외국인등록번호", "API 키"] {
            assert!(!is_refused_label(label), "{label}");
        }
    }
}
