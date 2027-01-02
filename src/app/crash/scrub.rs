use crate::shared::api::errors::redact_secrets;
use crate::shared::utils::sensitive::mask;

fn is_email_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'%' | b'+' | b'-')
}

fn redact_emails(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            let mut start = i;
            while start > 0 && is_email_byte(bytes[start - 1]) {
                start -= 1;
            }
            let mut end = i + 1;
            while end < bytes.len() && is_email_byte(bytes[end]) {
                end += 1;
            }
            if start < i && end > i + 1 && text[start..end].contains('.') {
                out.truncate(out.len() - (i - start));
                out.push_str("[redacted]");
                i = end;
                continue;
            }
        }
        let ch = text[i..].chars().next().expect("a char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn uuid_at(bytes: &[u8], at: usize) -> bool {
    if at + 36 > bytes.len() {
        return false;
    }
    bytes[at..at + 36].iter().enumerate().all(|(offset, byte)| {
        if matches!(offset, 8 | 13 | 18 | 23) {
            *byte == b'-'
        } else {
            byte.is_ascii_hexdigit()
        }
    })
}

fn redact_uuids(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let boundary = i == 0 || !bytes[i - 1].is_ascii_hexdigit();
        if boundary && uuid_at(bytes, i) {
            out.push_str("[redacted]");
            i += 36;
            continue;
        }
        let ch = text[i..].chars().next().expect("a char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn phone_end(bytes: &[u8], at: usize) -> Option<usize> {
    let mut i = at;
    let mut digits = 0;
    let mut separators = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'0'..=b'9' => {
                digits += 1;
                i += 1;
            }
            b'+' if i == at => i += 1,
            b' ' | b'-' | b'.' | b'(' | b')' => {
                separators += 1;
                i += 1;
            }
            _ => break,
        }
    }
    let starts_like_phone = matches!(bytes[at], b'0' | b'+');
    (digits >= 9 && digits <= 15 && (separators > 0 || starts_like_phone)).then_some(i)
}

fn redact_phones(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let boundary = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        if boundary && matches!(bytes[i], b'0' | b'+') {
            if let Some(end) = phone_end(bytes, i) {
                out.push_str("[redacted]");
                i = end;
                continue;
            }
        }
        let ch = text[i..].chars().next().expect("a char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

const SECRET_KEYS: [&str; 10] = [
    "accountId",
    "account_id",
    "userId",
    "user_id",
    "token",
    "accessToken",
    "refreshToken",
    "authorization",
    "phone",
    "email",
];

fn redact_assignments(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let mut found = None;
        for key in SECRET_KEYS {
            let Some(candidate) = text.get(i..i + key.len()) else {
                continue;
            };
            if !candidate.eq_ignore_ascii_case(key) {
                continue;
            }
            let boundary = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            if !boundary {
                continue;
            }
            let mut at = i + key.len();
            while at < bytes.len() && matches!(bytes[at], b' ' | b'\t') {
                at += 1;
            }
            if at >= bytes.len() || !matches!(bytes[at], b'=' | b':') {
                continue;
            }
            at += 1;
            while at < bytes.len() && matches!(bytes[at], b' ' | b'\t') {
                at += 1;
            }
            let value_start = at;
            let spaced = key.eq_ignore_ascii_case("authorization")
                || key.eq_ignore_ascii_case("token")
                || key.eq_ignore_ascii_case("accessToken")
                || key.eq_ignore_ascii_case("refreshToken");
            while at < bytes.len() && !matches!(bytes[at], b'\n' | b',' | b';' | b'}' | b']') {
                if !spaced && bytes[at].is_ascii_whitespace() {
                    break;
                }
                at += 1;
            }
            if at > value_start {
                found = Some((value_start, at));
                break;
            }
        }
        if let Some((value_start, end)) = found {
            out.push_str(&text[i..value_start]);
            out.push_str("[redacted]");
            i = end;
            continue;
        }
        let ch = text[i..].chars().next().expect("a char boundary");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

pub(super) fn scrub(text: &str, now: f64) -> String {
    let redacted = redact_assignments(&redact_phones(&redact_uuids(&redact_emails(&redact_secrets(text)))));
    mask(&redacted, now).text
}
