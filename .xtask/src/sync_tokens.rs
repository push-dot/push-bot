use std::path::Path;
use std::process::ExitCode;

use crate::js_literal::{exports, Value};
use crate::upstream::{with_icons, write_or_check, Output, Upstream};

const DESIGN_TOKENS: &str = "packages/design-system/src/tokens.ts";
const FO_MOBILE: &str = "apps/fo-mobile";
const MOBILE_TOKENS: &str = "src/theme/tokens.ts";
const CHAT_CONSTANTS: &str = "src/features/chat/constants.ts";
const MOBILE_CONSTANTS: &str = "src/theme/constants.ts";
const TOKEN_PREFIX: &str = "push.";

type Mode = Vec<(String, String)>;

fn set<V>(entries: &mut Vec<(String, V)>, key: String, value: V) {
    match entries.iter_mut().find(|(k, _)| *k == key) {
        Some(slot) => slot.1 = value,
        None => entries.push((key, value)),
    }
}

fn lookup<'a>(mode: &'a Mode, key: &str) -> Option<&'a str> {
    mode.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

pub fn num(value: f64) -> String {
    if value == 0.0 {
        "0".into()
    } else {
        value.to_string()
    }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn hex_run(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_hexdigit).count()
}

fn color_len_at(text: &str) -> Option<usize> {
    if let Some(rest) = text.strip_prefix('#') {
        let n = hex_run(rest).min(8);
        return (n >= 3).then_some(1 + n);
    }
    let after = text
        .strip_prefix("rgba(")
        .map(|r| (r, 5))
        .or_else(|| text.strip_prefix("rgb(").map(|r| (r, 4)))?;
    let inner = after.0.find(|c| c == '(' || c == ')')?;
    (after.0.as_bytes()[inner] == b')').then_some(after.1 + inner + 1)
}

pub fn is_color(value: Option<&str>) -> bool {
    value.is_some_and(|v| color_len_at(v) == Some(v.len()))
}

fn color_in(text: &str) -> Option<&str> {
    text.char_indices()
        .find_map(|(i, _)| color_len_at(&text[i..]).map(|n| &text[i..i + n]))
}

pub fn token_line(name: &str, light: &str, dark: &str) -> String {
    if light == dark {
        format!("  {name} = {light}  scheme=fixed")
    } else {
        format!("  {name} = light-dark({light}, {dark})")
    }
}

fn split_layers(shadow: &str) -> Vec<String> {
    let mut layers = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    for c in shadow.chars() {
        if c == '(' {
            depth += 1;
        }
        if c == ')' {
            depth -= 1;
        }
        if c == ',' && depth == 0 {
            layers.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(c);
        }
    }
    layers.push(current.trim().to_string());
    layers
}

#[derive(Clone)]
struct Layer {
    color: String,
    geometry: String,
}

fn layer_parts(layer: &str) -> Layer {
    let color = color_in(layer).unwrap_or("").to_string();
    let without = if color.is_empty() {
        layer.to_string()
    } else {
        layer.replacen(&color, "", 1)
    };
    Layer {
        geometry: without.split_whitespace().collect::<Vec<_>>().join(" "),
        color,
    }
}

fn fixed_shadow(name: &str, shadow: &str) -> String {
    let layers: Vec<String> = split_layers(shadow)
        .iter()
        .map(|l| layer_parts(l))
        .map(|Layer { color, geometry }| format!("{geometry} {color}"))
        .collect();
    format!("  {name}: box-shadow = {}", layers.join(", "))
}

fn padded(layers: &[Layer], to: &[Layer]) -> Vec<Layer> {
    let mut out = layers.to_vec();
    out.extend(to.iter().skip(layers.len()).map(|l| Layer {
        geometry: l.geometry.clone(),
        color: "transparent".into(),
    }));
    out
}

fn shape(layers: &[Layer]) -> String {
    layers
        .iter()
        .map(|l| l.geometry.as_str())
        .collect::<Vec<_>>()
        .join("|")
}

