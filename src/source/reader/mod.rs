//! Fixed-format reader (columns 1-6 sequence, 7 indicator, 8-72 code, 73-80 ignored).

use super::{FileId, LogicalText, Origin, SourceMap, Span};
use crate::diagnostics::{Diagnostic, Severity};

const INDICATOR_INDEX: usize = 6;
const AREA_START: usize = 7;
const AREA_END: usize = 72;
const AREA_WIDTH: usize = AREA_END - AREA_START;

#[derive(Debug, Clone, Copy, Default)]
pub struct ReaderOptions {
    /// Treat lines with `D` in column 7 as code instead of skipping them.
    pub debug_lines: bool,
}

/// Converts a fixed-format file into logical text: comments (and debug lines
/// unless enabled) are dropped, literal continuations are joined and columns
/// outside 8-72 are removed. Every line of output ends with `\n`.
pub fn read_fixed_format(
    map: &SourceMap,
    file: FileId,
    options: ReaderOptions,
) -> (LogicalText, Vec<Diagnostic>) {
    let source = &map.file(file).text;
    let mut out = LogicalText::default();
    let mut diagnostics = Vec::new();

    let mut open_quote: Option<char> = None;
    // Padding needed to bring the previous line up to column 72, and where it ended.
    let mut prev_pad = 0;
    let mut prev_end = Origin { file, offset: 0 };
    let mut line_start = 0;

    for raw in source.split_inclusive('\n') {
        let base = line_start;
        line_start += raw.len();
        let line = raw.strip_suffix('\n').unwrap_or(raw);
        let line = line.strip_suffix('\r').unwrap_or(line);

        let chars: Vec<(usize, char)> = line.char_indices().collect();
        let Some(&(indicator_offset, indicator)) = chars.get(INDICATOR_INDEX) else {
            continue;
        };
        let area = &chars[AREA_START.min(chars.len())..AREA_END.min(chars.len())];
        if area.iter().all(|(_, c)| c.is_whitespace()) && indicator != '-' {
            continue;
        }

        let continuation = match indicator {
            '*' | '/' => continue,
            'D' | 'd' if !options.debug_lines => continue,
            'D' | 'd' | ' ' => false,
            '-' => true,
            other => {
                let at = base + indicator_offset;
                diagnostics.push(
                    Diagnostic::error(
                        "cobol::source::invalid_indicator",
                        format!("invalid indicator '{other}' in column 7"),
                    )
                    .with_span(Span::new(file, at, at + other.len_utf8()))
                    .with_label("expected ' ', '*', '/', '-' or 'D'"),
                );
                continue;
            }
        };

        let code_area = if !continuation {
            let trimmed = match inline_comment_start(area, None) {
                Some(idx) => &area[..idx],
                None => area,
            };
            if trimmed.iter().all(|(_, c)| c.is_whitespace()) {
                open_quote = None;
                continue;
            }
            if let Some(first) = trimmed.iter().position(|(_, c)| !c.is_whitespace()) {
                let column = trimmed[first].0 + 1;
                let text: String = trimmed[first..].iter().map(|(_, c)| *c).collect();
                let placement = area_placement(&text);
                let misplaced = match placement {
                    Placement::AreaA => !(8..=11).contains(&column),
                    Placement::AreaB => column < 12,
                    Placement::Either => false,
                };
                if misplaced {
                    let expected = if placement == Placement::AreaA {
                        "Area A (columns 8-11)"
                    } else {
                        "Area B (columns 12-72)"
                    };
                    let at = base + trimmed[first].0;
                    diagnostics.push(
                        Diagnostic::new(
                            Severity::Warning,
                            "cobol::source::area_misplacement",
                            format!("source line starts at column {column}; expected {expected}"),
                        )
                        .with_span(Span::new(
                            file,
                            at,
                            at + trimmed[first].1.len_utf8(),
                        )),
                    );
                }
            }
            trimmed
        } else {
            area
        };

        let mut content = code_area;
        if continuation {
            match (
                open_quote,
                area.iter().position(|(_, c)| !c.is_whitespace()),
            ) {
                (Some(q), Some(p)) if area[p].1 == q => {
                    out.text.pop();
                    out.origins.pop();
                    for _ in 0..prev_pad {
                        out.push_synthetic(' ', prev_end);
                    }
                    content = &area[p + 1..];
                }
                (Some(q), found) => {
                    let (offset, len) = match found {
                        Some(p) => (area[p].0, area[p].1.len_utf8()),
                        None => (indicator_offset, 1),
                    };
                    diagnostics.push(
                        Diagnostic::error(
                            "cobol::source::bad_continuation",
                            "continuation of a literal must begin with a quote",
                        )
                        .with_span(Span::new(file, base + offset, base + offset + len))
                        .with_label(format!("expected {q}")),
                    );
                    open_quote = None;
                }
                (None, found) => {
                    // A continued word: the text glues directly onto the previous line.
                    out.text.pop();
                    out.origins.pop();
                    while out.text.ends_with(' ') {
                        out.text.pop();
                        out.origins.pop();
                    }
                    content = &area[found.unwrap_or(area.len())..];
                }
            }
            if let Some(idx) = inline_comment_start(content, open_quote) {
                content = &content[..idx];
            }
        } else {
            open_quote = None;
        }

        for &(offset, c) in content {
            out.push_char(c, file, base + offset);
            match open_quote {
                None if c == '\'' || c == '"' => open_quote = Some(c),
                Some(q) if c == q => open_quote = None,
                _ => {}
            }
        }
        prev_pad = AREA_WIDTH.saturating_sub(area.len());
        prev_end = Origin {
            file,
            offset: base + line.len(),
        };
        out.push_synthetic('\n', prev_end);
    }

    (out, diagnostics)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Placement {
    AreaA,
    AreaB,
    /// Level numbers other than 01 and 77 may begin in either area.
    Either,
}

fn area_placement(text: &str) -> Placement {
    let text = text.trim();
    let upper = text.to_ascii_uppercase();
    if [
        "IDENTIFICATION DIVISION",
        "ENVIRONMENT DIVISION",
        "DATA DIVISION",
        "PROCEDURE DIVISION",
        "END PROGRAM",
        "PROGRAM-ID.",
        "SOURCE-COMPUTER.",
        "OBJECT-COMPUTER.",
        "SPECIAL-NAMES.",
        "AUTHOR.",
        "INSTALLATION.",
        "DATE-WRITTEN.",
        "DATE-COMPILED.",
        "SECURITY.",
        "REMARKS.",
    ]
    .iter()
    .any(|header| upper.starts_with(header))
        || upper.split_whitespace().nth(1) == Some("SECTION.")
        || upper.starts_with("FD ")
        || upper.starts_with("SD ")
    {
        return Placement::AreaA;
    }

    let first = text.split_whitespace().next().unwrap_or_default();
    if matches!(first, "01" | "77") {
        return Placement::AreaA;
    }
    if !first.is_empty() && first.chars().all(|c| c.is_ascii_digit()) {
        return Placement::Either;
    }
    if !text.chars().any(char::is_whitespace)
        && text.ends_with('.')
        && !matches!(
            upper.as_str(),
            "EXIT." | "STOP." | "RUN." | "GOBACK." | "CONTINUE."
        )
        && !upper.starts_with("END-")
    {
        Placement::AreaA
    } else {
        Placement::AreaB
    }
}

fn inline_comment_start(slice: &[(usize, char)], mut quote: Option<char>) -> Option<usize> {
    for (idx, &(_, ch)) in slice.iter().enumerate() {
        match quote {
            None if ch == '\'' || ch == '"' => quote = Some(ch),
            None if ch == '*' && slice.get(idx + 1).is_some_and(|&(_, next)| next == '>') => {
                return Some(idx);
            }
            Some(q) if ch == q => quote = None,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests;
