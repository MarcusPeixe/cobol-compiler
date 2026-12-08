use crate::parser::{
    AlternateKey, BinaryOperator, Condition, ConditionName, ConditionValue, DataDivision, DataItem,
    DisplayItem, DisplayStatement, EnvironmentDivision, EvaluateChoice, EvaluateStatement,
    EvaluateWhen, Expression, FileControl, FileDescription, FileSection, GoToStatement,
    IdentificationDivision, IfStatement, InputOutputSection, InspectStatement, IoHandlers, Literal,
    MoveStatement, Paragraph, ProcedureDivision, Program, ReadStatement, Statement,
    WorkingStorageSection,
};
use crate::source::{FileId, Span};

use super::{DataType, analyze};

fn span() -> Span {
    Span::new(FileId(0), 0, 1)
}

fn program(items: Vec<DataItem>, statements: Vec<Statement>) -> Program {
    Program {
        identification_division: IdentificationDivision {
            span: span(),
            program_id: "TEST".to_string(),
            author: None,
            installation: None,
            date_written: None,
            date_compiled: None,
            security: None,
            remarks: None,
        },
        environment_division: None,
        data_division: Some(DataDivision {
            span: span(),
            file_section: None,
            working_storage_section: Some(WorkingStorageSection {
                span: span(),
                data_items: items,
            }),
            linkage_section: None,
        }),
        procedure_division: Some(ProcedureDivision {
            span: span(),
            using: Vec::new(),
            statements: Vec::new(),
            paragraphs: vec![Paragraph {
                span: span(),
                name: "MAIN".to_string(),
                statements,
            }],
            sections: Vec::new(),
        }),
    }
}

fn data_item(name: &str, picture: &str) -> DataItem {
    DataItem {
        span: span(),
        level: 1,
        name: name.to_string(),
        picture: Some(picture.to_string()),
        usage: None,
        value: None,
        occurs: None,
        occurs_keys: Vec::new(),
        indexed_by: Vec::new(),
        redefines: None,
        condition_names: Vec::new(),
        children: Vec::new(),
    }
}

#[test]
fn declares_unique_identifiers_and_infers_picture_types() {
    let input = program(
        vec![data_item("COUNT", "9(5)"), data_item("NAME", "A(10)")],
        Vec::new(),
    );
    let (result, diagnostics) = analyze(&input);

    assert!(diagnostics.is_empty());
    assert_eq!(
        result
            .symbol_table
            .lookup("COUNT", super::Scope::Global)
            .unwrap()
            .data_type,
        DataType::Numeric
    );
    assert_eq!(
        result
            .symbol_table
            .lookup("NAME", super::Scope::Global)
            .unwrap()
            .data_type,
        DataType::Alphabetic
    );
}

#[test]
fn reports_duplicate_identifiers() {
    let input = program(
        vec![data_item("DUP", "X(4)"), data_item("DUP", "9(4)")],
        Vec::new(),
    );
    let (_, diagnostics) = analyze(&input);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, "cobol::semantic::identifier_duplicate");
}

#[test]
fn reports_undefined_paragraphs_and_identifiers() {
    let input = program(
        Vec::new(),
        vec![
            Statement::GoTo(GoToStatement {
                span: span(),
                target: "MISSING-PARAGRAPH".to_string(),
            }),
            Statement::Display(DisplayStatement {
                span: span(),
                no_advancing: false,
                items: vec![DisplayItem::Expression(Expression::Identifier(
                    "MISSING-VARIABLE".to_string(),
                    span(),
                ))],
            }),
        ],
    );
    let (_, diagnostics) = analyze(&input);

    assert_eq!(diagnostics.len(), 2);
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "cobol::semantic::undefined_paragraph")
    );
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "cobol::semantic::undefined_identifier")
    );
}

#[test]
fn reports_incompatible_move_types() {
    let input = program(
        vec![data_item("TEXT-VALUE", "A(10)"), data_item("COUNT", "9(5)")],
        vec![Statement::Move(MoveStatement {
            span: span(),
            corresponding: false,
            source: Expression::Identifier("TEXT-VALUE".to_string(), span()),
            targets: vec![Expression::Identifier("COUNT".to_string(), span())],
        })],
    );
    let (_, diagnostics) = analyze(&input);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, "cobol::semantic::move_incompatible");
}

