mod fold;
mod link;
mod notice;
mod numbers;
mod pieces;
mod stays;
#[cfg(test)]
mod tests;
mod words;

pub use notice::{found_text, kinds_text, removed_reason};
pub use pieces::{pieces_with_numbers, TextPiece};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Resident,
    Passport,
    DriverLicence,
    Card,
    CardCode,
    Account,
    HealthInsurance,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Resident => "RESIDENT_NUMBER",
            Kind::Passport => "PASSPORT",
            Kind::DriverLicence => "DRIVER_LICENCE",
            Kind::Card => "CARD",
            Kind::CardCode => "CARD_CODE",
            Kind::Account => "ACCOUNT",
            Kind::HealthInsurance => "HEALTH_INSURANCE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Masked {
    pub text: String,
    pub kinds: Vec<Kind>,
}

impl Masked {
    pub fn found(&self) -> bool {
        !self.kinds.is_empty()
    }
}

pub fn mask(text: &str, now_ms: f64) -> Masked {
    let mut chars = Vec::with_capacity(text.len());
    let mut hidden = Vec::new();
    let mut kinds = Vec::new();
    let mut at = 0;
    while at < text.len() {
        if let Some(end) = link::end_of(text, at) {
            link::scan(&text[at..end], at, now_ms, &mut hidden, &mut kinds);
            fold::push(&mut chars, fold::BARRIER, at, 0, 0);
            at = end;
            continue;
        }
        let c = text[at..].chars().next().unwrap_or(char::REPLACEMENT_CHARACTER);
        fold::push(&mut chars, c, at, c.len_utf8(), 1);
        at += c.len_utf8();
    }
    let mut hide = vec![false; chars.len()];
    words::passports(&chars, &mut hide, &mut kinds);
    numbers::scan(&chars, now_ms, &mut hide, &mut kinds);
    words::codes(&chars, &mut hide, &mut kinds);
    hidden.extend(chars.iter().zip(&hide).filter(|(_, hide)| **hide).map(|(ch, _)| (ch.at, ch.len, ch.stars)));
    hidden.sort_unstable();
    kinds.sort_unstable();
    kinds.dedup();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for (at, len, stars) in hidden {
        if at < copied {
            continue;
        }
        out.push_str(&text[copied..at]);
        out.extend(std::iter::repeat_n('*', stars));
        copied = at + len;
    }
    out.push_str(&text[copied..]);
    Masked { text: out, kinds }
}
