use super::*;
use crate::shared::utils::time::Zone;
use serde_json::Value;

const VECTORS: &str = include_str!("../../fixtures/sensitive-number-vectors.json");

fn vectors() -> Value {
    serde_json::from_str(VECTORS).unwrap()
}

fn now_ms() -> f64 {
    let vectors = vectors();
    let mut parts = vectors["today"].as_str().unwrap().split('-').map(|part| part.parse::<u32>().unwrap());
    let (year, month, day) = (parts.next().unwrap(), parts.next().unwrap(), parts.next().unwrap());
    Zone::new(0).date(i64::from(year), month, day).ms
}

#[test]
fn every_shared_case_is_masked_as_listed_with_its_kinds() {
    let now = now_ms();
    let mut wrong = Vec::new();
    for case in vectors()["masked"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        let masked = mask(text, now);
        let kinds: Vec<&str> = masked.kinds.iter().map(|kind| kind.name()).collect();
        if masked.text != case["masked"].as_str().unwrap() || serde_json::json!(kinds) != case["kinds"] {
            wrong.push(format!("{text:?} {:?} {kinds:?}", masked.text));
        }
    }
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_shared_kept_case_stays() {
    let now = now_ms();
    let mut wrong = Vec::new();
    for case in vectors()["kept"].as_array().unwrap() {
        let text = case.as_str().unwrap();
        let masked = mask(text, now);
        if masked.text != text || masked.found() {
            wrong.push(format!("{text:?} {:?}", masked.text));
        }
    }
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_number_from_two_neighbouring_pieces_on_one_line_is_masked() {
    let now = now_ms();
    for (input, expected) in [
        ("900101-1234567", "900101-1******"),
        ("900101- 1234567", "900101- 1******"),
        ("900101 - 1234567", "900101 - 1******"),
    ] {
        let masked = mask(input, now);
        assert_eq!(masked.text, expected, "{input}");
        assert!(masked.found(), "{input}");
    }
}

#[test]
fn impossible_birthdays_are_kept_without_a_panic() {
    let now = now_ms();
    for input in ["000000-1234567", "900001-1234567", "901332-1234567", "990229-1234567"] {
        let masked = mask(input, now);
        assert_eq!(masked.text, input, "{input}");
        assert!(!masked.found(), "{input}");
    }
}

#[test]
fn an_area_code_after_the_country_code_is_a_phone_number() {
    for input in ["Account +82 45 123 4567", "Account 82 45-123-4567", "account 82-505-123-4567"] {
        assert_eq!(mask(input, now_ms()).text, input);
    }
}

#[test]
fn a_number_at_the_end_and_after_an_emoji_is_masked_without_a_panic() {
    let now = now_ms();
    for (input, expected) in [("주민번호 900101-1234567", "주민번호 900101-1******"), ("😀900101-1234567", "😀900101-1******")] {
        let masked = mask(input, now);
        assert_eq!(masked.text, expected, "{input}");
        assert!(masked.found(), "{input}");
    }
}

fn piece(index: usize, text: &str, x: f64, y: f64) -> TextPiece {
    TextPiece {
        index,
        text: text.into(),
        x,
        y,
        width: 0.15,
        height: 0.1,
    }
}

#[test]
fn pieces_with_numbers_reads_lines_from_top_to_bottom_and_left_to_right() {
    let now = now_ms();
    let shuffled = [piece(2, "1234567", 0.4, 0.0), piece(0, "주민등록번호", 0.0, 0.0), piece(1, "900101-", 0.2, 0.0)];
    assert_eq!(pieces_with_numbers(&shuffled, now), vec![1, 2]);
    let three = [piece(0, "900101", 0.0, 0.0), piece(1, "-", 0.2, 0.0), piece(2, "1234567", 0.4, 0.0)];
    assert_eq!(pieces_with_numbers(&three, now), vec![0, 1, 2]);
    let columns = [
        piece(0, "주민등록번호", 0.0, 0.0),
        piece(1, "900101-1234567", 0.6, 0.0),
        piece(2, "다른 줄", 0.0, 0.3),
    ];
    assert_eq!(pieces_with_numbers(&columns, now), vec![1]);
    let split_columns = [piece(0, "900101-", 0.0, 0.0), piece(1, "1234567", 0.6, 0.0)];
    assert_eq!(pieces_with_numbers(&split_columns, now), vec![0, 1]);
}

#[test]
fn pieces_with_numbers_marks_a_number_split_across_two_pieces_on_one_line() {
    let now = now_ms();
    let pieces = [
        TextPiece {
            index: 0,
            text: "주민등록번호".into(),
            x: 0.0,
            y: 0.0,
            width: 0.2,
            height: 0.1,
        },
        TextPiece {
            index: 1,
            text: "900101-".into(),
            x: 0.2,
            y: 0.0,
            width: 0.2,
            height: 0.1,
        },
        TextPiece {
            index: 2,
            text: "1234567".into(),
            x: 0.4,
            y: 0.0,
            width: 0.2,
            height: 0.1,
        },
        TextPiece {
            index: 3,
            text: "다음 줄 900101-1234567".into(),
            x: 0.0,
            y: 0.2,
            width: 0.4,
            height: 0.1,
        },
    ];
    assert_eq!(pieces_with_numbers(&pieces, now), vec![1, 2, 3]);
    let single = [TextPiece {
        index: 0,
        text: "주민번호 900101-1234567".into(),
        x: 0.0,
        y: 0.0,
        width: 0.4,
        height: 0.1,
    }];
    assert_eq!(pieces_with_numbers(&single, now), vec![0]);
    let order = [
        TextPiece {
            index: 0,
            text: "주문번호".into(),
            x: 0.0,
            y: 0.0,
            width: 0.2,
            height: 0.1,
        },
        TextPiece {
            index: 1,
            text: "2401011234567".into(),
            x: 0.2,
            y: 0.0,
            width: 0.2,
            height: 0.1,
        },
    ];
    assert!(pieces_with_numbers(&order, now).is_empty());
}

#[test]
fn a_nine_card_without_a_check_digit_needs_one_blank_or_hyphen_between_its_groups() {
    let now = now_ms();
    for text in ["9410-0112-3456-7892", "9410 0112-3456 7892"] {
        assert_eq!(mask(text, now).kinds, [Kind::Card], "{text}");
    }
    for text in [
        "9410.0112.3456.7892",
        "9410  0112  3456  7892",
        "9410\n0112\n3456\n7892",
        "| 9410 | 0112 | 3456 | 7892 |",
    ] {
        assert_eq!(mask(text, now).text, text);
    }
}
