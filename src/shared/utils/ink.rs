const THEME: &str = include_str!("../../theme/app.forma");

fn relative_luminance(hex: &str) -> Option<f64> {
    let hex = hex.strip_prefix('#')?;
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |at: usize| {
        u8::from_str_radix(&hex[at..at + 2], 16).ok().map(|v| {
            let c = f64::from(v) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
    };
    Some(0.2126 * channel(0)? + 0.7152 * channel(2)? + 0.0722 * channel(4)?)
}

pub fn ink_for(background_hex: &str) -> &'static str {
    if relative_luminance(background_hex).is_some_and(|l| l > 0.179) {
        "#000000"
    } else {
        "#FFFFFF"
    }
}

fn opaque_hex(value: &str) -> Option<&str> {
    let value = value.trim();
    (value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit())).then_some(value)
}

fn token_hex(token: &str, dark: bool) -> Option<&'static str> {
    let value = THEME.lines().find_map(|line| {
        let (name, value) = line.trim().split_once('=')?;
        (name.trim() == token).then(|| value.trim())
    })?;
    if let Some(pair) = value.strip_prefix("light-dark(").and_then(|v| v.strip_suffix(')')) {
        let mut parts = pair.split(',').map(str::trim);
        let light = opaque_hex(parts.next()?)?;
        let dark_hex = opaque_hex(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        return Some(if dark { dark_hex } else { light });
    }
    opaque_hex(value.split_whitespace().next()?)
}

pub fn theme_ink(token: &str) -> String {
    let light = token_hex(token, false).unwrap_or_else(|| panic!("{token} is missing from src/theme/app.forma"));
    let dark = token_hex(token, true).unwrap_or_else(|| panic!("{token} is missing from src/theme/app.forma"));
    format!("light-dark({}, {})", ink_for(light), ink_for(dark))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ink_is_pure_black_or_white_by_wcag_contrast() {
        assert_eq!(ink_for("#FEE500"), "#000000");
        assert_eq!(ink_for("#191F28"), "#FFFFFF");
        assert_eq!(ink_for("#3182F6"), "#000000");
    }

    #[test]
    fn theme_fill_colors_resolve_from_app_forma() {
        assert_eq!(token_hex("push.fill", false), Some("#F2F3F5"));
        assert_eq!(token_hex("push.fill", true), Some("#24272C"));
        assert_eq!(token_hex("push.bubbleFill", false), Some("#E1E4E8"));
        assert_eq!(token_hex("push.bubbleFill", true), Some("#383C43"));
        assert_eq!(ink_for(token_hex("push.fill", false).unwrap()), "#000000");
        assert_eq!(ink_for(token_hex("push.bubbleFill", false).unwrap()), "#000000");
        assert_eq!(ink_for(token_hex("push.fill", true).unwrap()), "#FFFFFF");
        assert_eq!(ink_for(token_hex("push.bubbleFill", true).unwrap()), "#FFFFFF");
        assert_eq!(theme_ink("push.fill"), "light-dark(#000000, #FFFFFF)");
        assert_eq!(theme_ink("push.bubbleFill"), "light-dark(#000000, #FFFFFF)");
        assert_eq!(theme_ink("push.bubbleChipFill"), "light-dark(#000000, #FFFFFF)");
        assert_eq!(theme_ink("push.bg"), "light-dark(#000000, #FFFFFF)");
    }

    #[test]
    #[should_panic(expected = "missing from src/theme/app.forma")]
    fn a_missing_theme_token_fails() {
        theme_ink("push.notAToken");
    }
}
