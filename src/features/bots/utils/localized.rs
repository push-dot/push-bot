use std::fmt::Write as _;
use std::sync::OnceLock;

pub enum Slot {
    Number(f64),
}

pub fn warm(language: &str) {
    let _ = (
        now(language),
        yesterday(language),
        minutes_ago(language),
        hours_ago(language),
        month_day(language),
        full_date(language),
        mascot_help(language),
        mascot_done(language),
        mascot_work(language),
        mascot_think(language),
        mascot_idle(language),
        mascot_done_spoken(language),
        row_failed(language),
        posting_deadline(language),
        posting_always(language),
        career_newcomer(language),
        career_min_only(language),
        career_exact(language),
        career_exact_one(language),
        career_range(language),
    );
}

pub fn is_english(language: &str) -> bool {
    language.get(..2).is_some_and(|prefix| prefix.eq_ignore_ascii_case("en"))
}

pub fn push_template(out: &mut String, template: &str, values: &[(&str, Slot)]) {
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('}') else {
            out.push_str(&rest[start..]);
            return;
        };
        let name = &rest[start + 1..start + end];
        match values.iter().find(|(candidate, _)| *candidate == name) {
            Some((_, Slot::Number(value))) => {
                let _ = write!(out, "{value}");
            }
            None => out.push_str(&rest[start..start + end + 1]),
        }
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
}

pub fn now(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.time.now", &[])
    })
}

pub fn yesterday(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.time.yesterday", &[])
    })
}

pub fn minutes_ago(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.time.minutesAgo", &[])
    })
}

pub fn hours_ago(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.time.hoursAgo", &[])
    })
}

pub fn month_day(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.time.monthDay", &[])
    })
}

pub fn full_date(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.time.fullDate", &[])
    })
}

pub fn mascot_help(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.mascot.help", &[])
    })
}

pub fn mascot_done(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.mascot.done", &[])
    })
}

pub fn mascot_work(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.mascot.work", &[])
    })
}

pub fn mascot_think(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.mascot.think", &[])
    })
}

pub fn mascot_idle(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.mascot.idle", &[])
    })
}

pub fn mascot_done_spoken(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.mascot.doneSpoken", &[])
    })
}

pub fn row_failed(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.row.failed", &[])
    })
}

pub fn posting_deadline(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.posting.deadline", &[])
    })
}

pub fn posting_always(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.posting.always", &[])
    })
}

pub fn career_newcomer(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.career.newcomer", &[])
    })
}

pub fn career_min_only(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.career.minOnly", &[])
    })
}

pub fn career_exact(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.career.exact", &[])
    })
}

pub fn career_exact_one(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.career.exactOne", &[])
    })
}

pub fn career_range(language: &str) -> &'static str {
    static KO: OnceLock<&'static str> = OnceLock::new();
    static EN: OnceLock<&'static str> = OnceLock::new();
    cached_with(language, &KO, &EN, || {
        crate::shared::utils::catalog::catalog_text(language, "bot.career.range", &[])
    })
}

fn cached_with(language: &str, ko: &'static OnceLock<&'static str>, en: &'static OnceLock<&'static str>, build: impl FnOnce() -> String) -> &'static str {
    let cell = if is_english(language) { en } else { ko };
    cell.get_or_init(|| Box::leak(build().into_boxed_str()))
}
