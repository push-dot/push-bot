#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Str(String),
    Num(f64),
    Obj(Vec<(String, Value)>),
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn entries(&self) -> &[(String, Value)] {
        match self {
            Value::Obj(entries) => entries,
            _ => &[],
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            _ => None,
        }
    }
}

fn hex_value(digits: &str) -> Option<u32> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

fn hex(chars: &mut std::str::CharIndices, n: usize) -> Result<char, String> {
    let digits: String = (0..n)
        .filter_map(|_| chars.next().map(|(_, c)| c))
        .collect();
    hex_value(&digits)
        .filter(|_| digits.len() == n)
        .and_then(char::from_u32)
        .ok_or_else(|| format!("bad escape \\x{digits}"))
}

fn unicode(chars: &mut std::str::CharIndices) -> Result<u32, String> {
    if chars.as_str().starts_with('{') {
        chars.next();
        let digits: String = chars
            .by_ref()
            .map(|(_, c)| c)
            .take_while(|c| *c != '}')
            .collect();
        return hex_value(&digits).ok_or_else(|| format!("bad escape \\u{{{digits}}}"));
    }
    let digits: String = (0..4)
        .filter_map(|_| chars.next().map(|(_, c)| c))
        .collect();
    hex_value(&digits)
        .filter(|_| digits.len() == 4)
        .ok_or_else(|| format!("bad escape \\u{digits}"))
}

struct Cursor<'a> {
    text: &'a str,
    at: usize,
}

fn is_index(key: &str) -> bool {
    key == "0"
        || (!key.is_empty()
            && !key.starts_with('0')
            && key.bytes().all(|b| b.is_ascii_digit())
            && key.len() < 10)
}

fn ordered(entries: Vec<(String, Value)>) -> Vec<(String, Value)> {
    let mut merged: Vec<(String, Value)> = Vec::new();
    for (key, value) in entries {
        match merged.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => merged.push((key, value)),
        }
    }
    let (mut indexed, rest): (Vec<_>, Vec<_>) = merged.into_iter().partition(|(k, _)| is_index(k));
    indexed.sort_by_key(|(k, _)| k.parse::<u64>().unwrap_or(0));
    indexed.into_iter().chain(rest).collect()
}

impl Cursor<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn skip(&mut self) {
        loop {
            let rest = self.rest();
            let trimmed = rest.trim_start();
            self.at += rest.len() - trimmed.len();
            let rest = self.rest();
            if rest.starts_with("//") {
                self.at += rest.find('\n').unwrap_or(rest.len());
            } else if rest.starts_with("/*") {
                self.at += rest.find("*/").map_or(rest.len(), |i| i + 2);
            } else {
                return;
            }
        }
    }

    fn eat(&mut self, token: char) -> bool {
        self.skip();
        if self.rest().starts_with(token) {
            self.at += token.len_utf8();
            true
        } else {
            false
        }
    }

    fn string(&mut self) -> Result<String, String> {
        let quote = self.rest().chars().next().ok_or("unterminated string")?;
        self.at += 1;
        let mut out = String::new();
        let mut chars = self.rest().char_indices();
        while let Some((i, c)) = chars.next() {
            if c == quote {
                self.at += i + 1;
                return Ok(out);
            }
            if c == '\\' {
                let (_, next) = chars.next().ok_or("unterminated string")?;
                match next {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'v' => out.push('\u{b}'),
                    '0' if !chars.as_str().starts_with(|d: char| d.is_ascii_digit()) => {
                        out.push('\0')
                    }
                    '8' | '9' => out.push(next),
                    '0'..='7' => return Err("an octal escape in a string".into()),
                    'x' => out.push(hex(&mut chars, 2)?),
                    'u' => {
                        let mut unit = unicode(&mut chars)?;
                        if (0xD800..0xDC00).contains(&unit) && chars.as_str().starts_with("\\u") {
                            chars.next();
                            chars.next();
                            let low = unicode(&mut chars)?;
                            if !(0xDC00..0xE000).contains(&low) {
                                return Err("a high surrogate without a low one".into());
                            }
                            unit = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
                        }
                        out.push(char::from_u32(unit).ok_or("a lone surrogate in a string")?);
                    }
                    '\r' => {
                        if chars.as_str().starts_with('\n') {
                            chars.next();
                        }
                    }
                    '\n' | '\u{2028}' | '\u{2029}' => {}
                    other => out.push(other),
                }
            } else if c == '\n' || c == '\r' {
                return Err("a line break inside a string".into());
            } else {
                out.push(c);
            }
        }
        Err("unterminated string".into())
    }

    fn word(&mut self) -> String {
        let rest = self.rest();
        let len = rest
            .find(|c: char| {
                !(c.is_alphanumeric() || c == '_' || c == '$' || c == '.' || c == '-' || c == '+')
            })
            .unwrap_or(rest.len());
        let word = rest[..len].to_string();
        self.at += len;
        word
    }

    fn value(&mut self) -> Result<Value, String> {
        self.skip();
        match self.rest().chars().next() {
            Some('{') => {
                self.at += 1;
                let mut entries = Vec::new();
                loop {
                    if self.eat('}') {
                        return Ok(Value::Obj(ordered(entries)));
                    }
                    self.skip();
                    let key = if matches!(self.rest().chars().next(), Some('\'' | '"')) {
                        self.string()?
                    } else {
                        self.word()
                    };
                    if key.is_empty() || !self.eat(':') {
                        return Err(format!(
                            "expected a key and ':' near {:?}",
                            &self.rest()[..self.rest().len().min(30)]
                        ));
                    }
                    entries.push((key, self.value()?));
                    if !self.eat(',') && !self.rest().trim_start().starts_with('}') {
                        return Err("expected ',' or '}'".into());
                    }
                }
            }
            Some('\'' | '"') => Ok(Value::Str(self.string()?)),
            _ => {
                let word = self.word();
                word.parse::<f64>()
                    .map(Value::Num)
                    .map_err(|_| format!("not a literal: {word:?}"))
            }
        }
    }
}

