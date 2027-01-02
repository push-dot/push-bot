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
    let vectors = vectors();
    let cases = vectors["masked"].as_array().unwrap();
    assert_eq!(cases.len(), 239);
    let mut wrong = Vec::new();
    for case in cases {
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
    let vectors = vectors();
    let cases = vectors["kept"].as_array().unwrap();
    assert_eq!(cases.len(), 157);
    let mut wrong = Vec::new();
    for case in cases {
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
    for text in ["9410-0112-3456-7892", "9410 0112-3456 7892", "9410.0112.3456.7892"] {
        assert_eq!(mask(text, now).kinds, [Kind::Card], "{text}");
    }
    for text in ["9410  0112  3456  7892", "9410\n0112\n3456\n7892", "| 9410 | 0112 | 3456 | 7892 |"] {
        assert_eq!(mask(text, now).text, text);
    }
}

fn each_becomes(cases: &[(&str, &str)]) {
    let now = now_ms();
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(text, expected)| {
            let masked = mask(text, now).text;
            (masked != *expected).then(|| format!("{text:?} {masked:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn an_amount_without_separators_stays_and_a_parted_number_before_won_is_masked() {
    each_becomes(&[
        ("국민은행488-1308-50985 원", "국민은행***-****-**985 원"),
        ("계좌 이체 1500000000 원", "계좌 이체 1500000000 원"),
        ("계좌\n8861\n226770\n70193원", "계좌\n****\n******\n**193원"),
    ]);
}

#[test]
fn after_its_word_a_resident_number_may_be_parted_by_any_signs() {
    each_becomes(&[
        ("주민번호 900\n101 , 123 : 4567", "주민번호 900\n101 , 1** : ****"),
        ("접수 900\n101 , 123 : 4567", "접수 900\n101 , 123 : 4567"),
    ]);
}

#[test]
fn health_insurance_takes_eleven_digits_but_no_phone_number() {
    each_becomes(&[
        ("건강보험 12 345 678 901", "건강보험 ** *** *** ***"),
        ("건강보험 010 1748.5884", "건강보험 010 1748.5884"),
        ("건강보험 1234567890", "건강보험 1234567890"),
    ]);
}

#[test]
fn nine_parted_digits_beside_passport_are_masked_unless_written_as_a_date() {
    each_becomes(&[
        ("여권 123 456 789", "여권 1** *** ***"),
        ("여권 202403151", "여권 2********"),
        ("여권 2024-03-15 1", "여권 2024-03-15 1"),
    ]);
}

#[test]
fn the_widest_of_the_finds_on_the_same_digits_is_masked() {
    each_becomes(&[
        ("13－40－492830－31 계좌", "13－**－******－** 계좌"),
        ("우리\n20040722-2805", "우리\n********-*805"),
        ("경기 1051206590820246 취득", "경기 ************0246 취득"),
        ("license: 461166238777", "license: 46**********"),
        ("유효기간 | 09 / 27", "유효기간 | ** / **"),
    ]);
}

#[test]
fn a_small_letter_a_longer_card_code_and_an_unparted_licence_shape_stay() {
    each_becomes(&[
        ("m 24815788", "m 24815788"),
        ("CVV:\n950-31-95813", "CVV:\n950-31-95813"),
        ("면허증 번호: 913-3913-35353", "면허증 번호: 913-3913-35353"),
    ]);
}

#[test]
fn a_shape_that_only_looks_like_a_phone_or_passport_number_is_read_as_what_it_is() {
    each_becomes(&[
        ("우리 | 0-1614996772 입금", "우리 | *-*******772 입금"),
        ("Passport No.20160805 원", "Passport No.20160805 원"),
        ("bank 4 5 0 6 1 7 1 3 0 4 5 5 3", "bank 4 5 0 6 1 7 1 * * * * * *"),
    ]);
}

#[test]
fn a_resident_number_stays_hidden_when_a_wider_account_covers_it() {
    each_becomes(&[
        ("| 계좌번호 | 960617\n6893925 |", "| 계좌번호 | ******\n******* |"),
        ("account 번호 261001 1939954원", "account 번호 ****** *******원"),
    ]);
}

#[test]
fn a_nine_card_takes_the_signs_that_stand_for_a_hyphen() {
    each_becomes(&[
        ("9321_0298_1961_9819", "****_****_****_9819"),
        ("9410.0112.3456.7892", "****.****.****.7892"),
        ("9410~0112/3456~7892", "****~****/****~7892"),
        ("9410..0112..3456..7892", "9410..0112..3456..7892"),
    ]);
}