#[test]
fn accepts_numeric_move_to_alphanumeric() {
    let input = program(
        vec![data_item("COUNT", "9(5)"), data_item("TEXT-VALUE", "X(10)")],
        vec![Statement::Move(MoveStatement {
            span: span(),
            corresponding: false,
            source: Expression::Identifier("COUNT".to_string(), span()),
            targets: vec![Expression::Identifier("TEXT-VALUE".to_string(), span())],
        })],
    );
    let (_, diagnostics) = analyze(&input);

    assert!(diagnostics.is_empty());
}

#[test]
fn reports_invalid_picture_clauses() {
    let input = program(vec![data_item("INVALID", "X(0)")], Vec::new());
    let (_, diagnostics) = analyze(&input);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, "cobol::semantic::invalid_picture");
}

#[test]
fn requires_numeric_arithmetic_operands() {
    let input = program(
        vec![data_item("TEXT-VALUE", "A(10)"), data_item("COUNT", "9(5)")],
        vec![Statement::Move(MoveStatement {
            span: span(),
            corresponding: false,
            source: Expression::BinaryOp {
                left: Box::new(Expression::Identifier("TEXT-VALUE".to_string(), span())),
                op: BinaryOperator::Add,
                right: Box::new(Expression::NumericLiteral("1".to_string(), span())),
                span: span(),
            },
            targets: vec![Expression::Identifier("COUNT".to_string(), span())],
        })],
    );
    let (_, diagnostics) = analyze(&input);

    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "cobol::semantic::numeric_operand_required")
    );
}

#[test]
fn accepts_numeric_arithmetic_operands() {
    let input = program(
        vec![data_item("LEFT-VALUE", "9(5)"), data_item("COUNT", "9(5)")],
        vec![Statement::Move(MoveStatement {
            span: span(),
            corresponding: false,
            source: Expression::BinaryOp {
                left: Box::new(Expression::Identifier("LEFT-VALUE".to_string(), span())),
                op: BinaryOperator::Add,
                right: Box::new(Expression::NumericLiteral("1".to_string(), span())),
                span: span(),
            },
            targets: vec![Expression::Identifier("COUNT".to_string(), span())],
        })],
    );
    let (_, diagnostics) = analyze(&input);

    assert!(diagnostics.is_empty());
}

#[test]
fn validates_conditions_and_nested_statements() {
    let input = program(
        vec![data_item("TEXT-VALUE", "A(10)"), data_item("COUNT", "9(5)")],
        vec![Statement::If(IfStatement {
            span: span(),
            condition: Condition::Relation {
                left: Expression::Identifier("TEXT-VALUE".to_string(), span()),
                op: BinaryOperator::Equal,
                right: Expression::Identifier("COUNT".to_string(), span()),
                span: span(),
            },
            then_statements: vec![Statement::Display(DisplayStatement {
                span: span(),
                no_advancing: false,
                items: vec![DisplayItem::Expression(Expression::Identifier(
                    "MISSING".to_string(),
                    span(),
                ))],
            })],
            else_statements: None,
        })],
    );
    let (_, diagnostics) = analyze(&input);

    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "cobol::semantic::type_mismatch")
    );
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "cobol::semantic::undefined_identifier")
    );
}

#[test]
fn validates_condition_name_conditions() {
    let mut table = data_item("FLAG", "X");
    table.occurs = Some("3".to_string());
    table.condition_names = vec![ConditionName {
        span: span(),
        name: "FLAG-SET".to_string(),
        values: vec![ConditionValue {
            first: Literal::String("Y".to_string(), span()),
            through: None,
        }],
    }];
    let condition = |name: &str, indices: Vec<Expression>| {
        Statement::If(IfStatement {
            span: span(),
            condition: Condition::ConditionName {
                name: name.to_string(),
                indices,
                span: span(),
            },
            then_statements: Vec::new(),
            else_statements: None,
        })
    };
    let one = || vec![Expression::NumericLiteral("1".to_string(), span())];
    let input = program(
        vec![table, data_item("PLAIN", "X")],
        vec![
            condition("FLAG-SET", one()),
            condition("FLAG-SET", Vec::new()),
            condition("PLAIN", Vec::new()),
        ],
    );
    let (_, diagnostics) = analyze(&input);
    let codes: Vec<_> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect();

    assert_eq!(
        codes,
        [
            "cobol::semantic::subscript_count",
            "cobol::semantic::not_a_condition_name"
        ]
    );
}

