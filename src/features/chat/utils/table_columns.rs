use crate::shared::utils::number::js_round;
use crate::shared::utils::text::is_js_space;

pub const CELL_PAD_RIGHT: f64 = 14.0;
pub const CELL_BODY: f64 = 14.0;
pub const CELL_HEAD: f64 = 13.0;
pub const TABLE_WIDTH: f64 = 278.0;
const CELL_TRACKING: f64 = -0.02;
const WIDE: f64 = 920.0;
const EM: f64 = 1000.0;

const REGULAR: [u16; 95] = [
    224, 323, 474, 555, 555, 921, 680, 278, 338, 338, 467, 555, 278, 347, 278, 392, 555, 555, 555, 555, 555, 555, 555, 555, 555, 555, 278, 278, 555, 555, 555,
    474, 946, 608, 657, 638, 688, 589, 552, 689, 728, 293, 535, 646, 543, 812, 723, 742, 633, 742, 635, 596, 599, 721, 575, 878, 573, 531, 603, 338, 392, 338,
    555, 559, 606, 563, 618, 510, 620, 554, 325, 564, 607, 275, 275, 552, 284, 926, 610, 606, 620, 620, 388, 468, 377, 607, 521, 802, 498, 521, 475, 338, 270,
    338, 555,
];
const SEMIBOLD: [u16; 95] = [
    226, 357, 546, 580, 580, 951, 723, 311, 367, 367, 495, 580, 311, 364, 311, 389, 580, 580, 580, 580, 580, 580, 580, 580, 580, 580, 311, 311, 580, 580, 580,
    503, 990, 632, 674, 651, 707, 608, 576, 709, 749, 319, 559, 675, 568, 842, 742, 762, 658, 762, 669, 616, 618, 740, 606, 904, 611, 566, 610, 367, 389, 367,
    580, 565, 620, 583, 637, 522, 637, 573, 359, 588, 631, 296, 297, 589, 306, 953, 632, 620, 637, 637, 423, 487, 408, 629, 560, 846, 544, 559, 501, 367, 289,
    367, 580,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Semibold,
}

fn other(weight: Weight, c: char) -> Option<f64> {
    match (weight, c) {
        (Weight::Regular, '·') => Some(561.0),
        (Weight::Regular, '›') => Some(302.0),
        (Weight::Semibold, '·') => Some(583.0),
        (Weight::Semibold, '›') => Some(318.0),
        _ => None,
    }
}

#[inline]
pub fn text_width(text: &str, size: f64, weight: Weight, tracking: f64) -> f64 {
    let ascii = if weight == Weight::Semibold { &SEMIBOLD } else { &REGULAR };
    let mut units = 0.0;
    let mut count = 0.0;
    for c in text.chars() {
        let code = c as usize;
        units += if (32..=126).contains(&code) {
            f64::from(ascii[code - 32])
        } else {
            other(weight, c).unwrap_or(WIDE)
        };
        count += 1.0;
    }
    units * size / EM + tracking * count
}

#[inline]
fn cell_width(text: &str, head: bool) -> f64 {
    let size = if head { CELL_HEAD } else { CELL_BODY };
    text_width(text, size, if head { Weight::Semibold } else { Weight::Regular }, CELL_TRACKING * size)
}

fn longest_word(text: &str) -> &str {
    text.split(is_js_space)
        .fold("", |a, b| if cell_width(b, false) > cell_width(a, false) { b } else { a })
}

fn pad_of(col: usize, columns: usize) -> f64 {
    if col + 1 == columns {
        0.0
    } else {
        CELL_PAD_RIGHT
    }
}

fn max_of(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(f64::NEG_INFINITY, f64::max)
}

