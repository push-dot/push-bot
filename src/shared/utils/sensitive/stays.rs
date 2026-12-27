use super::fold::Ch;

const PHONE_PREFIXES: [&str; 9] = ["10", "11", "16", "17", "18", "19", "2", "70", "80"];
const COMPANY_WEIGHTS: [u32; 9] = [1, 3, 7, 1, 3, 7, 1, 3, 5];

fn groups(written: &[Ch]) -> Option<Vec<String>> {
    if !written.iter().all(|ch| ch.c.is_ascii_digit() || matches!(ch.c, ' ' | '-' | '\n')) {
        return None;
    }
    let text: String = written.iter().map(|ch| ch.c).collect();
    Some(text.split([' ', '-', '\n']).filter(|part| !part.is_empty()).map(str::to_string).collect())
}

fn within(part: &str, from: u32, to: u32) -> bool {
    part.len() <= 2 && part.parse().is_ok_and(|value| (from..=to).contains(&value))
}

fn year(part: &str) -> bool {
    part.len() == 4 && (part.starts_with("19") || part.starts_with("20"))
}

fn date_sizes(groups: &[String]) -> Vec<usize> {
    let mut sizes = Vec::new();
    match groups {
        [whole, ..] if whole.len() == 8 => {
            if year(&whole[..4]) && within(&whole[4..6], 1, 12) && within(&whole[6..], 1, 31) {
                sizes.push(1);
            }
        }
        [first, month, rest @ ..] if year(first) && within(month, 1, 12) => {
            sizes.push(2);
            if rest.first().is_some_and(|day| within(day, 1, 31)) {
                sizes.push(3);
            }
        }
        _ => {}
    }
    sizes
}

fn two_dates(groups: &[String]) -> bool {
    date_sizes(groups)
        .into_iter()
        .any(|first| date_sizes(&groups[first..]).contains(&(groups.len() - first)))
}

fn phone_with_country_code(groups: &[String]) -> bool {
    let [country, rest @ ..] = groups else { return false };
    let digits = rest.concat();
    let zero = usize::from(digits.starts_with('0'));
    let ends: Vec<usize> = rest
        .iter()
        .scan(0, |end, part| {
            *end += part.len();
            Some(*end)
        })
        .collect();
    let area = (3..=6).flat_map(|tens| (1..=5).map(move |ones| format!("{tens}{ones}")));
    let internet = (500..510).map(|number| number.to_string());
    let numbered = PHONE_PREFIXES.iter().map(|prefix| prefix.to_string()).chain(area).chain(internet);
    country == "82"
        && numbered.filter(|prefix| digits[zero..].starts_with(prefix.as_str())).any(|prefix| {
            let head = zero + prefix.len();
            (3..=4).any(|middle| digits.len() == head + middle + 4 && ends.iter().all(|&end| end == head || end == head + middle || end == digits.len()))
        })
}

pub fn dates_or_phone(written: &[Ch]) -> bool {
    groups(written).is_some_and(|groups| two_dates(&groups) || phone_with_country_code(&groups))
}

pub fn company_number(written: &[Ch]) -> bool {
    let text: String = written.iter().map(|ch| ch.c).filter(|c| !matches!(c, ' ' | '\n')).collect();
    let parts: Vec<&str> = text.split('-').collect();
    if parts.iter().map(|part| part.len()).ne([3, 2, 5]) {
        return false;
    }
    let digits: Vec<u32> = text.chars().filter_map(|c| c.to_digit(10)).collect();
    if digits.len() != 10 {
        return false;
    }
    let total: u32 = COMPANY_WEIGHTS.iter().zip(&digits).map(|(weight, digit)| weight * digit).sum::<u32>() + digits[8] * 5 / 10;
    (10 - total % 10) % 10 == digits[9]
}