pub fn shadow_lines(name: &str, light: &str, dark: &str) -> Vec<String> {
    let light_layers: Vec<Layer> = split_layers(light).iter().map(|l| layer_parts(l)).collect();
    let dark_layers: Vec<Layer> = split_layers(dark).iter().map(|l| layer_parts(l)).collect();
    let light_layers = padded(&light_layers, &dark_layers);
    let dark_layers = padded(&dark_layers, &light_layers);
    if shape(&light_layers) != shape(&dark_layers) {
        return vec![
            fixed_shadow(&format!("{name}Light"), light),
            fixed_shadow(&format!("{name}Dark"), dark),
        ];
    }
    let mut colors = Vec::new();
    let mut layers = Vec::new();
    for (i, Layer { color, geometry }) in light_layers.iter().enumerate() {
        let dark_color = dark_layers
            .get(i)
            .map_or(color.as_str(), |l| l.color.as_str());
        if color == dark_color {
            layers.push(format!("{geometry} {color}"));
        } else {
            colors.push(token_line(&format!("{name}.c{i}"), color, dark_color));
            layers.push(format!("{geometry} {name}.c{i}"));
        }
    }
    colors.push(format!("  {name}: box-shadow = {}", layers.join(", ")));
    colors
}

struct Scan<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Scan<'a> {
    fn lit(&mut self, token: &str) -> bool {
        let ok = self.text[self.at..].starts_with(token);
        if ok {
            self.at += token.len();
        }
        ok
    }
    fn word(&mut self) -> Option<&'a str> {
        let rest = &self.text[self.at..];
        let n = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
        (n > 0).then(|| {
            self.at += n;
            &rest[..n]
        })
    }
    fn quoted(&mut self) -> Option<&'a str> {
        let rest = &self.text[self.at..];
        let n = rest.find('\'').unwrap_or(rest.len());
        (n > 0 && n < rest.len()).then(|| {
            self.at += n;
            &rest[..n]
        })
    }
}

fn each_export<T>(source: &str, mut try_at: impl FnMut(&mut Scan) -> Option<T>) -> Vec<T> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = source[from..].find("export const ") {
        let start = from + found;
        let mut scan = Scan {
            text: source,
            at: start + "export const ".len(),
        };
        match try_at(&mut scan) {
            Some(item) => {
                out.push(item);
                from = scan.at.max(start + 1);
            }
            None => from = start + 1,
        }
    }
    out
}

pub fn mobile_pairs(source: &str, dark: &Mode) -> Vec<(String, (String, String))> {
    let mut pairs: Vec<(String, (String, String))> = Vec::new();
    let found = each_export(source, |s| {
        let name = s.word()?;
        s.lit(" = { light: '").then_some(())?;
        let light = s.quoted()?;
        s.lit("', dark: ").then_some(())?;
        let resolved = if s.lit("'") {
            let value = s.quoted()?;
            s.lit("'").then_some(())?;
            Some(value.to_string())
        } else {
            s.lit("palette.dark.").then_some(())?;
            lookup(dark, s.word()?).map(String::from)
        };
        s.lit(" } as const").then_some(())?;
        Some((name.to_string(), light.to_string(), resolved))
    });
    for (name, light, resolved) in found {
        if let Some(resolved) = resolved.filter(|r| !r.is_empty()) {
            set(&mut pairs, name, (light, resolved));
        }
    }
    pairs
}

pub fn mobile_strings(source: &str) -> Mode {
    let mut out = Mode::new();
    for (name, value) in each_export(source, |s| {
        let name = s.word()?;
        s.lit(" = '").then_some(())?;
        let value = s.quoted()?;
        s.lit("'").then_some(())?;
        Some((name.to_string(), value.to_string()))
    }) {
        set(&mut out, name, value);
    }
    out
}