pub fn table_columns(head: &[String], rows: &[Vec<String>], avail: f64) -> Vec<f64> {
    let cell = |row: &Vec<String>, col: usize| row.get(col).cloned().unwrap_or_default();
    let cols = head.len();
    let maxs: Vec<f64> = (0..cols)
        .map(|col| {
            let body = rows.iter().map(|r| cell_width(&cell(r, col), false));
            max_of(std::iter::once(cell_width(&head[col], true)).chain(body)) + pad_of(col, cols)
        })
        .collect();
    let mins: Vec<f64> = (0..cols)
        .map(|col| {
            let body = rows.iter().map(|r| cell_width(longest_word(&cell(r, col)), false));
            max_of(std::iter::once(cell_width(&head[col], true)).chain(body)) + pad_of(col, cols)
        })
        .collect();
    let total: f64 = maxs.iter().sum();
    if total <= avail {
        let last = maxs.len().saturating_sub(1);
        return maxs.iter().enumerate().map(|(i, w)| if i == last { w + avail - total } else { *w }).collect();
    }
    let mut widths = maxs.clone();
    let mut free: Vec<usize> = (0..cols).collect();
    let mut room = avail;
    while !free.is_empty() {
        let sum: f64 = free.iter().map(|i| maxs[*i]).sum();
        let clamped: Vec<usize> = free.iter().copied().filter(|i| room * maxs[*i] / sum < mins[*i]).collect();
        if clamped.is_empty() {
            for i in &free {
                widths[*i] = room * maxs[*i] / sum;
            }
            break;
        }
        for i in &clamped {
            widths[*i] = mins[*i];
            room -= mins[*i];
        }
        free.retain(|i| !clamped.contains(i));
    }
    widths
}

pub fn column_percents_at(head: &[String], rows: &[Vec<String>], avail: f64) -> Vec<String> {
    let avail = avail.max(1.0);
    table_columns(head, rows, avail)
        .into_iter()
        .map(|w| format!("{}%", js_round(w / avail * 100.0 * 10.0) / 10.0))
        .collect()
}

pub fn column_percents(head: &[String], rows: &[Vec<String>]) -> Vec<String> {
    column_percents_at(head, rows, TABLE_WIDTH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::chat::split_bot_text;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.005
    }

    #[test]
    fn text_width_reads_ascii_from_the_font_table_and_wide_letters_as_0_92_em() {
        assert_eq!(text_width("A", 1000.0, Weight::Regular, 0.0), 608.0);
        assert_eq!(text_width("가", 10.0, Weight::Regular, 0.0), 9.2);
        assert_eq!(text_width("A", 1000.0, Weight::Semibold, 0.0), 632.0);
    }

    #[test]
    fn columns_that_fit_keep_their_content_width_and_the_last_one_takes_the_rest() {
        let ws = table_columns(&strings(&["항목", "값"]), &[strings(&["경력", "5년"])], 278.0);
        assert!(close(ws.iter().sum(), 278.0));
        assert!(close(ws[0], text_width("경력", CELL_BODY, Weight::Regular, -0.02 * CELL_BODY) + CELL_PAD_RIGHT));
    }

    #[test]
    fn columns_that_do_not_fit_share_the_width_but_never_go_under_their_longest_word() {
        let long = "아주 긴 설명이 들어가서 한 줄에 다 들어가지 않는 칸이에요 정말 길어요";
        let ws = table_columns(&strings(&["이름", "설명"]), &[strings(&["토스뱅크", long])], 278.0);
        assert!(close(ws.iter().sum(), 278.0));
        assert!(ws[0] >= text_width("토스뱅크", CELL_BODY, Weight::Regular, -0.02 * CELL_BODY) + CELL_PAD_RIGHT - 0.001);
        assert!(ws[1] > ws[0]);
    }

    #[test]
    fn a_reply_table_carries_the_split_as_percentages() {
        let blocks = split_bot_text("| 항목 | 내 이력 |\n| --- | --- |\n| 경력 | **5년** |");
        assert_eq!(blocks[0].widths, column_percents(&strings(&["항목", "내 이력"]), &[strings(&["경력", "5년"])]));
        assert!(blocks[0].widths.last().unwrap().ends_with('%'));
    }

    #[test]
    fn a_viewport_width_drives_the_split_and_still_sums_to_a_table() {
        let head = strings(&["항목", "내 이력"]);
        let rows = [strings(&["경력", "5년"])];
        let percent = |ws: Vec<String>| -> f64 { ws.iter().map(|w| w.trim_end_matches('%').parse::<f64>().unwrap()).sum() };
        let narrow = column_percents_at(&head, &rows, 278.0);
        let wide = column_percents_at(&head, &rows, 343.0);
        assert!((percent(narrow.clone()) - 100.0).abs() < 0.2);
        assert!((percent(wide.clone()) - 100.0).abs() < 0.2);
        assert_ne!(narrow, wide);
    }
}
