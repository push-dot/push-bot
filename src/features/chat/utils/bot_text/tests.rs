use super::*;

fn routes(text: &str) -> Vec<String> {
    split_bot_text(text)
        .into_iter()
        .flat_map(|b| std::iter::once(b.route).chain(b.lines.into_iter().flat_map(|l| l.parts.into_iter().map(|p| p.route))))
        .filter(|r| !r.is_empty())
        .collect()
}

fn part(text: &str, bold: bool, route: &str) -> Part {
    Part {
        text: text.into(),
        bold,
        italic: false,
        route: route.into(),
        mark: 0,
        code: false,
    }
}

fn code_part(text: &str) -> Part {
    Part {
        text: text.into(),
        bold: false,
        italic: false,
        route: String::new(),
        mark: 0,
        code: true,
    }
}

#[test]
fn a_single_star_pair_is_italic_and_sums_stay_as_typed() {
    let italic = |text: &str| parts_of(text).iter().filter(|p| p.italic).map(|p| p.text.clone()).collect::<Vec<_>>();
    assert_eq!(italic("*작은 오차*도 *둘*"), ["작은 오차", "둘"]);
    for typed in ["a * b_c", "2 * 3 * 4", "3*4*5", "*열기만", "**굵게**", "`*코드*`", "*줄\n넘김*", "** *x** *"] {
        assert!(italic(typed).is_empty(), "{typed}");
    }
}

#[test]
fn a_posting_link_of_the_server_on_either_job_web_host_opens_as_it_came() {
    for url in [
        "https://personal.push.devcyjoon.tech/postings/p1",
        "https://company.push.devcyjoon.tech/postings/p1",
    ] {
        assert_eq!(parts_of(&format!("[공고]({url})")), [part("공고", false, url)]);
        assert_eq!(parts_of(url), [part(url, false, url)]);
        let blocks = split_bot_text(&format!("> [공고]({url})\n\n| 링크 |\n| --- |\n| [공고]({url}) |"));
        let routes: Vec<&str> = blocks
            .iter()
            .flat_map(|b| b.lines.iter().chain(b.rows.iter().flat_map(|r| r.cells.iter())))
            .flat_map(|line| line.parts.iter())
            .map(|p| p.route.as_str())
            .filter(|route| !route.is_empty())
            .collect();
        assert_eq!(routes, [url, url]);
    }
}

#[test]
fn an_app_path_in_a_reply_is_a_link_inline_and_on_its_own_line() {
    assert_eq!(
        parts_of("[공고](/postings/p1) 보기"),
        [part("공고", false, "/postings/p1"), part(" 보기", false, "")]
    );
    assert_eq!(routes("[지원함](/applications) 열기\n> [자료함](/materials)"), ["/applications", "/materials"]);
}

#[test]
fn a_protocol_relative_or_backslash_path_is_another_site_so_it_stays_plain_text() {
    for to in ["//evil.com/x", "/\\evil.com/x"] {
        assert!(routes(&format!("[로그인]({to})\n> [로그인]({to})\n본문 [로그인]({to}) 끝")).is_empty());
        let joined: String = parts_of(&format!("[로그인]({to})")).iter().map(|p| p.text.as_str()).collect();
        assert_eq!(joined, format!("[로그인]({to})"));
    }
}

#[test]
fn a_reply_splits_into_headings_lists_links_and_a_table_with_inline_bold_and_app_links() {
    let blocks = split_bot_text(
        &[
            "## 요약",
            "**토스** 공고를 봤어요.",
            "- 필수 3개",
            "- 우대 [공고](/postings/p1)",
            "",
            "| 항목 | 내 이력 |",
            "| --- | --- |",
            "| 경력 | **5년** |",
            "> 출처 메모",
        ]
        .join("\n"),
    );
    let kinds: Vec<BlockKind> = blocks.iter().map(|b| b.kind).collect();
    use BlockKind::*;
    assert_eq!(kinds, [Heading, Paragraph, List, Table, Sub]);
    assert_eq!(blocks[1].lines[0].parts, [part("토스", true, ""), part(" 공고를 봤어요.", false, "")]);
    assert_eq!(blocks[2].lines[1].parts.last(), Some(&part("공고", false, "/postings/p1")));
    assert_eq!(blocks[3].head, ["항목", "내 이력"]);
    assert_eq!(blocks[3].rows[0].cells[0].parts, [part("경력", false, "")]);
    assert_eq!(blocks[3].rows[0].cells[1].parts, [part("5년", true, "")]);
    assert_eq!(
        plain_of(&split_bot_text(
            "**굵게** 그리고 [링크](/x)\n\n| 항목 | 값 |\n| --- | --- |\n| 경력 | **5년** |"
        )),
        "굵게 그리고 링크 항목 값 경력 5년"
    );
}

