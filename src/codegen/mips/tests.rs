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
                        usage: None,
                        value: None,
                        occurs: None,
                        occurs_keys: Vec::new(),
                        indexed_by: Vec::new(),
                        redefines: None,
                        condition_names: Vec::new(),
                        children: Vec::new(),
                    }],
                }],
            }),
            working_storage_section: None,
            linkage_section: None,
        }),
        procedure_division: Some(ProcedureDivision {
            span,
            using: Vec::new(),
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

#[test]
fn initial_image_repeats_value_all_string() {
    use crate::semantic::{DataType, ItemLayout, ItemValue, PictureInfo, StorageLayout};

    let layout = StorageLayout {
        working_storage: vec![ItemLayout {
            name: "LINE".to_string(),
            level: 1,
            offset: 0,
            element_size: 5,
            occurs: None,
            size: 5,
            picture: Some(PictureInfo {
                data_type: DataType::Alphanumeric,
                size: 5,
                digits: 0,
                scale: 0,
                signed: false,
                edited: false,
                pattern: "XXXXX".to_string(),
            }),
            value: Some(ItemValue::All("AB".to_string())),
            children: Vec::new(),
        }],
        working_storage_size: 5,
        files: Vec::new(),
        linkage: Vec::new(),
    };
    assert_eq!(super::data::initial_image(&layout), b"ABABA");
}

#[test]
fn generates_linked_call_subprogram_with_linkage_and_datetime() {
    use crate::codegen::{Subprogram, collect_static_calls, generate_with_subprograms};
    use crate::lexer::lex;
    use crate::parser::parse;
    use crate::preprocess::{FsLoader, preprocess};
    use crate::semantic::analyze;
    use crate::source::{ReaderOptions, SourceMap};

    let main_src = concat!(
        "       IDENTIFICATION DIVISION.\n",
        "       PROGRAM-ID. MAINP.\n",
        "       DATA DIVISION.\n",
        "       WORKING-STORAGE SECTION.\n",
        "       01 WS-X PIC 9(3) VALUE 10.\n",
        "       01 WS-D PIC 9(8).\n",
        "       PROCEDURE DIVISION.\n",
        "           ACCEPT WS-D FROM DATE YYYYMMDD.\n",
        "           CALL 'SUBP' USING WS-X.\n",
        "           STOP RUN.\n",
    );
    let sub_src = concat!(
        "       IDENTIFICATION DIVISION.\n",
        "       PROGRAM-ID. SUBP.\n",
        "       DATA DIVISION.\n",
        "       LINKAGE SECTION.\n",
        "       01 LNK-X PIC 9(3).\n",
        "       PROCEDURE DIVISION USING LNK-X.\n",
        "           ADD 1 TO LNK-X.\n",
        "           MOVE 9 TO RETURN-CODE.\n",
        "           GOBACK.\n",
    );

    let parse_analyze = |name: &str, src: &str| {
        let mut map = SourceMap::default();
        let fid = map.add_file(name, src.to_string());
        let loader = FsLoader::default();
        let (logical, pp_diags) = preprocess(&mut map, fid, ReaderOptions::default(), &loader);
        assert!(pp_diags.is_empty());
        let (tokens, lex_diags) = lex(&logical);
        assert!(lex_diags.is_empty());
        let (prog, parse_diags) = parse(tokens);
        assert!(parse_diags.is_empty(), "parse errors: {parse_diags:?}");
        let (analyzed, sem_diags) = analyze(&prog);
        assert!(sem_diags.is_empty(), "semantic errors: {sem_diags:?}");
        analyzed
    };

    let main_analyzed = parse_analyze("main.cob", main_src);
    assert_eq!(collect_static_calls(&main_analyzed.program), vec!["SUBP"]);
    let sub_analyzed = parse_analyze("sub.cob", sub_src);
    let (asm, diags) = generate_with_subprograms(
        &main_analyzed,
        &[Subprogram {
            call_name: "SUBP".to_string(),
            analyzed: sub_analyzed,
        }],
    );
    assert!(diags.is_empty(), "codegen errors: {diags:?}");
    assert!(asm.contains("return_code: .word 0"));
    assert!(asm.contains("sub0_entry:"));
    assert!(asm.contains("sub0_lnk_0: .word 0"));
    assert!(asm.contains("jal sub0_entry"));
    assert!(asm.contains("rt_datetime:"));
}