fn has_light_key(body: &str) -> bool {
    body.match_indices("light:")
        .any(|(i, _)| body[..i].chars().next_back().is_none_or(|c| !is_word(c)))
}

fn string_fields(body: &str) -> Mode {
    let mut out = Mode::new();
    let mut at = 0;
    while at < body.len() {
        let mut scan = Scan { text: body, at };
        let field = (|| {
            let key = scan.word()?;
            scan.lit(": '").then_some(())?;
            let value = scan.quoted()?;
            scan.lit("'").then_some(())?;
            Some((key.to_string(), value.to_string()))
        })();
        match field {
            Some((key, value)) => {
                set(&mut out, key, value);
                at = scan.at;
            }
            None => at += body[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    out
}

pub fn mobile_groups(source: &str) -> Vec<(String, Mode)> {
    let mut out: Vec<(String, Mode)> = Vec::new();
    for (name, body) in each_export(source, |s| {
        let name = s.word()?;
        s.lit(" = {").then_some(())?;
        let rest = &s.text[s.at..];
        let n = rest
            .find(['{', '}'])
            .filter(|n| rest.as_bytes()[*n] == b'}')?;
        let body = &rest[..n];
        s.at += n;
        s.lit("} as const").then_some(())?;
        Some((name.to_string(), body.to_string()))
    }) {
        if !has_light_key(&body) {
            set(&mut out, name, string_fields(&body));
        }
    }
    out
}

fn object_at<'a>(text: &'a str, open: usize) -> Option<&'a str> {
    let mut depth = 1;
    for (i, c) in text[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[open..open + i]);
                }
            }
            _ => {}
        }
    }
    None
}

fn export_object<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let at = source.find(&format!("export const {name}"))? + name.len() + "export const ".len();
    let open = at + source[at..].find("= {")? + "= {".len();
    object_at(source, open)
}

