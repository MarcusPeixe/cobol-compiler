use super::*;

fn read_with(
    src: &str,
    options: ReaderOptions,
) -> (String, Vec<Diagnostic>, SourceMap, LogicalText) {
    let mut map = SourceMap::default();
    let id = map.add_file("t.cob", src.to_string());
    let (text, diags) = read_fixed_format(&map, id, options);
    (text.text.clone(), diags, map, text)
}

fn read(src: &str) -> (String, Vec<Diagnostic>) {
    let (t, d, _, _) = read_with(src, ReaderOptions::default());
    (
        t,
        d.into_iter()
            .filter(|diagnostic| diagnostic.code != "cobol::source::area_misplacement")
            .collect(),
    )
}

#[test]
fn strips_sequence_area_and_program_area() {
    let (t, d) =
        read("000100 DISPLAY 'HI'.                                                    PROG0001\n");
    assert!(d.is_empty());
    assert_eq!(t.trim_end(), "DISPLAY 'HI'.");
    assert!(!t.contains("PROG0001"));
}

#[test]
fn warns_when_lines_start_in_the_wrong_source_area() {
    let (_, diagnostics, _, _) = read_with(
        "       DISPLAY 'X'.\n           01 ITEM PIC X.\n",
        ReaderOptions::default(),
    );

    assert_eq!(diagnostics.len(), 2);
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code == "cobol::source::area_misplacement")
    );
    assert_eq!(
        diagnostics[0].severity,
        crate::diagnostics::Severity::Warning
    );
    assert_eq!(
        diagnostics
            .iter()
            .map(|diagnostic| diagnostic.span.unwrap().start)
            .collect::<Vec<_>>(),
        [7, 31]
    );
}

#[test]
fn accepts_area_a_headers_and_area_b_statements() {
    let (_, diagnostics, _, _) = read_with(
        "       MAIN.\n           DISPLAY 'X'.\n",
        ReaderOptions::default(),
    );

    assert!(diagnostics.is_empty());
}

#[test]
fn accepts_subordinate_levels_in_either_area_and_end_program_in_area_a() {
    let (_, diagnostics, _, _) = read_with(
        "       01 REC.\n          02 A PIC X.\n           05 B PIC X.\n       END PROGRAM P.\n",
        ReaderOptions::default(),
    );

    assert!(diagnostics.is_empty());
}

#[test]
fn column_72_is_included_and_73_is_not() {
    let mut line = String::from("      ");
    line.push(' ');
    line.push_str(&"A".repeat(64));
    line.push('B'); // column 72
    line.push('C'); // column 73
    let (t, _) = read(&line);
    assert!(t.trim_end().ends_with('B'));
    assert!(!t.contains('C'));
}

#[test]
fn comment_lines_are_dropped() {
    let (t, d) = read("      * a comment\n      / page break\n       STOP RUN.\n");
    assert!(d.is_empty());
    assert_eq!(t.trim(), "STOP RUN.");
}

#[test]
fn debug_lines_skipped_by_default() {
    let (t, _) = read("      D    DISPLAY 'X'.\n       STOP RUN.\n");
    assert!(!t.contains("DISPLAY"));
    assert!(t.contains("STOP RUN."));
}

#[test]
fn debug_lines_kept_with_option_and_lowercase_d() {
    let opts = ReaderOptions { debug_lines: true };
    let (t, ..) = read_with("      D    DISPLAY 'X'.\n      d    DISPLAY 'Y'.\n", opts);
    assert!(t.contains("DISPLAY 'X'."));
    assert!(t.contains("DISPLAY 'Y'."));
}

#[test]
fn short_and_blank_lines_are_ignored() {
    let (t, d) = read("\n   \n123\n       STOP RUN.\n\n");
    assert!(d.is_empty());
    assert_eq!(t.trim(), "STOP RUN.");
}

#[test]
fn crlf_line_endings() {
    let (t, d) = read("       STOP\r\n       RUN.\r\n");
    assert!(d.is_empty());
    assert!(!t.contains('\r'));
    assert_eq!(
        t.lines().map(str::trim).collect::<Vec<_>>(),
        ["STOP", "RUN."]
    );
}

#[test]
fn invalid_indicator_reports_error_and_skips_line() {
    let (t, d) = read("      X    DISPLAY 'X'.\n       STOP RUN.\n");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].code, "cobol::source::invalid_indicator");
    assert_eq!(d[0].span.unwrap().start, 6);
    assert!(!t.contains("DISPLAY"));
    assert!(t.contains("STOP RUN."));
}