pub fn exports(source: &str) -> Result<Vec<(String, Value)>, String> {
    let mut out = Vec::new();
    let mut cursor = Cursor {
        text: source.strip_prefix('\u{feff}').unwrap_or(source),
        at: 0,
    };
    loop {
        cursor.skip();
        if cursor.rest().is_empty() {
            return Ok(out);
        }
        let rest = cursor.rest();
        let Some(after) = rest.strip_prefix("export const ") else {
            return Err(format!(
                "expected `export const` near {:?}",
                &rest[..rest.len().min(30)]
            ));
        };
        cursor.at += rest.len() - after.len();
        let name = cursor.word();
        if !cursor.eat('=') {
            return Err(format!("expected '=' after {name}"));
        }
        let value = cursor.value()?;
        cursor.skip();
        if cursor.rest().starts_with("as const") {
            cursor.at += "as const".len();
        }
        cursor.skip();
        if cursor.rest().starts_with(';') {
            cursor.at += 1;
        }
        out.push((name, value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_keys_come_first_in_ascending_order_like_object_keys() {
        let got = exports("export const spacing = { b: 1, 2: 8, 1: 4, a: 3 } as const\n").unwrap();
        let keys: Vec<&str> = got[0].1.entries().iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["1", "2", "b", "a"]);
    }

    #[test]
    fn strings_numbers_nested_objects_comments_and_trailing_commas_read() {
        let src = "// c\nexport const a = {\n  x: 'p q',\n  /* k */ y: { z: -0.03, w: 12.5, }, // end\n  s:\n    '0 6px 24px',\n} as const;\nexport const b = { 'q': \"r\" }\n";
        let got = exports(src).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(
            got[0].1.get("y").unwrap().get("z").unwrap().num(),
            Some(-0.03)
        );
        assert_eq!(got[0].1.get("s").unwrap().str(), Some("0 6px 24px"));
        assert_eq!(got[1].1.get("q").unwrap().str(), Some("r"));
    }

    #[test]
    fn escapes_and_a_leading_bom_read_as_javascript_reads_them() {
        let src = "\u{feff}export const a = { f: '\\u0046\\x41\\u{1F600}\\uD83D\\uDE00\\0\\b' }\n";
        let got = exports(src).unwrap();
        assert_eq!(got[0].1.get("f").unwrap().str(), Some("FA😀😀\0\u{8}"));
        assert!(exports("export const a = { f: '\\uD83D' }").is_err());
        for bad in [
            "'\\uD83D\\u0041'",
            "'\\u+041'",
            "'\\x+4'",
            "'\\u{+41}'",
            "'\\1'",
            "'\\07'",
            "'a\nb'",
            "'\\uDC00'",
        ] {
            assert!(
                exports(&format!("export const a = {{ f: {bad} }}")).is_err(),
                "{bad}"
            );
        }
        let continued = exports("export const a = { f: 'x\\\r\ny\\\nz' }").unwrap();
        assert_eq!(continued[0].1.get("f").unwrap().str(), Some("xyz"));
    }

    #[test]
    fn a_shape_it_does_not_read_is_an_error_not_a_guess() {
        assert!(exports("export const a = foo()\n").is_err());
        assert!(exports("const a = 1\n").is_err());
    }
}