fn sub_object<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key}: {{");
    let start = body.find(&needle)? + needle.len();
    object_at(body, start)
}

fn number_consts(source: &str) -> Mode {
    let mut out = Mode::new();
    for (name, value) in each_export(source, |s| {
        let name = s.word()?;
        s.lit(" = ").then_some(())?;
        let rest = &s.text[s.at..];
        let n = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.'))
            .unwrap_or(rest.len());
        (n > 0).then(|| {
            s.at += n;
            (name.to_string(), rest[..n].to_string())
        })
    }) {
        set(&mut out, name, value);
    }
    out
}

fn flat_fields(body: &str) -> Mode {
    let mut out = Mode::new();
    let mut at = 0;
    while at < body.len() {
        let mut scan = Scan { text: body, at };
        let field = (|| {
            let key = scan.word()?;
            scan.lit(":").then_some(())?;
            let rest = &scan.text[scan.at..];
            let n = rest.find([',', '}']).unwrap_or(rest.len());
            let value = rest[..n].trim();
            if value.is_empty() {
                return None;
            }
            scan.at += n;
            Some((key.to_string(), value.to_string()))
        })();
        match field {
            Some((key, value)) => {
                set(&mut out, key, value);
                at = scan.at;
            }
            None => at += body[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    out
}

fn field_number(fields: &Mode, key: &str, consts: &Mode) -> Option<f64> {
    let value = lookup(fields, key)?;
    value
        .parse()
        .ok()
        .or_else(|| lookup(consts, value)?.parse().ok())
}

fn xl_style(name: &str, size: f64, line: f64, tracking: f64) -> String {
    format!(
        "style {name}\n  font-size={} line-height={} font-weight=400 letter-spacing={}\n",
        rem_of_points(size),
        rem_of_points(line),
        num(tracking)
    )
}

pub fn chat_xl_styles(source: &str) -> Vec<String> {
    let consts = number_consts(source);
    let specs = [
        ("chatBotXl", "XL_LINE", "fontSize", "lineHeight"),
        (
            "chatUserXl",
            "USER_LAYOUT",
            "textXlFontSize",
            "textXlLineHeight",
        ),
    ];
    specs
        .into_iter()
        .filter_map(|(name, export, size_key, line_key)| {
            let fields = flat_fields(export_object(source, export)?);
            let size = field_number(&fields, size_key, &consts)?;
            let line = field_number(&fields, line_key, &consts)?;
            let tracking = field_number(&fields, "letterSpacing", &consts).unwrap_or(-0.315);
            Some(xl_style(name, size, line, tracking))
        })
        .collect()
}

pub fn push_palette(constants: &str) -> Vec<String> {
    let Some(palette) = export_object(constants, "PUSH_BOT_PALETTE") else {
        return vec![];
    };
    let light = sub_object(palette, "light")
        .map(string_fields)
        .unwrap_or_default();
    let dark = sub_object(palette, "dark")
        .map(string_fields)
        .unwrap_or_default();
    let face = export_object(constants, "MASCOT_FACE")
        .map(string_fields)
        .unwrap_or_default();
    let mut lines = Vec::new();
    for (field, name) in [
        ("body", "botBody"),
        ("foldDark", "botFoldDark"),
        ("foldLight", "botFoldLight"),
    ] {
        if let (Some(l), Some(d)) = (lookup(&light, field), lookup(&dark, field)) {
            lines.push(token_line(&format!("{TOKEN_PREFIX}{name}"), l, d));
        }
    }
    for (field, name) in [("eye", "mascotFace"), ("pupil", "mascotPupil")] {
        if let Some(v) = lookup(&face, field) {
            lines.push(token_line(&format!("{TOKEN_PREFIX}{name}"), v, v));
        }
    }
    lines
}

fn camel(snake: &str) -> String {
    let lower = snake.to_lowercase();
    let mut out = String::new();
    let mut chars = lower.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('_', Some(n)) if is_word(*n) => {
                out.extend(n.to_uppercase());
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}

pub fn chat_shadows(source: &str, light: &Mode, dark: &Mode) -> Vec<String> {
    let found = each_export(source, |s| {
        let word = s.word()?;
        let name = word.strip_suffix("_SHADOW").filter(|n| !n.is_empty())?;
        s.lit(" = (").then_some(())?;
        let param = s.word()?;
        s.lit(": string) => `").then_some(())?;
        let rest = &s.text[s.at..];
        let n = rest.find('`')?;
        s.at += n + 1;
        Some((name.to_string(), param.to_string(), rest[..n].to_string()))
    });
    found
        .into_iter()
        .flat_map(|(name, param, body)| {
            let (l, d) = (lookup(light, &param), lookup(dark, &param));
            if !is_color(l) || !is_color(d) {
                return vec![];
            }
            let fill = |color: &str| body.replace(&format!("${{{param}}}"), color);
            shadow_lines(
                &format!("{TOKEN_PREFIX}shadow.{}", camel(&name)),
                &fill(l.unwrap_or("")),
                &fill(d.unwrap_or("")),
            )
        })
        .collect()
}

pub struct Tokens {
    pub light: Mode,
    pub dark: Mode,
    pub typography: Vec<(String, (f64, f64, f64, f64))>,
    pub large_text: Vec<(String, (f64, f64))>,
    pub spacing: Vec<(String, f64)>,
    pub radius: Vec<(String, f64)>,
    pub shadows_light: Mode,
    pub shadows_dark: Mode,
    pub groups: Vec<(String, Mode)>,
}

fn strings_of(value: Option<&Value>) -> Mode {
    value
        .map(|v| {
            v.entries()
                .iter()
                .filter_map(|(k, v)| v.str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

fn numbers_of(value: Option<&Value>) -> Vec<(String, f64)> {
    value
        .map(|v| {
            v.entries()
                .iter()
                .filter_map(|(k, v)| v.num().map(|n| (k.clone(), n)))
                .collect()
        })
        .unwrap_or_default()
}

pub fn load_tokens(source: &str) -> Result<Tokens, String> {
    let all = exports(source)?;
    let get = |name: &str| all.iter().rev().find(|(n, _)| n == name).map(|(_, v)| v);
    let field = |v: &Value, key: &str| {
        v.get(key)
            .and_then(Value::num)
            .ok_or_else(|| format!("typography entry has no {key}"))
    };
    let mut typography = Vec::new();
    for (name, t) in get("typography").map_or(&[][..], Value::entries) {
        typography.push((
            name.clone(),
            (
                field(t, "fontSize")?,
                field(t, "lineHeight")?,
                field(t, "fontWeight")?,
                field(t, "letterSpacing")?,
            ),
        ));
    }
    let mut large_text = Vec::new();
    for (name, t) in get("largeText").map_or(&[][..], Value::entries) {
        large_text.push((
            name.clone(),
            (field(t, "fontSize")?, field(t, "lineHeight")?),
        ));
    }
    let colors = get("colors").ok_or("tokens.ts has no colors")?;
    let shadows = get("shadows");
    Ok(Tokens {
        light: strings_of(colors.get("light")),
        dark: strings_of(colors.get("dark")),
        typography,
        large_text,
        spacing: numbers_of(get("spacing")),
        radius: numbers_of(get("radius")),
        shadows_light: strings_of(shadows.and_then(|s| s.get("light"))),
        shadows_dark: strings_of(shadows.and_then(|s| s.get("dark"))),
        groups: ["tile", "glow", "photo", "toast"]
            .iter()
            .map(|g| (g.to_string(), strings_of(get(g))))
            .collect(),
    })
}

fn upper_first(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

pub fn forma_body(tokens: &Tokens, mobile: &str, chat: &str, constants: &str) -> String {
    let (light, dark) = (&tokens.light, &tokens.dark);
    let named = |name: &str| format!("{TOKEN_PREFIX}{name}");
    let colors = light
        .iter()
        .filter(|(n, l)| is_color(Some(l)) && is_color(lookup(dark, n)))
        .map(|(n, l)| token_line(&named(n), l, lookup(dark, n).unwrap_or("")));
    let color_shadows = light
        .iter()
        .filter(|(n, l)| !is_color(Some(l)) && !is_color(lookup(dark, n)))
        .flat_map(|(n, l)| {
            shadow_lines(
                &named(&format!("shadow.{}", n.strip_suffix("Shadow").unwrap_or(n))),
                l,
                lookup(dark, n).unwrap_or("undefined"),
            )
        });
    let pairs = mobile_pairs(mobile, dark)
        .into_iter()
        .filter(|(_, (l, d))| is_color(Some(l)) && is_color(Some(d)))
        .map(|(n, (l, d))| token_line(&named(&n), &l, &d))
        .collect::<Vec<_>>();
    let singles = mobile_strings(mobile)
        .into_iter()
        .filter(|(_, v)| is_color(Some(v)))
        .map(|(n, v)| token_line(&named(&n), &v, &v))
        .collect::<Vec<_>>();
    let groups = tokens
        .groups
        .iter()
        .flat_map(|(g, m)| {
            m.iter()
                .map(move |(n, v)| token_line(&named(&format!("{g}.{n}")), v, v))
        })
        .collect::<Vec<_>>();
    let spacing = tokens
        .spacing
        .iter()
        .map(|(step, px)| format!("  {}: length = {}px", named(&format!("sp{step}")), num(*px)))
        .collect::<Vec<_>>();
    let shadows = tokens
        .shadows_light
        .iter()
        .flat_map(|(n, l)| {
            shadow_lines(
                &named(&format!("shadow.{n}")),
                l,
                lookup(&tokens.shadows_dark, n).unwrap_or(l),
            )
        })
        .collect::<Vec<_>>();
    let mobile_shadows = mobile_groups(mobile)
        .into_iter()
        .filter(|(g, _)| g.to_lowercase().contains("shadow"))
        .flat_map(|(g, values)| {
            let stem = if g.to_lowercase().ends_with("shadow") {
                g[..g.len() - "shadow".len()].to_string()
            } else {
                g.clone()
            };
            values
                .into_iter()
                .flat_map(move |(n, v)| {
                    shadow_lines(&named(&format!("shadow.{stem}{}", upper_first(&n))), &v, &v)
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let mut lines = vec![
        "forma push".to_string(),
        String::new(),
        "theme".to_string(),
        token_line(
            "AccentColor",
            lookup(light, "ac").unwrap_or("undefined"),
            lookup(dark, "ac").unwrap_or("undefined"),
        ),
    ];
    lines.extend(colors);
    lines.extend(pairs);
    lines.extend(singles);
    lines.extend(push_palette(constants));
    lines.extend(groups);
    lines.extend(spacing);
    lines.extend(shadows);
    lines.extend(color_shadows);
    lines.extend(mobile_shadows);
    lines.extend(chat_shadows(chat, light, dark));
    lines.push(String::new());
    lines.join("\n")
}

fn round(value: f64) -> f64 {
    ((value * 100.0) + 0.5).floor() / 100.0
}

pub fn tracking(font_size: f64, em: f64) -> f64 {
    round(
        font_size * em
            - if font_size < 16.0 {
                0.0015 * (16.0 - font_size) * font_size
            } else {
                0.0
            },
    )
}

fn rem_of_points(value: f64) -> String {
    let v = (value / 16.0 * 100_000.0).round() / 100_000.0;
    format!("\"{}rem\"", num(v))
}

fn type_style(name: &str, font_size: f64, line_height: f64, weight: f64, em: f64) -> String {
    format!(
        "style {name}\n  font-size={} line-height={} font-weight={} letter-spacing={}\n",
        rem_of_points(font_size),
        rem_of_points(line_height),
        num(weight),
        num(tracking(font_size, em))
    )
}

pub fn styles_body(tokens: &Tokens, chat: &str) -> String {
    let mut parts: Vec<String> = tokens
        .typography
        .iter()
        .map(|(n, (fs, lh, w, em))| type_style(n, *fs, *lh, *w, *em))
        .collect();
    parts.extend(chat_xl_styles(chat));
    for (name, (fs, lh)) in &tokens.large_text {
        if let Some((_, (_, _, w, em))) = tokens.typography.iter().find(|(n, _)| n == name) {
            parts.push(type_style(&format!("{name}Large"), *fs, *lh, *w, *em));
        }
    }
    parts.extend(tokens.radius.iter().map(|(n, v)| {
        format!(
            "style radius{}\n  border-radius={}\n",
            upper_first(n),
            num(*v)
        )
    }));
    parts.join("\n")
}

pub fn run(root: &Path, write: bool) -> Result<ExitCode, String> {
    let up = Upstream::from_env(root);
    let commit = up.commit()?;
    let tokens = load_tokens(&up.show(DESIGN_TOKENS)?)?;
    let mobile = up.show_submodule(FO_MOBILE, MOBILE_TOKENS)?;
    let chat = up.show_submodule(FO_MOBILE, CHAT_CONSTANTS)?;
    let constants = up.show_submodule(FO_MOBILE, MOBILE_CONSTANTS)?;
    let note = |file: &str| {
        format!("// Generated from push-fe {file} at {commit} by xtask sync tokens.\n// Do not edit. Run `bun run xtask sync tokens --write` to generate again.\n")
    };
    let outputs = [
        Output {
            target: root.join("src/theme/app.forma"),
            header: note(&format!(
                "{DESIGN_TOKENS} and fo-mobile {MOBILE_TOKENS}, {CHAT_CONSTANTS} ({})",
                up.submodule_commit(FO_MOBILE)?
            )),
            body: with_icons(root, forma_body(&tokens, &mobile, &chat, &constants)),
        },
        Output {
            target: root.join("src/theme/tokens.contract"),
            header: note(DESIGN_TOKENS),
            body: styles_body(&tokens, &chat),
        },
    ];
    Ok(write_or_check(&outputs, write, &up.reference))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_and_dark_pair_is_a_theme_token_and_equal_colors_are_fixed() {
        assert_eq!(
            token_line("push.a", "#fff", "#000"),
            "  push.a = light-dark(#fff, #000)"
        );
        assert_eq!(
            token_line("push.a", "#fff", "#fff"),
            "  push.a = #fff  scheme=fixed"
        );
    }

    #[test]
    fn colors_are_hex_of_three_to_eight_digits_or_rgb_calls() {
        for ok in [
            "#fff",
            "#FFFFFF",
            "#12345678",
            "rgba(0,0,0,.4)",
            "rgb(1, 2, 3)",
        ] {
            assert!(is_color(Some(ok)), "{ok}");
        }
        for bad in [
            "#ff",
            "#123456789",
            "rgba(0,(1))",
            "0 8px 28px rgba(0,0,0,.1)",
            "red",
            "",
        ] {
            assert!(!is_color(Some(bad)), "{bad}");
        }
    }

    #[test]
    fn layers_with_one_geometry_share_a_color_token_per_layer_that_differs() {
        let got = shadow_lines(
            "push.shadow.pop",
            "0 8px 28px rgba(22,25,29,.10)",
            "0 8px 28px rgba(0,0,0,.5)",
        );
        assert_eq!(
            got,
            [
                "  push.shadow.pop.c0 = light-dark(rgba(22,25,29,.10), rgba(0,0,0,.5))",
                "  push.shadow.pop: box-shadow = 0 8px 28px push.shadow.pop.c0"
            ]
        );
    }

    #[test]
    fn small_text_is_tightened_below_sixteen_px() {
        assert_eq!(tracking(16.0, -0.02), -0.32);
        assert_eq!(tracking(12.0, -0.02), -0.31);
    }

    #[test]
    fn chat_xl_styles_come_from_the_shared_line_and_user_layout() {
        let chat = r#"
export const XL_CHAT_TRACKING = -0.315
export const XL_LINE = { fontSize: 21, lineHeight: 31, letterSpacing: XL_CHAT_TRACKING } as const
export const USER_LAYOUT = { textLineHeight: 23, textXlFontSize: 21, textXlLineHeight: 30 } as const
"#;
        assert_eq!(
            chat_xl_styles(chat),
            [
                "style chatBotXl\n  font-size=\"1.3125rem\" line-height=\"1.9375rem\" font-weight=400 letter-spacing=-0.315\n",
                "style chatUserXl\n  font-size=\"1.3125rem\" line-height=\"1.875rem\" font-weight=400 letter-spacing=-0.315\n"
            ]
        );
    }

    #[test]
    fn the_push_bot_palette_and_face_become_theme_tokens() {
        let constants = r#"
export const MASCOT_PALETTES: Record<string, string> = {}
export const PUSH_BOT_PALETTE: Record<'light' | 'dark', MascotPalette> = {
  light: { body: '#16191D', foldDark: '#D9DDE2', foldLight: '#4B525C' },
  dark: { body: '#FFFFFF', foldDark: '#33373E', foldLight: '#C2C7CE' },
}
export const MASCOT_FACE = { eye: '#5B4CF0', pupil: '#FFFFFF', mouth: '#5B4CF0' } as const
"#;
        assert_eq!(
            push_palette(constants),
            [
                "  push.botBody = light-dark(#16191D, #FFFFFF)",
                "  push.botFoldDark = light-dark(#D9DDE2, #33373E)",
                "  push.botFoldLight = light-dark(#4B525C, #C2C7CE)",
                "  push.mascotFace = #5B4CF0  scheme=fixed",
                "  push.mascotPupil = #FFFFFF  scheme=fixed"
            ]
        );
    }
}