#[test]
fn literal_continuation_pads_first_line_to_column_72() {
    let (t, d) = read("       DISPLAY 'AB\n      -    'CD'.\n");
    assert!(d.is_empty());
    assert_eq!(t, format!("DISPLAY 'AB{}CD'.\n", " ".repeat(54)));
}

#[test]
fn continuation_with_doubled_quote_state() {
    let (t, d) = read("       DISPLAY 'IT''S\n      -    'OK'.\n");
    assert!(d.is_empty());
    assert!(t.contains("IT''S"));
    assert!(t.ends_with("OK'.\n"));
}

#[test]
fn double_quote_continuation() {
    let (t, d) = read("       DISPLAY \"AB\n      -    \"CD\".\n");
    assert!(d.is_empty());
    assert!(t.trim_end().ends_with("CD\"."));
}

#[test]
fn continuation_missing_quote_is_error() {
    let (_, d) = read("       DISPLAY 'AB\n      -    CD'.\n");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].code, "cobol::source::bad_continuation");
}

#[test]
fn continuation_without_open_literal_joins_the_word() {
    let (t, d) = read("       MOVE X TO T\n      -AB-ONE.\n");
    assert!(d.is_empty());
    assert_eq!(t, "MOVE X TO TAB-ONE.\n");
}

#[test]
fn comment_between_continued_lines_is_ignored() {
    let (t, d) = read("       DISPLAY 'AB\n      * note\n      -    'CD'.\n");
    assert!(d.is_empty());
    assert!(t.contains("CD'."));
    assert_eq!(t.matches('\n').count(), 1);
}

#[test]
fn quote_state_resets_between_lines() {
    let (t, d) = read("       DISPLAY 'AB\n       STOP RUN.\n      -    'X'.\n");
    // The unterminated literal does not leak into later lines; the lexer reports it.
    assert!(d.is_empty());
    assert!(t.contains("STOP RUN."));
    assert!(t.contains("'X'."));
}

#[test]
fn origins_point_back_to_original_columns() {
    let src = "000100     MOVE A TO B.\n";
    let (_, d, map, text) = read_with(src, ReaderOptions::default());
    assert!(d.is_empty());
    let m = text.text.find("MOVE").unwrap();
    let span = text.span(m, m + 4);
    assert_eq!(&map.file(span.file).text[span.start..span.end], "MOVE");
    assert_eq!(map.line_col(span.file, span.start), (1, 12));
}

#[test]
fn origins_across_lines_and_multibyte() {
    let src = "       DISPLAY 'AÇÃO'.\n       STOP RUN.\n";
    let (_, _, map, text) = read_with(src, ReaderOptions::default());
    let i = text.text.find("AÇÃO").unwrap();
    let span = text.span(i, i + "AÇÃO".len());
    assert_eq!(&map.file(span.file).text[span.start..span.end], "AÇÃO");
    let j = text.text.find("STOP").unwrap();
    let span = text.span(j, j + 4);
    assert_eq!(map.line_col(span.file, span.start), (2, 8));
}

#[test]
fn empty_input() {
    let (t, d) = read("");
    assert!(t.is_empty());
    assert!(d.is_empty());
}

#[test]
fn inline_comment_after_code_and_full_line_are_stripped() {
    let src =
        "       *> standalone inline comment with çãá\n           DISPLAY 'HI'. *> trailing çãá\n";
    let (_, all_diags, _, text) = read_with(src, ReaderOptions::default());
    assert!(
        all_diags.is_empty(),
        "unexpected diagnostics: {all_diags:?}"
    );
    assert_eq!(text.text, "    DISPLAY 'HI'. \n");
}

#[test]
fn inline_comment_marker_inside_string_is_preserved() {
    let (t, d) = read("           DISPLAY 'A *> B'. *> comment\n");
    assert!(d.is_empty());
    assert_eq!(t.trim_end(), "    DISPLAY 'A *> B'.");
}

#[test]
fn special_names_is_accepted_in_area_a() {
    let src = "       ENVIRONMENT DIVISION.\n       CONFIGURATION SECTION.\n       SPECIAL-NAMES.\n           DECIMAL-POINT IS COMMA.\n";
    let (_, all_diags, _, _) = read_with(src, ReaderOptions::default());
    assert!(
        all_diags.is_empty(),
        "unexpected diagnostics: {all_diags:?}"
    );
}