#[test]
fn validates_evaluate_also_choices() {
    let input = program(
        vec![data_item("TEXT-VALUE", "A(10)"), data_item("COUNT", "9(5)")],
        vec![Statement::Evaluate(EvaluateStatement {
            span: span(),
            subject: Expression::Identifier("COUNT".to_string(), span()),
            also_subjects: vec![Expression::Identifier("TEXT-VALUE".to_string(), span())],
            whens: vec![EvaluateWhen {
                span: span(),
                choices: vec![EvaluateChoice::Any],
                also_choices: vec![vec![EvaluateChoice::Value(Expression::NumericLiteral(
                    "1".to_string(),
                    span(),
                ))]],
                other: false,
                statements: Vec::new(),
            }],
        })],
    );
    let (_, diagnostics) = analyze(&input);

    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "cobol::semantic::type_mismatch")
    );
}

#[test]
fn reports_out_of_range_table_subscripts() {
    let mut table = data_item("TABLE", "9(2)");
    table.occurs = Some("3".to_string());
    let input = program(
        vec![table],
        vec![Statement::Display(DisplayStatement {
            span: span(),
            no_advancing: false,
            items: vec![
                DisplayItem::Expression(Expression::Subscript {
                    name: "TABLE".to_string(),
                    indices: vec![Expression::NumericLiteral("4".to_string(), span())],
                    span: span(),
                }),
                DisplayItem::Expression(Expression::Subscript {
                    name: "TABLE".to_string(),
                    indices: vec![Expression::NumericLiteral("1.5".to_string(), span())],
                    span: span(),
                }),
            ],
        })],
    );
    let (_, diagnostics) = analyze(&input);

    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| { diagnostic.code == "cobol::semantic::subscript_out_of_bounds" })
    );
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| { diagnostic.code == "cobol::semantic::invalid_subscript_value" })
    );
}

#[test]
fn validates_inspect_target_type() {
    let input = program(
        vec![data_item("COUNT", "9(3)")],
        vec![Statement::Inspect(InspectStatement {
            span: span(),
            target: Expression::Identifier("COUNT".to_string(), span()),
            tallying: Vec::new(),
            replacing: Vec::new(),
            converting: None,
        })],
    );
    let (_, diagnostics) = analyze(&input);

    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| { diagnostic.code == "cobol::semantic::invalid_operand_type" })
    );
}

#[test]
fn validates_read_key_and_into_compatibility() {
    let mut input = program(
        vec![data_item("COUNT", "9(3)")],
        vec![Statement::Read(ReadStatement {
            span: span(),
            file: ("INPUT-FILE".to_string(), span()),
            into: Some(Expression::Identifier("COUNT".to_string(), span())),
            key: Some(Expression::Identifier("BAD-KEY".to_string(), span())),
            handlers: IoHandlers::default(),
        })],
    );
    let mut record = data_item("INPUT-RECORD", "X(4)");
    record.level = 1;
    input.data_division.as_mut().unwrap().file_section = Some(FileSection {
        span: span(),
        file_descriptions: vec![FileDescription {
            span: span(),
            file_name: "INPUT-FILE".to_string(),
            clauses: Vec::new(),
            records: vec![record],
        }],
    });
    input.environment_division = Some(EnvironmentDivision {
        span: span(),
        configuration_section: None,
        input_output_section: Some(InputOutputSection {
            span: span(),
            file_controls: vec![FileControl {
                span: span(),
                file_name: "INPUT-FILE".to_string(),
                assign_to: None,
                organization: None,
                access_mode: None,
                record_key: Some(Expression::Identifier("INPUT-KEY".to_string(), span())),
                relative_key: None,
                alternate_keys: vec![AlternateKey {
                    expression: Expression::Identifier("ALT-KEY".to_string(), span()),
                    duplicates: false,
                }],
                file_status: None,
            }],
        }),
    });
    let (_, diagnostics) = analyze(&input);

    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| { diagnostic.code == "cobol::semantic::invalid_file_key" })
    );
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| { diagnostic.code == "cobol::semantic::move_incompatible" })
    );
}

#[test]
fn reports_duplicate_paragraph_names() {
    let mut input = program(Vec::new(), Vec::new());
    input
        .procedure_division
        .as_mut()
        .unwrap()
        .paragraphs
        .push(Paragraph {
            span: span(),
            name: "MAIN".to_string(),
            statements: Vec::new(),
        });
    let (_, diagnostics) = analyze(&input);

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, "cobol::semantic::identifier_duplicate");
}