#[test]
fn a_lone_app_link_line_keeps_its_tail() {
    let block = &split_bot_text("[자료 보기](/materials/file/f1) 에서 확인")[0];
    assert_eq!((block.kind, block.route.as_str()), (BlockKind::Link, "/materials/file/f1"));
    assert_eq!(line_text(&block.lines[1]), " 에서 확인");
}

#[test]
fn a_list_line_keeps_its_depth_of_two_spaces_or_a_tab_up_to_three() {
    let blocks = split_bot_text("- a\n  - b\n\t- c\n          - d\n• e\n  • f\n1. g\n  1. h\n2. i");
    let depths: Vec<Vec<u8>> = blocks.iter().map(|b| b.lines.iter().map(|l| l.depth).collect()).collect();
    assert_eq!(depths, [vec![0, 1, 1, 3], vec![0, 1], vec![0], vec![1], vec![0]]);
    assert_eq!(
        blocks.iter().filter(|b| b.kind == BlockKind::Ordered).map(|b| b.level).collect::<Vec<_>>(),
        [1, 1, 2]
    );
}

#[test]
fn three_stars_are_bold_and_italic() {
    let parts = parts_of("***둘 다*** 끝");
    assert_eq!((parts[0].text.as_str(), parts[0].bold, parts[0].italic), ("둘 다", true, true));
    assert_eq!(parts[1].text, " 끝");
}

#[test]
fn a_masked_number_stays_as_it_is_and_bold_beside_it_still_works() {
    for text in [
        "900101-1******로 보였어요",
        "11-**-******-**",
        "M********",
        "**** **** **** 1111",
        "******-**-***456",
    ] {
        assert_eq!(parts_of(text), [part(text, false, "")]);
    }
    assert_eq!(
        parts_of("이름은 **홍길동**, 번호는 900101-1******"),
        [part("이름은 ", false, ""), part("홍길동", true, ""), part(", 번호는 900101-1******", false, "")]
    );
    assert_eq!(parts_of("`900101-1******`"), [code_part("900101-1******")]);
}

#[test]
fn ordered_blocks_keep_the_number_they_start_with() {
    let blocks = split_bot_text("14. a\ntext\n15. b");
    assert_eq!(
        blocks.iter().map(|b| (b.kind, b.level)).collect::<Vec<_>>(),
        [(BlockKind::Ordered, 14), (BlockKind::Paragraph, 0), (BlockKind::Ordered, 15)]
    );
    let blocks = split_bot_text("1. a\n2. b");
    assert_eq!(blocks.len(), 1);
    assert_eq!((blocks[0].kind, blocks[0].level, blocks[0].lines.len()), (BlockKind::Ordered, 1, 2));
    let blocks = split_bot_text("9. a\n10. b\n11. c");
    assert_eq!(blocks.len(), 1);
    assert_eq!((blocks[0].kind, blocks[0].level, blocks[0].lines.len()), (BlockKind::Ordered, 9, 3));
}

#[test]
fn markdown_marks_read_as_fo_mobile_reads_them() {
    let kinds = |text: &str| split_bot_text(text).iter().map(|b| (b.kind, b.level)).collect::<Vec<_>>();
    assert_eq!(
        kinds("####### 일곱\n### 셋\n1) 하나\n• 점"),
        [
            (BlockKind::Paragraph, 0),
            (BlockKind::Heading, 2),
            (BlockKind::Ordered, 1),
            (BlockKind::Bullets, 0)
        ]
    );
    assert_eq!(parts_of("****"), [part("****", false, "")]);
    assert_eq!(cells_of("| a \\| b | c |"), ["a | b", "c"]);
    assert!(!is_table_rule("| -- |"));
    assert!(is_table_rule(" |:---:| --- | "));
}

#[test]
fn a_bare_url_is_a_link_and_trailing_punctuation_stays_plain() {
    assert_eq!(
        parts_of("이어져요: https://toss.im/career"),
        [part("이어져요: ", false, ""), part("https://toss.im/career", false, "https://toss.im/career")]
    );
    assert_eq!(
        parts_of("https://a.com."),
        [part("https://a.com", false, "https://a.com"), part(".", false, "")]
    );
    assert_eq!(
        parts_of("(https://a.com)"),
        [part("(", false, ""), part("https://a.com", false, "https://a.com"), part(")", false, "")]
    );
}

#[test]
fn an_https_markdown_link_is_one_link_part_and_keeps_the_korean_tail() {
    assert_eq!(
        parts_of("[토스 채용](https://toss.im/career)에서"),
        [part("토스 채용", false, "https://toss.im/career"), part("에서", false, "")]
    );
    assert_eq!(parts_of("[이력서](/documents/d1)"), [part("이력서", false, "/documents/d1")]);
}

#[test]
fn a_bare_url_stops_at_a_closing_bracket_or_the_first_non_ascii_character() {
    assert_eq!(
        parts_of("https://toss.im/career/jobs 에"),
        [
            part("https://toss.im/career/jobs", false, "https://toss.im/career/jobs"),
            part(" 에", false, "")
        ]
    );
    assert_eq!(
        parts_of("https://a.com/x에서"),
        [part("https://a.com/x", false, "https://a.com/x"), part("에서", false, "")]
    );
}

