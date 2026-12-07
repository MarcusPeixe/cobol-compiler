use crate::lexer::{Keyword, Token, TokenKind};
use crate::source::{FileId, Span};

use super::*;

fn test_span() -> Span {
    Span::new(FileId(0), 0, 0)
}

#[test]
fn test_empty_program() {
    // Minimal IDENTIFICATION DIVISION
    let tokens = vec![
        Token {
            kind: TokenKind::Keyword(Keyword::Identification),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Identifier("TEST".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
    ];

    let (program, diagnostics) = parse(tokens);
    assert_eq!(program.identification_division.program_id, "TEST");
    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "cobol::parser::parse_error"
            && diagnostic
                .message
                .contains("missing mandatory PROCEDURE DIVISION")
    }));
}

#[test]
fn test_identification_division_with_author() {
    let tokens = vec![
        Token {
            kind: TokenKind::Keyword(Keyword::Identification),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Identifier("MYPROG".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Identifier("AUTHOR".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::CommentEntry("John Doe".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Procedure),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
    ];

    let (program, diagnostics) = parse(tokens);
    assert_eq!(program.identification_division.program_id, "MYPROG");
    assert_eq!(
        program.identification_division.author,
        Some("John Doe".to_string())
    );
    assert!(diagnostics.is_empty());
}

#[test]
fn test_program_id_with_explicit_keyword() {
    let tokens = vec![
        Token {
            kind: TokenKind::Keyword(Keyword::Identification),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Identifier("PROGRAM-ID".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Identifier("MYPROG".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Procedure),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
    ];

    let (program, diagnostics) = parse(tokens);
    assert_eq!(program.identification_division.program_id, "MYPROG");
    assert!(diagnostics.is_empty());
}

#[test]
fn test_data_division_with_simple_items() {
    let tokens = vec![
        Token {
            kind: TokenKind::Keyword(Keyword::Identification),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Identifier("PROG".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Data),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Identifier("WORKING-STORAGE".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Section),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::NumericLiteral("01".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Identifier("MY-VAR".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Picture,
            span: test_span(),
        },
        Token {
            kind: TokenKind::PictureString("9(5)".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Procedure),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
    ];

    let (program, diagnostics) = parse(tokens);
    assert_eq!(program.identification_division.program_id, "PROG");
    assert!(program.data_division.is_some());
    if let Some(data_div) = program.data_division {
        if let Some(work_sec) = data_div.working_storage_section {
            assert_eq!(work_sec.data_items.len(), 1);
            assert_eq!(work_sec.data_items[0].name, "MY-VAR");
            assert_eq!(work_sec.data_items[0].picture, Some("9(5)".to_string()));
        } else {
            panic!("Expected working storage section");
        }
    } else {
        panic!("Expected data division");
    }
    assert!(diagnostics.is_empty());
}

#[test]
fn test_procedure_division_with_paragraph() {
    let tokens = vec![
        Token {
            kind: TokenKind::Keyword(Keyword::Identification),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Identifier("PROG".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Procedure),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Identifier("MAIN-PROC".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Stop),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Run),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
    ];

    let (program, diagnostics) = parse(tokens);
    assert_eq!(program.identification_division.program_id, "PROG");
    assert!(program.procedure_division.is_some());
    if let Some(proc_div) = program.procedure_division {
        assert_eq!(proc_div.paragraphs.len(), 1);
        assert_eq!(proc_div.paragraphs[0].name, "MAIN-PROC");
    } else {
        panic!("Expected procedure division");
    }
    assert!(diagnostics.is_empty());
}

#[test]
fn test_expression_parsing_numeric_literal() {
    let tokens = vec![
        Token {
            kind: TokenKind::Keyword(Keyword::Identification),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Identifier("PROG".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Procedure),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Identifier("MAIN".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Display),
            span: test_span(),
        },
        Token {
            kind: TokenKind::NumericLiteral("42".to_string()),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Period,
            span: test_span(),
        },
    ];

    let (program, diagnostics) = parse(tokens);
    assert_eq!(program.identification_division.program_id, "PROG");
    assert!(diagnostics.is_empty());
}

#[test]
fn test_error_missing_period_after_identification() {
    let tokens = vec![
        Token {
            kind: TokenKind::Keyword(Keyword::Identification),
            span: test_span(),
        },
        Token {
            kind: TokenKind::Keyword(Keyword::Division),
            span: test_span(),
        },
        // Missing period here
        Token {
            kind: TokenKind::Identifier("PROG".to_string()),
            span: test_span(),
        },
    ];

    let (_program, diagnostics) = parse(tokens);
    assert!(!diagnostics.is_empty());
    assert!(diagnostics.iter().any(|d| d.is_error()));
}

fn tok(kind: TokenKind) -> Token {
    Token {
        kind,
        span: test_span(),
    }
}

fn id(name: &str) -> Token {
    tok(TokenKind::Identifier(name.to_string()))
}

fn kw(keyword: Keyword) -> Token {
    tok(TokenKind::Keyword(keyword))
}

#[test]
fn test_special_names_and_line_sequential() {
    let tokens = vec![
        kw(Keyword::Identification),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        id("PROGRAM-ID"),
        tok(TokenKind::Period),
        id("TEST"),
        tok(TokenKind::Period),
        kw(Keyword::Environment),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        id("CONFIGURATION"),
        kw(Keyword::Section),
        tok(TokenKind::Period),
        id("SPECIAL-NAMES"),
        tok(TokenKind::Period),
        id("DECIMAL-POINT"),
        id("IS"),
        id("COMMA"),
        tok(TokenKind::Period),
        id("INPUT-OUTPUT"),
        kw(Keyword::Section),
        tok(TokenKind::Period),
        id("FILE-CONTROL"),
        tok(TokenKind::Period),
        id("SELECT"),
        id("F1"),
        id("ASSIGN"),
        id("TO"),
        tok(TokenKind::StringLiteral("F1.TXT".to_string())),
        id("ORGANIZATION"),
        id("IS"),
        id("LINE"),
        id("SEQUENTIAL"),
        tok(TokenKind::Period),
        kw(Keyword::Procedure),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        kw(Keyword::Stop),
        kw(Keyword::Run),
        tok(TokenKind::Period),
    ];

    let (program, diagnostics) = parse(tokens);
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    let env = program.environment_division.unwrap();
    let special = env.configuration_section.unwrap().special_names.unwrap();
    assert!(special.decimal_point_is_comma);
    let fc = &env.input_output_section.unwrap().file_controls[0];
    assert_eq!(fc.organization.as_deref(), Some("LINE SEQUENTIAL"));
}

#[test]
fn test_word_form_relational_operators() {
    let tokens = vec![
        kw(Keyword::Identification),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        id("PROGRAM-ID"),
        tok(TokenKind::Period),
        id("RELOPS"),
        tok(TokenKind::Period),
        kw(Keyword::Procedure),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        kw(Keyword::If),
        id("B"),
        id("IS"),
        id("NOT"),
        id("EQUAL"),
        id("TO"),
        tok(TokenKind::NumericLiteral("3".to_string())),
        id("AND"),
        id("C"),
        id("GREATER"),
        id("THAN"),
        id("OR"),
        id("EQUAL"),
        id("TO"),
        tok(TokenKind::NumericLiteral("4".to_string())),
        id("AND"),
        id("D"),
        id("NOT"),
        tok(TokenKind::Eq),
        tok(TokenKind::NumericLiteral("5".to_string())),
        id("AND"),
        id("A"),
        id("EQUAL"),
        tok(TokenKind::NumericLiteral("1".to_string())),
        id("OR"),
        tok(TokenKind::NumericLiteral("2".to_string())),
        kw(Keyword::Display),
        tok(TokenKind::StringLiteral("OK".to_string())),
        id("END-IF"),
        tok(TokenKind::Period),
        kw(Keyword::Stop),
        kw(Keyword::Run),
        tok(TokenKind::Period),
    ];

    let (program, diagnostics) = parse(tokens);
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    let proc = program.procedure_division.unwrap();
    assert_eq!(proc.statements.len(), 2);
}

#[test]
fn test_direct_procedure_and_section_statements() {
    let tokens = vec![
        kw(Keyword::Identification),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        id("PROGRAM-ID"),
        tok(TokenKind::Period),
        id("DIRECT"),
        tok(TokenKind::Period),
        kw(Keyword::Procedure),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        kw(Keyword::Perform),
        id("S1"),
        tok(TokenKind::Period),
        kw(Keyword::Stop),
        kw(Keyword::Run),
        tok(TokenKind::Period),
        id("S1"),
        kw(Keyword::Section),
        tok(TokenKind::Period),
        kw(Keyword::Display),
        tok(TokenKind::StringLiteral("IN-SEC".to_string())),
        tok(TokenKind::Period),
        id("S1-END"),
        tok(TokenKind::Period),
        id("EXIT"),
        tok(TokenKind::Period),
    ];

    let (program, diagnostics) = parse(tokens);
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    let proc = program.procedure_division.unwrap();
    assert_eq!(proc.statements.len(), 2);
    assert_eq!(proc.sections.len(), 1);
    assert_eq!(proc.sections[0].statements.len(), 1);
    assert_eq!(proc.sections[0].paragraphs.len(), 1);
}