#[test]
fn reports_undefined_move_source_and_target() {
    let input = program(
        Vec::new(),
        vec![Statement::Move(MoveStatement {
            span: span(),
            corresponding: false,
            source: Expression::Identifier("MISSING-SOURCE".to_string(), span()),
            targets: vec![Expression::Identifier("MISSING-TARGET".to_string(), span())],
        })],
    );
    let (_, diagnostics) = analyze(&input);

    assert_eq!(
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == "cobol::semantic::undefined_identifier")
            .count(),
        2
    );
}

#[test]
fn allows_multiple_filler_items() {
    let mut rec = data_item("REC", "");
    rec.picture = None;
    let mut f1 = data_item("FILLER", "X(2)");
    f1.level = 5;
    let mut f2 = data_item("FILLER", "9(2)");
    f2.level = 5;
    rec.children = vec![f1, f2];
    let input = program(vec![rec], Vec::new());
    let (analyzed, diagnostics) = analyze(&input);
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    assert_eq!(analyzed.layout.working_storage_size, 4);
}

#[test]
fn validates_direct_procedure_and_section_statements() {
    let mut input = program(Vec::new(), Vec::new());
    let proc = input.procedure_division.as_mut().unwrap();
    proc.paragraphs.clear();
    proc.statements.push(Statement::Display(DisplayStatement {
        span: span(),
        items: vec![DisplayItem::Expression(Expression::Identifier(
            "MISSING-TOP".to_string(),
            span(),
        ))],
        no_advancing: false,
    }));
    proc.sections.push(crate::parser::ProcedureSection {
        span: span(),
        name: "S1".to_string(),
        statements: vec![Statement::Display(DisplayStatement {
            span: span(),
            items: vec![DisplayItem::Expression(Expression::Identifier(
                "MISSING-SEC".to_string(),
                span(),
            ))],
            no_advancing: false,
        })],
        paragraphs: Vec::new(),
    });
    let (_, diagnostics) = analyze(&input);
    assert_eq!(
        diagnostics
            .iter()
            .filter(|d| d.code == "cobol::semantic::undefined_identifier")
            .count(),
        2
    );
}

#[test]
fn validates_set_condition_name_to_true_and_class_and_value_all() {
    use crate::parser::{
        ClassKind, Condition, ConditionName, ConditionValue, InitializeCategory,
        InitializeReplacing, InitializeStatement, Literal, SetKind, SetStatement,
    };

    let mut status = data_item("WS-STATUS", "X");
    status.value = Some(Literal::All("-".to_string(), span()));
    status.condition_names.push(ConditionName {
        span: span(),
        name: "ST-OK".to_string(),
        values: vec![ConditionValue {
            first: Literal::String("Y".to_string(), span()),
            through: None,
        }],
    });
    let num = data_item("WS-NUM", "9(2)");

    let input = program(
        vec![status, num],
        vec![
            Statement::Set(SetStatement {
                span: span(),
                targets: vec![Expression::Identifier("ST-OK".to_string(), span())],
                kind: SetKind::To,
                value: Expression::FigurativeConstant("TRUE".to_string(), span()),
            }),
            Statement::If(IfStatement {
                span: span(),
                condition: Condition::Class {
                    operand: Expression::Identifier("WS-STATUS".to_string(), span()),
                    class: ClassKind::Numeric,
                    negated: true,
                    span: span(),
                },
                then_statements: vec![Statement::Initialize(InitializeStatement {
                    span: span(),
                    targets: vec![Expression::Identifier("WS-NUM".to_string(), span())],
                    replacing: vec![InitializeReplacing {
                        category: InitializeCategory::Numeric,
                        value: Expression::NumericLiteral("9".to_string(), span()),
                    }],
                })],
                else_statements: None,
            }),
        ],
    );
    let (_, diagnostics) = analyze(&input);
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );

    let bad = program(
        vec![data_item("WS-PLAIN", "X")],
        vec![Statement::Set(SetStatement {
            span: span(),
            targets: vec![Expression::Identifier("WS-PLAIN".to_string(), span())],
            kind: SetKind::To,
            value: Expression::FigurativeConstant("TRUE".to_string(), span()),
        })],
    );
    let (_, bad_diags) = analyze(&bad);
    assert_eq!(bad_diags.len(), 1);
    assert_eq!(bad_diags[0].code, "cobol::semantic::not_a_condition_name");
}

