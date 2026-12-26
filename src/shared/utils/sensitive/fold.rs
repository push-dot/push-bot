#[derive(Clone, Copy)]
pub struct Ch {
    pub c: char,
    pub raw: char,
    pub at: usize,
    pub len: usize,
    pub stars: usize,
}

pub const BARRIER: char = '\u{1}';

const SIGNS: [char; 17] = [
    '\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}', '\u{2014}', '\u{2015}', '\u{2212}', '\u{30FC}', '\u{FF0D}', '\u{FE58}', '\u{FE63}', '.', '\u{00B7}', '/',
    '~', '_', '\u{FF0E}',
];

pub fn folded(c: char) -> Option<char> {
    let code = u32::from(c);
    let digit = |from: u32| char::from_digit((code - from) % 10, 10);
    match code {
        0x200B..=0x200D | 0x2060 | 0xFEFF | 0x00AD | 0x0D => None,
        0xFF10..=0xFF19 => digit(0xFF10),
        0x1D7CE..=0x1D7FF => digit(0x1D7CE),
        0x0660..=0x0669 => digit(0x0660),
        0x06F0..=0x06F9 => digit(0x06F0),
        0xFF21..=0xFF3A => char::from_u32(code - 0xFF21 + u32::from('A')),
        0xFF41..=0xFF5A => char::from_u32(code - 0xFF41 + u32::from('a')),
        0xFF0F => Some('-'),
        0x0A => Some('\n'),
        _ if SIGNS.contains(&c) => Some('-'),
        _ if c.is_whitespace() => Some(' '),
        _ => Some(c),
    }
}

pub fn push(out: &mut Vec<Ch>, c: char, at: usize, len: usize, stars: usize) {
    if let Some(folded) = folded(c) {
        out.push(Ch {
            c: folded,
            raw: c,
            at,
            len,
            stars,
        });
    }
}

fn parting(raw: char) -> Option<char> {
    match raw {
        '.' | '\u{00B7}' | '\u{FF0E}' => Some('.'),
        '/' | '\u{FF0F}' => Some('/'),
        '~' => Some('~'),
        '_' => Some('_'),
        _ => None,
    }
}

fn dashed<'a>(mut side: impl Iterator<Item = &'a Ch>) -> bool {
    let digit = |ch: &Ch| ch.c.is_ascii_digit();
    let gap = side.by_ref().find(|ch| !digit(ch));
    gap.is_some_and(|ch| matches!(ch.c, ' ' | '-')) && side.next().is_some_and(digit)
}

pub fn parted(chars: &[Ch]) -> Option<Vec<Ch>> {
    let mut out: Vec<Ch> = chars.to_vec();
    out.iter_mut().for_each(|ch| ch.c = parting(ch.raw).unwrap_or(ch.c));
    let digit = |at: usize| out.get(at).is_some_and(|ch| ch.c.is_ascii_digit());
    let lone: Vec<usize> = (1..out.len())
        .filter(|&at| out[at].c == '.' && digit(at - 1) && digit(at + 1))
        .filter(|&at| !dashed(out[..at].iter().rev()) && !dashed(out[at + 1..].iter()))
        .collect();
    lone.into_iter().for_each(|at| out[at].c = '-');
    out.iter().zip(chars).any(|(one, other)| one.c != other.c).then_some(out)
}