#[test]
fn an_https_link_at_the_start_of_a_line_stays_an_inline_link() {
    let blocks = split_bot_text("[토스 채용](https://toss.im/career)에서");
    assert_eq!(blocks[0].kind, BlockKind::Paragraph);
    assert_eq!(blocks[0].route, "");
    assert_eq!(
        blocks[0].lines[0].parts,
        [part("토스 채용", false, "https://toss.im/career"), part("에서", false, "")]
    );
}

#[test]
fn two_bare_urls_in_one_line_are_two_links() {
    assert_eq!(
        parts_of("https://a.com 그리고 https://b.com"),
        [
            part("https://a.com", false, "https://a.com"),
            part(" 그리고 ", false, ""),
            part("https://b.com", false, "https://b.com"),
        ]
    );
}

#[test]
fn inline_code_keeps_urls_and_markers_literal() {
    assert_eq!(parts_of("`https://a.com`"), [code_part("https://a.com")]);
    assert_eq!(
        parts_of("명령은 `git status` 예요"),
        [part("명령은 ", false, ""), code_part("git status"), part(" 예요", false, "")]
    );
}

#[test]
fn code_fences_and_user_text_do_not_autolink_or_parse_inline_code() {
    for blocks in [split_bot_text("```\nhttps://a.com `ok`\n```"), split_user_text("https://a.com `ok`")] {
        let parts: Vec<&Part> = blocks.iter().flat_map(|b| b.lines.iter()).flat_map(|l| l.parts.iter()).collect();
        assert!(parts.iter().all(|p| p.route.is_empty()));
        assert!(parts.iter().all(|p| !p.code));
    }
}

#[test]
fn a_fenced_code_block_keeps_its_lines_literal_without_the_fences() {
    let blocks = split_bot_text("```text\n# 제목\n- 항목\n\n  들여쓰기 **굵게** [링크](/x)\n```");
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].kind, BlockKind::Code);
    let lines: Vec<String> = blocks[0].lines.iter().map(line_text).collect();
    assert_eq!(lines, ["# 제목", "- 항목", "", "  들여쓰기 **굵게** [링크](/x)"]);
    assert!(blocks[0]
        .lines
        .iter()
        .all(|line| line.parts.iter().all(|p| !p.bold && p.route.is_empty() && !p.code)));
}

#[test]
fn an_unclosed_fence_is_code_to_the_end_and_an_empty_one_draws_nothing() {
    let blocks = split_bot_text("앞\n```sh\ncargo test");
    let kinds: Vec<BlockKind> = blocks.iter().map(|b| b.kind).collect();
    assert_eq!(kinds, [BlockKind::Paragraph, BlockKind::Code]);
    assert_eq!(line_text(&blocks[1].lines[0]), "cargo test");
    assert!(split_bot_text("```sh\n```").is_empty());
}

#[test]
fn prose_before_and_after_a_fence_stays_outside_the_code_block() {
    let blocks = split_bot_text("본문\n```text\n코드\n```\n뒤");
    let kinds: Vec<BlockKind> = blocks.iter().map(|b| b.kind).collect();
    assert_eq!(kinds, [BlockKind::Paragraph, BlockKind::Code, BlockKind::Paragraph]);
    assert_eq!(line_text(&blocks[0].lines[0]), "본문");
    assert_eq!(line_text(&blocks[1].lines[0]), "코드");
    assert_eq!(line_text(&blocks[2].lines[0]), "뒤");
}

#[test]
fn an_indented_fence_opens_a_block_but_a_fence_after_text_stays_plain() {
    let indented = split_bot_text("  ```text\n  code\n  ```");
    assert_eq!(indented[0].kind, BlockKind::Code);
    assert_eq!(line_text(&indented[0].lines[0]), "  code");
    let joined = split_bot_text("앞 ```text\ncode\n```");
    assert!(joined.iter().all(|b| b.kind != BlockKind::Code));
}

#[test]
fn user_text_keeps_its_fences_as_plain_lines() {
    let blocks = split_user_text("```\ncode\n```");
    assert!(blocks.iter().all(|b| b.kind != BlockKind::Code));
    let lines: Vec<String> = blocks.iter().flat_map(|b| b.lines.iter().map(line_text)).collect();
    assert_eq!(lines, ["```", "code", "```"]);
}

#[test]
fn keep_block_words_leaves_a_code_block_byte_identical() {
    let block = &split_bot_text("```\n한국어 단어\n```")[0];
    assert_eq!(line_text(&keep_block_words(block).lines[0]), "한국어 단어");
}

#[test]
fn a_publish_summary_parses_inline_code_but_not_bare_urls() {
    assert_eq!(
        inline_lines("`qa.txt` 그리고 https://a.com")[0].parts,
        [code_part("qa.txt"), part(" 그리고 https://a.com", false, "")]
    );
}