#[test]
fn validates_linkage_using_and_implicit_return_code() {
    use crate::parser::{Condition, LinkageSection, MoveStatement, ProcedureDivision, Program};

    let program = Program {
        identification_division: crate::parser::IdentificationDivision {
            span: span(),
            program_id: "SUBTEST".to_string(),
            author: None,
            installation: None,
            date_written: None,
            date_compiled: None,
            security: None,
            remarks: None,
        },
        environment_division: None,
        data_division: Some(crate::parser::DataDivision {
            span: span(),
            file_section: None,
            working_storage_section: Some(crate::parser::WorkingStorageSection {
                span: span(),
                data_items: vec![data_item("WS-OUT", "9(4)")],
            }),
            linkage_section: Some(LinkageSection {
                span: span(),
                data_items: vec![data_item("LNK-ARG", "9(4)")],
            }),
        }),
        procedure_division: Some(ProcedureDivision {
            span: span(),
            using: vec!["LNK-ARG".to_string()],
            statements: vec![
                Statement::Move(MoveStatement {
                    span: span(),
                    corresponding: false,
                    source: Expression::NumericLiteral("5".to_string(), span()),
                    targets: vec![Expression::Identifier("RETURN-CODE".to_string(), span())],
                }),
                Statement::Move(MoveStatement {
                    span: span(),
                    corresponding: false,
                    source: Expression::Identifier("RETURN-CODE".to_string(), span()),
                    targets: vec![Expression::Identifier("WS-OUT".to_string(), span())],
                }),
                Statement::If(IfStatement {
                    span: span(),
                    condition: Condition::Relation {
                        left: Expression::Identifier("RETURN-CODE".to_string(), span()),
                        op: BinaryOperator::Equal,
                        right: Expression::NumericLiteral("5".to_string(), span()),
                        span: span(),
                    },
                    then_statements: vec![Statement::Goback(span())],
                    else_statements: Some(vec![Statement::ExitProgram(span())]),
                }),
            ],
            paragraphs: Vec::new(),
            sections: Vec::new(),
        }),
    };

    let (analyzed, diagnostics) = analyze(&program);
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    assert_eq!(analyzed.layout.linkage.len(), 1);
    assert!(
        analyzed
            .layout
            .resolve("LNK-ARG")
            .is_some_and(|r| r.linkage == Some(0))
    );
    assert!(
        analyzed
            .symbol_table
            .lookup_all("RETURN-CODE", crate::semantic::Scope::Global)
            .is_empty(),
        "RETURN-CODE must remain implicit and not enter the symbol table"
    );
}

#[test]
fn allows_numeric_refmod_and_wave4_intrinsics() {
    use crate::parser::{ComputeStatement, MoveStatement};

    let program = program(
        vec![
            data_item("WS-DATE", "9(8)"),
            data_item("WS-MM", "X(2)"),
            data_item("WS-CH", "X(1)"),
            data_item("WS-N", "9(6)"),
        ],
        vec![
            Statement::Move(MoveStatement {
                span: span(),
                corresponding: false,
                source: Expression::RefMod {
                    name: "WS-DATE".to_string(),
                    base: Box::new(Expression::Identifier("WS-DATE".to_string(), span())),
                    start: Box::new(Expression::NumericLiteral("5".to_string(), span())),
                    length: Some(Box::new(Expression::NumericLiteral(
                        "2".to_string(),
                        span(),
                    ))),
                    span: span(),
                },
                targets: vec![Expression::Identifier("WS-MM".to_string(), span())],
            }),
            Statement::Compute(ComputeStatement {
                span: span(),
                target: Expression::Identifier("WS-N".to_string(), span()),
                rounded: true,
                expression: Expression::BinaryOp {
                    left: Box::new(Expression::FunctionCall {
                        name: "ORD".to_string(),
                        arguments: vec![Expression::Identifier("WS-CH".to_string(), span())],
                        span: span(),
                    }),
                    op: BinaryOperator::Add,
                    right: Box::new(Expression::FunctionCall {
                        name: "INTEGER-OF-DATE".to_string(),
                        arguments: vec![Expression::Identifier("WS-DATE".to_string(), span())],
                        span: span(),
                    }),
                    span: span(),
                },
                on_size_error: Vec::new(),
                not_on_size_error: vec![Statement::ExitParagraph(span())],
            }),
        ],
    );

    let (_, diagnostics) = analyze(&program);
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
}
