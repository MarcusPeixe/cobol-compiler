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

fn tok_at(kind: TokenKind, start: usize, end: usize) -> Token {
    Token {
        kind,
        span: Span::new(FileId(0), start, end),
    }
}

#[test]
fn test_wave2_parser_constructs() {
    let tokens = vec![
        kw(Keyword::Identification),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        id("PROGRAM-ID"),
        tok(TokenKind::Period),
        id("WAVE2"),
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
        kw(Keyword::Data),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        id("WORKING-STORAGE"),
        kw(Keyword::Section),
        tok(TokenKind::Period),
        tok(TokenKind::NumericLiteral("01".to_string())),
        id("WS-D"),
        tok(TokenKind::Picture),
        tok(TokenKind::PictureString("X(4)".to_string())),
        id("VALUE"),
        id("ALL"),
        tok(TokenKind::StringLiteral("-".to_string())),
        tok(TokenKind::Period),
        tok(TokenKind::NumericLiteral("01".to_string())),
        id("WS-N"),
        tok(TokenKind::Picture),
        tok(TokenKind::PictureString("99V99".to_string())),
        id("COMP-3"),
        id("VALUE"),
        tok_at(TokenKind::NumericLiteral("5".to_string()), 0, 1),
        tok_at(TokenKind::Comma, 1, 2),
        tok_at(TokenKind::NumericLiteral("37".to_string()), 2, 4),
        tok(TokenKind::Period),
        tok(TokenKind::NumericLiteral("01".to_string())),
        id("WS-TBL"),
        tok(TokenKind::Period),
        tok(TokenKind::NumericLiteral("05".to_string())),
        id("WS-ROW"),
        id("OCCURS"),
        tok(TokenKind::NumericLiteral("3".to_string())),
        id("TIMES"),
        id("ASCENDING"),
        id("KEY"),
        id("IS"),
        id("WS-K"),
        id("INDEXED"),
        id("BY"),
        id("IDX"),
        tok(TokenKind::Period),
        tok(TokenKind::NumericLiteral("10".to_string())),
        id("WS-K"),
        tok(TokenKind::Picture),
        tok(TokenKind::PictureString("99".to_string())),
        id("COMP"),
        tok(TokenKind::Period),
        kw(Keyword::Procedure),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        kw(Keyword::If),
        tok(TokenKind::LParen),
        tok(TokenKind::LParen),
        id("WS-N"),
        id("IS"),
        id("NUMERIC"),
        tok(TokenKind::RParen),
        id("OR"),
        tok(TokenKind::LParen),
        id("WS-D"),
        id("IS"),
        id("NOT"),
        id("ALPHABETIC"),
        tok(TokenKind::RParen),
        tok(TokenKind::RParen),
        id("THEN"),
        id("EXIT"),
        kw(Keyword::Perform),
        id("CYCLE"),
        id("END-IF"),
        tok(TokenKind::Period),
        id("COMPUTE"),
        id("WS-N"),
        tok(TokenKind::Eq),
        id("LENGTH"),
        id("OF"),
        id("WS-D"),
        tok(TokenKind::Plus),
        tok_at(TokenKind::NumericLiteral("1".to_string()), 10, 11),
        tok_at(TokenKind::Comma, 11, 12),
        tok_at(TokenKind::NumericLiteral("5".to_string()), 12, 13),
        tok(TokenKind::Period),
        id("CALL"),
        tok(TokenKind::StringLiteral("SUB".to_string())),
        id("USING"),
        tok_at(TokenKind::NumericLiteral("5".to_string()), 20, 21),
        tok_at(TokenKind::Comma, 21, 22),
        tok_at(TokenKind::NumericLiteral("37".to_string()), 23, 25),
        tok(TokenKind::Period),
        id("CALL"),
        tok(TokenKind::StringLiteral("SUB".to_string())),
        id("USING"),
        id("WS-D"),
        kw(Keyword::Move),
        tok(TokenKind::NumericLiteral("1".to_string())),
        id("TO"),
        id("WS-N"),
        tok(TokenKind::Period),
        id("INITIALIZE"),
        id("WS-D"),
        id("REPLACING"),
        id("ALPHANUMERIC"),
        id("BY"),
        tok(TokenKind::StringLiteral("*".to_string())),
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
    let ws = program
        .data_division
        .unwrap()
        .working_storage_section
        .unwrap();
    assert!(matches!(ws.data_items[0].value, Some(Literal::All(ref s, _)) if s == "-"));
    assert_eq!(ws.data_items[1].usage.as_deref(), Some("COMP-3"));
    assert!(matches!(ws.data_items[1].value, Some(Literal::Numeric(ref n, _)) if n == "5.37"));
    assert_eq!(
        ws.data_items[2].children[0].occurs_keys[0].keys,
        vec!["WS-K"]
    );
    let proc = program.procedure_division.unwrap();
    assert_eq!(proc.statements.len(), 7);
    assert!(matches!(
        &proc.statements[1],
        Statement::Compute(c) if matches!(&c.expression, Expression::BinaryOp {
            left,
            right,
            ..
        } if matches!(&**left, Expression::FunctionCall { name, .. } if name == "LENGTH")
            && matches!(&**right, Expression::NumericLiteral(n, _) if n == "1.5"))
    ));
    assert!(matches!(
        &proc.statements[2],
        Statement::Call(c) if c.using.len() == 2
            && matches!(&c.using[0].expression, Expression::NumericLiteral(a, _) if a == "5")
            && matches!(&c.using[1].expression, Expression::NumericLiteral(b, _) if b == "37")
    ));
}

#[test]
fn parses_linkage_using_goback_exit_program_and_accept_from() {
    let tokens = vec![
        kw(Keyword::Identification),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        id("PROGRAM-ID"),
        tok(TokenKind::Period),
        id("SUB"),
        tok(TokenKind::Period),
        kw(Keyword::Data),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        id("LINKAGE"),
        kw(Keyword::Section),
        tok(TokenKind::Period),
        tok(TokenKind::NumericLiteral("01".to_string())),
        id("LNK-A"),
        tok(TokenKind::Picture),
        tok(TokenKind::PictureString("X(4)".to_string())),
        tok(TokenKind::Period),
        kw(Keyword::Procedure),
        kw(Keyword::Division),
        id("USING"),
        id("BY"),
        id("REFERENCE"),
        id("LNK-A"),
        tok(TokenKind::Period),
        kw(Keyword::Accept),
        id("LNK-A"),
        id("FROM"),
        id("DATE"),
        id("YYYYMMDD"),
        tok(TokenKind::Period),
        kw(Keyword::Accept),
        id("LNK-A"),
        id("FROM"),
        id("DAY-OF-WEEK"),
        tok(TokenKind::Period),
        kw(Keyword::Accept),
        id("LNK-A"),
        id("FROM"),
        id("TIME"),
        tok(TokenKind::Period),
        id("EXIT"),
        id("PROGRAM"),
        tok(TokenKind::Period),
        id("GOBACK"),
        tok(TokenKind::Period),
    ];

    let (program, diagnostics) = parse(tokens);
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    let linkage = program.data_division.unwrap().linkage_section.unwrap();
    assert_eq!(linkage.data_items.len(), 1);
    assert_eq!(linkage.data_items[0].name, "LNK-A");

    let proc = program.procedure_division.unwrap();
    assert_eq!(proc.using, vec!["LNK-A"]);
    assert_eq!(proc.statements.len(), 5);
    assert!(matches!(
        &proc.statements[0],
        Statement::Accept(AcceptStatement {
            from: Some(AcceptFrom::DateYyyyMmDd),
            ..
        })
    ));
    assert!(matches!(
        &proc.statements[1],
        Statement::Accept(AcceptStatement {
            from: Some(AcceptFrom::DayOfWeek),
            ..
        })
    ));
    assert!(matches!(
        &proc.statements[2],
        Statement::Accept(AcceptStatement {
            from: Some(AcceptFrom::Time),
            ..
        })
    ));
    assert!(matches!(&proc.statements[3], Statement::ExitProgram(_)));
    assert!(matches!(&proc.statements[4], Statement::Goback(_)));
}

#[test]
fn parses_wave4_statements_and_evaluate_shorthands() {
    let tokens = vec![
        kw(Keyword::Identification),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        id("PROGRAM-ID"),
        tok(TokenKind::Period),
        id("W4"),
        tok(TokenKind::Period),
        kw(Keyword::Procedure),
        kw(Keyword::Division),
        tok(TokenKind::Period),
        kw(Keyword::Move),
        id("CORR"),
        id("G1"),
        id("TO"),
        id("G2"),
        tok(TokenKind::Period),
        id("COMPUTE"),
        id("WS-A"),
        id("ROUNDED"),
        tok(TokenKind::Eq),
        id("WS-B"),
        id("NOT"),
        id("ON"),
        id("SIZE"),
        id("ERROR"),
        kw(Keyword::Display),
        tok(TokenKind::StringLiteral("OK".to_string())),
        id("END-COMPUTE"),
        tok(TokenKind::Period),
        id("EVALUATE"),
        id("WS-A"),
        id("WHEN"),
        id("LESS"),
        tok(TokenKind::NumericLiteral("18".to_string())),
        kw(Keyword::Move),
        tok(TokenKind::NumericLiteral("1".to_string())),
        id("TO"),
        id("WS-B"),
        id("WHEN"),
        id("IS"),
        id("NOT"),
        id("NUMERIC"),
        id("EXIT"),
        id("PARAGRAPH"),
        id("END-EVALUATE"),
        tok(TokenKind::Period),
    ];

    let (program, diagnostics) = parse(tokens);
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    let stmts = program.procedure_division.unwrap().statements;
    assert_eq!(stmts.len(), 3);
    assert!(matches!(&stmts[0], Statement::Move(m) if m.corresponding));
    assert!(matches!(
        &stmts[1],
        Statement::Compute(c) if c.rounded && c.on_size_error.is_empty() && c.not_on_size_error.len() == 1
    ));
    assert!(matches!(
        &stmts[2],
        Statement::Evaluate(e) if matches!(
            &e.whens[0].choices[0],
            EvaluateChoice::Condition(Condition::Relation { op: BinaryOperator::LessThan, .. })
        ) && matches!(
            &e.whens[1].choices[0],
            EvaluateChoice::Condition(Condition::Class { class: ClassKind::Numeric, negated: true, .. })
        ) && matches!(&e.whens[1].statements[0], Statement::ExitParagraph(_))
    ));
}
