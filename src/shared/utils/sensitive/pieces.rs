use super::mask;

#[derive(Debug, Clone, PartialEq)]
pub struct TextPiece {
    pub index: usize,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn same_line(a: &TextPiece, b: &TextPiece) -> bool {
    let middle = a.y + a.height / 2.0;
    let other = b.y + b.height / 2.0;
    (middle - other).abs() <= 0.5 * a.height.max(b.height)
}

fn has_digit(piece: &TextPiece) -> bool {
    piece.text.chars().any(|ch| ch.is_ascii_digit())
}

fn is_separator(piece: &TextPiece) -> bool {
    let text = piece.text.trim();
    !text.is_empty()
        && text
            .chars()
            .all(|ch| matches!(ch, '-' | '.' | '\u{2010}' | '\u{2011}' | '\u{2013}' | ' ' | '\t' | '\u{00A0}'))
}

pub fn pieces_with_numbers(pieces: &[TextPiece], now_ms: f64) -> Vec<usize> {
    let mut lines: Vec<Vec<&TextPiece>> = Vec::new();
    for piece in pieces {
        if let Some(line) = lines.iter_mut().find(|line| line.iter().any(|other| same_line(other, piece))) {
            line.push(piece);
        } else {
            lines.push(vec![piece]);
        }
    }
    lines.sort_by(|a, b| b[0].y.partial_cmp(&a[0].y).unwrap_or(std::cmp::Ordering::Equal));
    let mut found = Vec::new();
    for line in &mut lines {
        line.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        for start in 0..line.len() {
            for len in 1..=3 {
                let Some(window) = line.get(start..start + len) else {
                    continue;
                };
                let joined = window
                    .iter()
                    .map(|piece| piece.text.trim())
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                if !mask(&joined, now_ms).found() {
                    continue;
                }
                for piece in window {
                    if (has_digit(piece) || is_separator(piece)) && !found.contains(&piece.index) {
                        found.push(piece.index);
                    }
                }
            }
        }
    }
    found.sort_unstable();
    found
}
