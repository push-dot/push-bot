pub fn with_particle(word: &str, pair: &str) -> String {
    format!("{word}{}", particle(word, pair))
}

pub fn particle(word: &str, pair: &str) -> String {
    let (with, without) = pair.split_once('/').unwrap_or((pair, pair));
    let chosen = match batchim(word) {
        Batchim::None => without,
        Batchim::Rieul if with == "으로" => without,
        _ => with,
    };
    chosen.to_string()
}

enum Batchim {
    None,
    Rieul,
    Some,
}

const HANGUL_FIRST: u32 = 0xAC00;
const HANGUL_LAST: u32 = 0xD7A3;
const JONGSEONG_COUNT: u32 = 28;
const RIEUL_JONG: u32 = 8;

fn batchim(word: &str) -> Batchim {
    let trimmed = word.trim_end_matches(|c: char| !c.is_alphanumeric() && !is_hangul(c));
    let Some(last) = trimmed.chars().last() else {
        return Batchim::None;
    };
    if is_hangul(last) {
        return match (last as u32 - HANGUL_FIRST) % JONGSEONG_COUNT {
            0 => Batchim::None,
            RIEUL_JONG => Batchim::Rieul,
            _ => Batchim::Some,
        };
    }
    if last.is_ascii_digit() {
        return if "013678".contains(last) { Batchim::Some } else { Batchim::None };
    }
    if last.is_ascii_alphabetic() {
        return latin(trimmed);
    }
    Batchim::None
}

fn is_hangul(c: char) -> bool {
    (HANGUL_FIRST..=HANGUL_LAST).contains(&(c as u32))
}

fn latin(word: &str) -> Batchim {
    let lower = word.to_ascii_lowercase();
    let mut letters = lower.chars().rev();
    let last = letters.next().unwrap_or(' ');
    let before = letters.next().unwrap_or(' ');
    match last {
        'l' => Batchim::Rieul,
        'a' | 'i' | 'o' | 'u' | 'y' | 'h' | 'w' => Batchim::None,
        'e' => match before {
            'l' => Batchim::Rieul,
            'm' | 'n' => Batchim::Some,
            _ => Batchim::None,
        },
        _ => Batchim::Some,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_particle_by_the_last_syllable() {
        assert_eq!(with_particle("비밀번호", "을/를"), "비밀번호를");
        assert_eq!(with_particle("여권번호", "을/를"), "여권번호를");
        assert_eq!(with_particle("사람인", "은/는"), "사람인은");
        assert_eq!(with_particle("원티드", "이/가"), "원티드가");
        assert_eq!(with_particle("잡코리아", "과/와"), "잡코리아와");
        assert_eq!(with_particle("운전면허", "을/를"), "운전면허를");
        assert_eq!(with_particle("이름", "을/를"), "이름을");
    }

    #[test]
    fn reads_a_latin_tail_like_korean() {
        assert_eq!(with_particle("Bot", "을/를"), "Bot을");
        assert_eq!(with_particle("Google", "이/가"), "Google이");
        assert_eq!(with_particle("Code", "을/를"), "Code를");
        assert_eq!(with_particle("Line", "이/가"), "Line이");
        assert_eq!(with_particle("Kakao", "을/를"), "Kakao를");
    }

    #[test]
    fn rieul_takes_ro_and_digits_follow_their_reading() {
        assert_eq!(with_particle("서울", "으로/로"), "서울로");
        assert_eq!(with_particle("집", "으로/로"), "집으로");
        assert_eq!(with_particle("PIN 6", "을/를"), "PIN 6을");
        assert_eq!(with_particle("PIN 2", "을/를"), "PIN 2를");
        assert_eq!(with_particle("", "을/를"), "를");
    }
}
