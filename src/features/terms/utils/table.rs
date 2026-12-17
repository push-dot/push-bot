use crate::features::terms::constants::TABLE_PREFIX;

#[derive(Debug, PartialEq)]
pub struct TermsTable {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

fn cells_of(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix(TABLE_PREFIX).unwrap_or(line);
    let line = line.strip_suffix(TABLE_PREFIX).unwrap_or(line);
    let mut cells = vec![String::new()];
    let mut escaped = false;
    for c in line.chars() {
        match c {
            '|' if !escaped => cells.push(String::new()),
            _ => cells.last_mut().expect("one cell").push(c),
        }
        escaped = c == '\\';
    }
    cells.iter().map(|cell| cell.replace("\\|", "|").trim().to_string()).collect()
}

pub fn table_of(block: &str) -> Option<TermsTable> {
    if !block.starts_with(TABLE_PREFIX) {
        return None;
    }
    let mut lines = block.split('\n');
    let header = cells_of(lines.next().unwrap_or_default());
    Some(TermsTable {
        header,
        rows: lines.skip(1).map(cells_of).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::terms::documents;

    #[test]
    fn a_markdown_table_becomes_a_header_and_body_rows() {
        let table = table_of("| 항목 | 내용 |\n| --- | --- |\n| 상호 | 데브 |\n| a\\|b | c |").expect("a table");
        assert_eq!(table.header, ["항목", "내용"]);
        assert_eq!(table.rows, [vec!["상호", "데브"], vec!["a|b", "c"]]);
        assert_eq!(table_of("본문"), None);
    }

    #[test]
    fn every_shipped_table_has_the_same_cell_count_on_each_row() {
        let tables: Vec<_> = documents().iter().flat_map(|doc| doc.blocks.iter().filter_map(|b| table_of(b))).collect();
        assert_eq!(tables.len(), 15);
        for table in tables {
            assert!(table.rows.iter().all(|row| row.len() == table.header.len()));
        }
    }
}
