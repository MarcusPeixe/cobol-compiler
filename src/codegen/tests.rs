use super::data::{encode_numeric, figurative_byte};
use crate::semantic::picture_info;

#[test]
fn encodes_numeric_values_with_scale_and_sign() {
    let info = picture_info("S9(3)V99").unwrap();
    assert_eq!(encode_numeric(&info, "12.5"), b"01250");
    assert_eq!(encode_numeric(&info, "-1.25"), b"0012u");
    assert_eq!(encode_numeric(&info, "12345"), b"34500");
}

#[test]
fn figurative_bytes() {
    assert_eq!(figurative_byte("ZEROS"), b'0');
    assert_eq!(figurative_byte("SPACES"), b' ');
    assert_eq!(figurative_byte("QUOTE"), b'"');
}

#[test]
fn expands_floating_edit_positions() {
    let info = picture_info("$$$9.99").unwrap();
    assert_eq!(super::wide::edit_shape(&info), ("$ZZ9.99".to_string(), 5));
}

#[test]
fn generates_direct_procedure_section_and_line_sequential_without_errors() {
    use crate::parser::{
        DataDivision, DataItem, EnvironmentDivision, Expression, FileControl, FileDescription,
        FileSection, IdentificationDivision, InputOutputSection, IoHandlers, OpenGroup,
        OpenStatement, PerformStatement, ProcedureDivision, ProcedureSection, Program,
        ReadStatement, Statement, WriteStatement,
    };
    use crate::semantic::analyze;
    use crate::source::{FileId, Span};

    let span = Span::new(FileId(0), 0, 1);
    let program = Program {
        identification_division: IdentificationDivision {
            span,
            program_id: "DIRECT".to_string(),
            author: None,
            installation: None,
            date_written: None,
            date_compiled: None,
            security: None,
            remarks: None,
        },
        environment_division: Some(EnvironmentDivision {
            span,
            configuration_section: None,
            input_output_section: Some(InputOutputSection {
                span,
                file_controls: vec![FileControl {
                    span,
                    file_name: "F1".to_string(),
                    assign_to: Some(Expression::StringLiteral("F1.TXT".to_string(), span)),
                    organization: Some("LINE SEQUENTIAL".to_string()),
                    access_mode: None,
                    record_key: None,
                    relative_key: None,
                    alternate_keys: Vec::new(),
                    file_status: None,
                }],
            }),
        }),
        data_division: Some(DataDivision {
            span,
            file_section: Some(FileSection {
                span,
                file_descriptions: vec![FileDescription {
                    span,
                    file_name: "F1".to_string(),
                    clauses: Vec::new(),
                    records: vec![DataItem {
                        span,
                        level: 1,
                        name: "REC".to_string(),
                        picture: Some("X(10)".to_string()),
                        value: None,
                        occurs: None,
                        indexed_by: Vec::new(),
                        redefines: None,
                        condition_names: Vec::new(),
                        children: Vec::new(),
                    }],
                }],
            }),
            working_storage_section: None,
        }),
        procedure_division: Some(ProcedureDivision {
            span,
            statements: vec![
                Statement::Perform(PerformStatement::ProcedureName("S1".to_string(), span)),
                Statement::StopRun(span),
            ],
            paragraphs: Vec::new(),
            sections: vec![ProcedureSection {
                span,
                name: "S1".to_string(),
                statements: vec![
                    Statement::Open(OpenStatement {
                        span,
                        groups: vec![OpenGroup {
                            mode: "OUTPUT".to_string(),
                            files: vec![("F1".to_string(), span)],
                        }],
                    }),
                    Statement::Write(WriteStatement {
                        span,
                        record: Expression::Identifier("REC".to_string(), span),
                        from: None,
                        advancing: None,
                        handlers: IoHandlers::default(),
                    }),
                    Statement::Read(ReadStatement {
                        span,
                        file: ("F1".to_string(), span),
                        into: None,
                        key: None,
                        handlers: IoHandlers::default(),
                    }),
                ],
                paragraphs: Vec::new(),
            }],
        }),
    };

    let (analyzed, sem_diags) = analyze(&program);
    assert!(sem_diags.is_empty(), "semantic errors: {sem_diags:?}");
    let (asm, cg_diags) = super::generate(&analyzed);
    assert!(cg_diags.is_empty(), "codegen errors: {cg_diags:?}");
    assert!(asm.contains("sec_0_S1:"));
    assert!(asm.contains("line_read_loop"));
}
