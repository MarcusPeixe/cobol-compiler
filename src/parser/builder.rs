use std::collections::HashSet;

use crate::diagnostics::Diagnostic;
use crate::lexer::{Keyword, Token, TokenKind};
use crate::source::Span;

use super::ast::*;
use super::errors::ParseError;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    diagnostics: Vec<Diagnostic>,
    /// Level-88 names declared so far, used to tell a condition-name from
    /// the object of an abbreviated relation such as `A = 1 OR B`.
    condition_names: HashSet<String>,
    /// Set by `SPECIAL-NAMES. DECIMAL-POINT IS COMMA.`
    decimal_point_is_comma: bool,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            diagnostics: Vec::new(),
            condition_names: HashSet::new(),
            decimal_point_is_comma: false,
        }
    }

    fn parse_function_call(&mut self, start: Span) -> Result<Expression, ParseError> {
        self.advance();
        let (name, _) = self.expect_identifier()?;
        if !self
            .current_token()
            .is_some_and(|token| matches!(token.kind, TokenKind::LParen))
        {
            return Err(ParseError::InvalidStatement);
        }
        self.advance();

        let mut arguments = Vec::new();
        while !self
            .current_token()
            .is_none_or(|token| matches!(token.kind, TokenKind::RParen))
        {
            arguments.push(self.parse_expression()?);
            if self
                .current_token()
                .is_some_and(|token| matches!(token.kind, TokenKind::Comma))
            {
                self.advance();
            } else {
                break;
            }
        }

        let end = if let Some(token) = self.current_token()
            && matches!(token.kind, TokenKind::RParen)
        {
            let end = token.span.end;
            self.advance();
            end
        } else {
            return Err(ParseError::InvalidStatement);
        };
        Ok(Expression::FunctionCall {
            name,
            arguments,
            span: Span::new(start.file, start.start, end),
        })
    }

    fn is_expression_start(&self) -> bool {
        self.current_token().is_some_and(|token| {
            matches!(
                token.kind,
                TokenKind::Identifier(_)
                    | TokenKind::NumericLiteral(_)
                    | TokenKind::StringLiteral(_)
                    | TokenKind::LParen
                    | TokenKind::Plus
                    | TokenKind::Minus
            )
        })
    }

    fn current_token(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn advance(&mut self) {
        self.pos += 1;
    }

    fn expect_keyword(&mut self, keyword: Keyword) -> Result<Token, ParseError> {
        if let Some(token) = self.current_token()
            && matches!(&token.kind, TokenKind::Keyword(k) if *k == keyword)
        {
            let result = token.clone();
            self.advance();
            return Ok(result);
        }
        Err(ParseError::unexpected_token(
            keyword.as_str(),
            &self
                .current_token()
                .map(|t| t.kind.clone())
                .unwrap_or(TokenKind::Period),
        ))
    }

    fn expect_period(&mut self) -> Result<Span, ParseError> {
        if let Some(token) = self.current_token()
            && matches!(token.kind, TokenKind::Period)
        {
            let span = token.span;
            self.advance();
            return Ok(span);
        }
        Err(ParseError::MissingPeriod {
            context: "statement".to_string(),
        })
    }

    fn expect_identifier(&mut self) -> Result<(String, Span), ParseError> {
        if let Some(token) = self.current_token()
            && let TokenKind::Identifier(name) = &token.kind
        {
            let result = (name.clone(), token.span);
            self.advance();
            return Ok(result);
        }
        Err(ParseError::unexpected_token(
            "identifier",
            &self
                .current_token()
                .map(|t| t.kind.clone())
                .unwrap_or(TokenKind::Period),
        ))
    }

    fn consume_identifier(&mut self) -> Option<(String, Span)> {
        if let Some(token) = self.current_token()
            && let TokenKind::Identifier(name) = &token.kind
        {
            let result = (name.clone(), token.span);
            self.advance();
            return Some(result);
        }
        None
    }

    fn consume_comment_entry(&mut self) -> Option<String> {
        if let Some(token) = self.current_token()
            && let TokenKind::CommentEntry(text) = &token.kind
        {
            let result = text.clone();
            self.advance();
            return Some(result);
        }
        None
    }

    pub fn parse(mut self) -> (Program, Vec<Diagnostic>) {
        match self.parse_program() {
            Ok(program) => (program, self.diagnostics),
            Err(e) => {
                self.report_parse_error(self.pos, e.to_string());
                // Return minimal program
                (
                    Program {
                        identification_division: IdentificationDivision {
                            span: Span::new(crate::source::FileId(0), 0, 0),
                            program_id: "UNKNOWN".to_string(),
                            author: None,
                            installation: None,
                            date_written: None,
                            date_compiled: None,
                            security: None,
                            remarks: None,
                        },
                        environment_division: None,
                        data_division: None,
                        procedure_division: None,
                    },
                    self.diagnostics,
                )
            }
        }
    }

    fn parse_program(&mut self) -> Result<Program, ParseError> {
        let identification_division = self.parse_identification_division()?;
        let environment_start = self.pos;
        let environment_division = self.try_parse_environment_division();
        if environment_division.is_some() {
            self.recover_to_next_division(true, "ENVIRONMENT DIVISION");
        } else if self.pos != environment_start {
            self.report_unsupported(environment_start, "malformed ENVIRONMENT DIVISION");
            self.recover_to_next_division(true, "ENVIRONMENT DIVISION");
        }

        let data_start = self.pos;
        let data_division = self.try_parse_data_division();
        if data_division.is_some() {
            self.recover_to_next_division(false, "DATA DIVISION");
        } else if self.pos != data_start {
            self.report_unsupported(data_start, "malformed DATA DIVISION");
            self.recover_to_next_division(false, "DATA DIVISION");
        }

        let procedure_start = self.pos;
        let procedure_division = self.try_parse_procedure_division();
        if procedure_division.is_none() {
            if self.pos != procedure_start {
                self.report_unsupported(self.pos, "malformed PROCEDURE DIVISION");
                self.recover_to_end_program();
            } else {
                self.report_parse_error(self.pos, "missing mandatory PROCEDURE DIVISION");
            }
        }
        self.try_parse_end_program();
        if self.current_token().is_some() {
            self.report_unsupported(self.pos, "trailing top-level syntax");
            while self.current_token().is_some() {
                self.advance();
            }
        }

        Ok(Program {
            identification_division,
            environment_division,
            data_division,
            procedure_division,
        })
    }

    fn report_parse_error(&mut self, position: usize, message: impl Into<String>) {
        let diagnostic = Diagnostic::error("cobol::parser::parse_error", message);
        self.diagnostics.push(
            self.tokens
                .get(position)
                .map_or(diagnostic.clone(), |token| diagnostic.with_span(token.span)),
        );
    }

    fn report_unsupported(&mut self, position: usize, context: &str) {
        let Some(token) = self.tokens.get(position) else {
            return;
        };
        self.diagnostics.push(
            Diagnostic::error(
                "cobol::parser::unsupported_syntax",
                format!("unsupported or unparsed {context}: {}", token.kind),
            )
            .with_span(token.span)
            .with_label("skipped while recovering"),
        );
    }

    fn recover_to_next_division(&mut self, allow_data: bool, context: &str) {
        if self.at_next_major_division(allow_data) {
            return;
        }
        self.report_unsupported(self.pos, context);
        while self.current_token().is_some() && !self.at_next_major_division(allow_data) {
            self.advance();
        }
    }

    fn at_next_major_division(&self, allow_data: bool) -> bool {
        self.current_token().is_none()
            || (allow_data && self.is_keyword_at(Keyword::Data))
            || self.is_keyword_at(Keyword::Procedure)
            || self.is_end_program_start()
    }

    fn recover_to_working_storage(&mut self, report: bool) {
        if self.current_token().is_none()
            || self.is_identifier_at("WORKING-STORAGE")
            || self.is_identifier_at("LINKAGE")
            || self.is_keyword_at(Keyword::Procedure)
            || self.is_end_program_start()
        {
            return;
        }

        if report {
            self.report_unsupported(self.pos, "DATA DIVISION syntax before WORKING-STORAGE");
        }
        while self.current_token().is_some()
            && !self.is_identifier_at("WORKING-STORAGE")
            && !self.is_identifier_at("LINKAGE")
            && !self.is_keyword_at(Keyword::Procedure)
            && !self.is_end_program_start()
        {
            self.advance();
        }
    }

    fn is_end_program_start(&self) -> bool {
        self.is_identifier_at("END")
            && self.tokens.get(self.pos + 1).is_some_and(
                |token| matches!(&token.kind, TokenKind::Identifier(name) if name == "PROGRAM"),
            )
    }

    fn try_parse_end_program(&mut self) {
        if !self.is_end_program_start() {
            return;
        }
        let start = self.pos;
        self.advance();
        self.advance();
        if self.is_identifier_at_next() {
            self.advance();
        } else {
            self.report_parse_error(start, "expected program name after END PROGRAM");
        }
        if self
            .current_token()
            .is_some_and(|token| matches!(token.kind, TokenKind::Period))
        {
            self.advance();
        } else {
            self.report_parse_error(start, "expected period after END PROGRAM");
        }
    }

    fn recover_to_end_program(&mut self) {
        while self.current_token().is_some() && !self.is_end_program_start() {
            self.advance();
        }
    }

    fn parse_identification_division(&mut self) -> Result<IdentificationDivision, ParseError> {
        let div_start = self.expect_keyword(Keyword::Identification)?;
        self.expect_keyword(Keyword::Division)?;
        self.expect_period()?;

        let (program_id_word, _) = self
            .consume_identifier()
            .ok_or(ParseError::MissingProgramId)?;

        let program_id = if program_id_word == "PROGRAM-ID" {
            self.expect_period()?;
            let (name, _) = self.expect_identifier()?;
            self.expect_period()?;
            name
        } else {
            self.expect_period()?;
            program_id_word
        };

        let mut author = None;
        let mut installation = None;
        let mut date_written = None;
        let mut date_compiled = None;
        let mut security = None;
        let mut remarks = None;

        // Parse optional comment entries
        while let Some((word, _)) = self.consume_identifier() {
            match word.as_str() {
                "AUTHOR" => {
                    self.expect_period()?;
                    author = self.consume_comment_entry();
                    self.expect_period()?;
                }
                "INSTALLATION" => {
                    self.expect_period()?;
                    installation = self.consume_comment_entry();
                    self.expect_period()?;
                }
                "DATE-WRITTEN" => {
                    self.expect_period()?;
                    date_written = self.consume_comment_entry();
                    self.expect_period()?;
                }
                "DATE-COMPILED" => {
                    self.expect_period()?;
                    date_compiled = self.consume_comment_entry();
                    self.expect_period()?;
                }
                "SECURITY" => {
                    self.expect_period()?;
                    security = self.consume_comment_entry();
                    self.expect_period()?;
                }
                "REMARKS" => {
                    self.expect_period()?;
                    remarks = self.consume_comment_entry();
                    self.expect_period()?;
                }
                _ => {
                    break;
                }
            }
        }

        Ok(IdentificationDivision {
            span: div_start.span,
            program_id,
            author,
            installation,
            date_written,
            date_compiled,
            security,
            remarks,
        })
    }

    fn try_parse_environment_division(&mut self) -> Option<EnvironmentDivision> {
        if !self.is_keyword_at(Keyword::Environment) {
            return None;
        }

        let div_start = self.current_token()?.span;
        self.advance();
        self.expect_keyword(Keyword::Division).ok()?;
        let mut using = Vec::new();
        if self.consume_identifier_matching("USING") {
            while let Some(token) = self.current_token() {
                match &token.kind {
                    TokenKind::Period => break,
                    TokenKind::Comma => {
                        self.advance();
                    }
                    _ => {
                        self.consume_identifier_matching("BY");
                        let _ = self.consume_identifier_matching("REFERENCE")
                            || self.consume_identifier_matching("VALUE");
                        if let Some((name, _)) = self.consume_identifier() {
                            using.push(name);
                        } else {
                            break;
                        }
                    }
                }
            }
        }
        self.expect_period().ok()?;

        let configuration_start = self.pos;
        let configuration_section = self.try_parse_configuration_section();
        if configuration_section.is_none() && self.pos != configuration_start {
            self.report_unsupported(configuration_start, "malformed CONFIGURATION SECTION");
        }
        let input_output_start = self.pos;
        let input_output_section = self.try_parse_input_output_section();
        if input_output_section.is_none() && self.pos != input_output_start {
            self.report_unsupported(input_output_start, "malformed INPUT-OUTPUT SECTION");
        }

        Some(EnvironmentDivision {
            span: div_start,
            configuration_section,
            input_output_section,
        })
    }

    fn try_parse_configuration_section(&mut self) -> Option<ConfigurationSection> {
        if !self.is_identifier_at("CONFIGURATION") {
            return None;
        }

        let span = self.current_token()?.span;
        self.advance();
        self.expect_keyword(Keyword::Section).ok()?;
        self.expect_period().ok()?;

        let mut section = ConfigurationSection {
            span,
            source_computer: None,
            object_computer: None,
            special_names: None,
        };
        while self.is_identifier_at("SOURCE-COMPUTER")
            || self.is_identifier_at("OBJECT-COMPUTER")
            || self.is_identifier_at("SPECIAL-NAMES")
        {
            if self.is_identifier_at("SPECIAL-NAMES") {
                let clause_span = self.current_token()?.span;
                self.advance();
                self.expect_period().ok()?;
                let mut clauses = Vec::new();
                let mut tokens = Vec::new();
                while self.current_token().is_some_and(|token| {
                    !matches!(token.kind, TokenKind::Period)
                        && !self.is_identifier_at("SOURCE-COMPUTER")
                        && !self.is_identifier_at("OBJECT-COMPUTER")
                        && !self.is_identifier_at("SPECIAL-NAMES")
                        && !self.is_identifier_at("INPUT-OUTPUT")
                        && !self.is_keyword_at(Keyword::Data)
                        && !self.is_keyword_at(Keyword::Procedure)
                }) {
                    let token = self.current_token()?.clone();
                    clauses.push(token.kind.to_string());
                    tokens.push(token);
                    self.advance();
                }
                if self
                    .current_token()
                    .is_some_and(|token| matches!(token.kind, TokenKind::Period))
                {
                    self.advance();
                }
                let decimal_point_is_comma = has_decimal_point_is_comma(&tokens);
                if decimal_point_is_comma {
                    self.decimal_point_is_comma = true;
                }
                section.special_names = Some(SpecialNames {
                    span: clause_span,
                    decimal_point_is_comma,
                    clauses,
                });
                continue;
            }
            let source = self.is_identifier_at("SOURCE-COMPUTER");
            let clause_span = self.current_token()?.span;
            self.advance();
            self.expect_period().ok()?;
            let (name, _) = self.expect_identifier().ok()?;
            let mut clauses = Vec::new();
            if self
                .current_token()
                .is_some_and(|token| matches!(token.kind, TokenKind::Period))
            {
                self.advance();
            }
            while self.current_token().is_some_and(|token| {
                !matches!(token.kind, TokenKind::Period)
                    && !self.is_identifier_at("SOURCE-COMPUTER")
                    && !self.is_identifier_at("OBJECT-COMPUTER")
                    && !self.is_identifier_at("SPECIAL-NAMES")
                    && !self.is_identifier_at("INPUT-OUTPUT")
                    && !self.is_keyword_at(Keyword::Data)
                    && !self.is_keyword_at(Keyword::Procedure)
            }) {
                let token = self.current_token()?.clone();
                clauses.push(token.kind.to_string());
                self.advance();
            }
            if self
                .current_token()
                .is_some_and(|token| matches!(token.kind, TokenKind::Period))
            {
                self.advance();
            }
            let description = ComputerDescription {
                span: clause_span,
                name,
                clauses,
            };
            if source {
                section.source_computer = Some(description);
            } else {
                section.object_computer = Some(description);
            }
        }
        Some(section)
    }

    fn try_parse_input_output_section(&mut self) -> Option<InputOutputSection> {
        if !self.is_identifier_at("INPUT-OUTPUT") {
            return None;
        }

        let span = self.current_token()?.span;
        self.advance();
        self.expect_keyword(Keyword::Section).ok()?;
        self.expect_period().ok()?;

        let mut file_controls = Vec::new();
        if self.is_identifier_at("FILE-CONTROL") {
            self.advance();
            self.expect_period().ok()?;
            while self.is_identifier_at("SELECT") {
                file_controls.push(self.parse_file_control()?);
            }
        }

        Some(InputOutputSection {
            span,
            file_controls,
        })
    }

    fn parse_file_control(&mut self) -> Option<FileControl> {
        let span = self.current_token()?.span;
        self.advance();
        let (file_name, _) = self.consume_identifier()?;
        let mut entry = FileControl {
            span,
            file_name,
            assign_to: None,
            organization: None,
            access_mode: None,
            record_key: None,
            relative_key: None,
            alternate_keys: Vec::new(),
            file_status: None,
        };

        loop {
            self.current_token()?;
            if self.consume_identifier_matching("ASSIGN") {
                self.consume_identifier_matching("TO");
                entry.assign_to = self.parse_primary_expression().ok();
            } else if self.consume_identifier_matching("ORGANIZATION") {
                self.consume_identifier_matching("IS");
                if let Some((word, _)) = self.consume_identifier() {
                    if word == "LINE" && self.consume_identifier_matching("SEQUENTIAL") {
                        entry.organization = Some("LINE SEQUENTIAL".to_string());
                    } else if word == "RECORD" && self.consume_identifier_matching("SEQUENTIAL") {
                        entry.organization = Some("SEQUENTIAL".to_string());
                    } else {
                        entry.organization = Some(word);
                    }
                }
            } else if self.consume_identifier_matching("ACCESS") {
                self.consume_identifier_matching("MODE");
                self.consume_identifier_matching("IS");
                entry.access_mode = self.consume_identifier().map(|(word, _)| word);
            } else if self.consume_identifier_matching("RECORD") {
                self.consume_identifier_matching("KEY");
                self.consume_identifier_matching("IS");
                entry.record_key = self.parse_primary_expression().ok();
            } else if self.consume_identifier_matching("RELATIVE") {
                self.consume_identifier_matching("KEY");
                self.consume_identifier_matching("IS");
                entry.relative_key = self.parse_primary_expression().ok();
            } else if self.consume_identifier_matching("ALTERNATE") {
                self.consume_identifier_matching("RECORD");
                self.consume_identifier_matching("KEY");
                self.consume_identifier_matching("IS");
                if let Ok(expression) = self.parse_primary_expression() {
                    let duplicates = self.consume_identifier_matching("WITH")
                        && self.consume_identifier_matching("DUPLICATES");
                    entry.alternate_keys.push(AlternateKey {
                        expression,
                        duplicates,
                    });
                }
            } else if self.consume_identifier_matching("FILE") {
                self.consume_identifier_matching("STATUS");
                self.consume_identifier_matching("IS");
                entry.file_status = self.parse_primary_expression().ok();
            } else {
                break;
            }
        }
        self.expect_period().ok()?;
        Some(entry)
    }

    fn try_parse_data_division(&mut self) -> Option<DataDivision> {
        if !self.is_keyword_at(Keyword::Data) {
            return None;
        }

        let div_start = self.current_token()?.span;
        self.advance();
        self.expect_keyword(Keyword::Division).ok()?;
        let mut using = Vec::new();
        if self.consume_identifier_matching("USING") {
            while let Some(token) = self.current_token() {
                match &token.kind {
                    TokenKind::Period => break,
                    TokenKind::Comma => {
                        self.advance();
                    }
                    _ => {
                        self.consume_identifier_matching("BY");
                        let _ = self.consume_identifier_matching("REFERENCE")
                            || self.consume_identifier_matching("VALUE");
                        if let Some((name, _)) = self.consume_identifier() {
                            using.push(name);
                        } else {
                            break;
                        }
                    }
                }
            }
        }
        self.expect_period().ok()?;

        let file_section_start = self.pos;
        let file_section = self.try_parse_file_section();
        let file_section_failed = file_section.is_none() && self.pos != file_section_start;
        if file_section_failed {
            self.report_unsupported(file_section_start, "malformed FILE SECTION");
        }
        self.recover_to_working_storage(!file_section_failed);
        let working_storage_start = self.pos;
        let working_storage_section = self.try_parse_working_storage_section();
        if working_storage_section.is_none() && self.pos != working_storage_start {
            self.report_unsupported(working_storage_start, "malformed WORKING-STORAGE SECTION");
        }
        let linkage_start = self.pos;
        let linkage_section = self.try_parse_linkage_section();
        if linkage_section.is_none() && self.pos != linkage_start {
            self.report_unsupported(linkage_start, "malformed LINKAGE SECTION");
        }

        Some(DataDivision {
            span: div_start,
            file_section,
            working_storage_section,
            linkage_section,
        })
    }

    fn try_parse_file_section(&mut self) -> Option<FileSection> {
        if !self.is_identifier_at("FILE") {
            return None;
        }

        let span = self.current_token()?.span;
        self.advance();
        self.expect_keyword(Keyword::Section).ok()?;
        self.expect_period().ok()?;

        let mut file_descriptions = Vec::new();
        while self.is_identifier_at("FD") {
            self.advance();
            if let Ok((file_name, name_span)) = self.expect_identifier() {
                let clauses = self.parse_file_clauses();
                self.expect_period().ok()?;
                let records = self.parse_data_items();
                file_descriptions.push(FileDescription {
                    span: name_span,
                    file_name,
                    clauses,
                    records,
                });
            }
        }

        Some(FileSection {
            span,
            file_descriptions,
        })
    }

    fn parse_file_clauses(&mut self) -> Vec<FileClause> {
        let mut clauses = Vec::new();
        loop {
            let is_block = self.is_identifier_at("BLOCK");
            if !is_block && !self.is_identifier_at("RECORD") {
                break;
            }
            let span = self.tokens[self.pos].span;
            self.advance();
            self.consume_identifier_matching("CONTAINS");
            let mut size = String::new();
            while let Some(TokenKind::NumericLiteral(number)) =
                self.current_token().map(|token| &token.kind)
            {
                size.push_str(number);
                self.advance();
                if self.consume_identifier_matching("TO") {
                    size.push_str(" TO ");
                }
            }
            for unit in ["RECORDS", "RECORD", "CHARACTERS"] {
                if self.consume_identifier_matching(unit) {
                    break;
                }
            }
            clauses.push(if is_block {
                FileClause::BlockContains(size, span)
            } else {
                FileClause::RecordContains(size, span)
            });
        }
        clauses
    }

    fn try_parse_working_storage_section(&mut self) -> Option<WorkingStorageSection> {
        if !self.is_identifier_at("WORKING-STORAGE") {
            return None;
        }

        let span = self.current_token()?.span;
        self.advance();
        self.expect_keyword(Keyword::Section).ok()?;
        self.expect_period().ok()?;

        let data_items = self.parse_data_items();

        Some(WorkingStorageSection { span, data_items })
    }

    fn try_parse_linkage_section(&mut self) -> Option<LinkageSection> {
        if !self.is_identifier_at("LINKAGE") {
            return None;
        }

        let span = self.current_token()?.span;
        self.advance();
        self.expect_keyword(Keyword::Section).ok()?;
        self.expect_period().ok()?;

        let data_items = self.parse_data_items();

        Some(LinkageSection { span, data_items })
    }

    fn parse_data_items(&mut self) -> Vec<DataItem> {
        let mut items = Vec::new();
        while let Some(item) = self.try_parse_data_item(0) {
            items.push(item);
        }
        items
    }

    fn try_parse_data_item(&mut self, parent_level: u8) -> Option<DataItem> {
        if !self.is_level_number_at() {
            return None;
        }

        // Peek at the level number to decide if this item belongs to us
        let level = self.peek_level_number()?;
        if level <= parent_level || (level == 77 && parent_level != 0) {
            return None;
        }

        // Now actually consume the level number
        self.parse_level_number()?;

        let span = self.current_token()?.span;
        let (name, _) = self.consume_identifier()?;

        let mut picture = None;
        let mut usage = None;
        let mut value = None;
        let mut occurs = None;
        let mut occurs_keys = Vec::new();
        let mut indexed_by = Vec::new();
        let mut redefines = None;

        while let Some(token) = self.current_token() {
            match token.kind {
                TokenKind::Picture => {
                    self.advance();
                    if let Some(next) = self.current_token()
                        && matches!(next.kind, TokenKind::Identifier(_))
                    {
                        self.advance();
                    }
                    if let Some(next) = self.current_token()
                        && let TokenKind::PictureString(ref s) = next.kind
                    {
                        picture = Some(s.clone());
                        self.advance();
                    }
                }
                TokenKind::Identifier(ref id) if id == "USAGE" => {
                    self.advance();
                    self.consume_identifier_matching("IS");
                    if let Some(TokenKind::Identifier(word)) =
                        self.current_token().map(|t| t.kind.clone())
                        && is_usage_word(&word)
                    {
                        usage = Some(word);
                        self.advance();
                    }
                }
                TokenKind::Identifier(ref id) if is_usage_word(id) => {
                    usage = Some(id.clone());
                    self.advance();
                }
                TokenKind::Identifier(ref id) if id == "VALUE" || id == "VALUES" => {
                    self.advance();
                    self.consume_identifier_matching("IS");
                    if self.consume_identifier_matching("ALL") {
                        if let Some(token) = self.current_token().cloned() {
                            match token.kind {
                                TokenKind::StringLiteral(s) => {
                                    self.advance();
                                    value = Some(Literal::All(s, token.span));
                                }
                                TokenKind::Identifier(name) if is_figurative_constant(&name) => {
                                    self.advance();
                                    value = Some(Literal::FigurativeConstant(name, token.span));
                                }
                                _ => {}
                            }
                        }
                        continue;
                    }
                    let negative = matches!(
                        self.current_token().map(|t| &t.kind),
                        Some(TokenKind::Minus)
                    );
                    if negative
                        || matches!(self.current_token().map(|t| &t.kind), Some(TokenKind::Plus))
                    {
                        self.advance();
                    }
                    if let Some(lit) = self.parse_literal() {
                        value = Some(match lit {
                            Literal::Numeric(digits, span) if negative => {
                                Literal::Numeric(format!("-{digits}"), span)
                            }
                            other => other,
                        });
                    }
                }
                TokenKind::Identifier(ref id) if id == "OCCURS" => {
                    self.advance();
                    if let Some(TokenKind::NumericLiteral(count)) =
                        self.current_token().map(|token| token.kind.clone())
                    {
                        occurs = Some(count);
                        self.advance();
                    }
                    self.consume_identifier_matching("TIMES");
                }
                TokenKind::Identifier(ref id) if id == "ASCENDING" || id == "DESCENDING" => {
                    let ascending = id == "ASCENDING";
                    self.advance();
                    self.consume_identifier_matching("KEY");
                    self.consume_identifier_matching("IS");
                    let mut keys = Vec::new();
                    while self.is_identifier_at_next()
                        && !is_data_clause_start(self.current_token())
                    {
                        if let Some((key_name, _)) = self.consume_identifier() {
                            keys.push(key_name);
                        }
                    }
                    if !keys.is_empty() {
                        occurs_keys.push(OccursKey { ascending, keys });
                    }
                }
                TokenKind::Identifier(ref id) if id == "REDEFINES" => {
                    self.advance();
                    redefines = self.consume_identifier().map(|(name, _)| name);
                }
                TokenKind::Identifier(ref id) if id == "INDEXED" => {
                    self.advance();
                    self.consume_identifier_matching("BY");
                    while self.is_identifier_at_next()
                        && !is_data_clause_start(self.current_token())
                    {
                        if let Some((index_name, _)) = self.consume_identifier() {
                            indexed_by.push(index_name);
                        }
                    }
                }
                TokenKind::Period => {
                    self.advance();
                    break;
                }
                _ => break,
            }
        }

        let mut condition_names = Vec::new();
        while self.peek_level_number() == Some(88) {
            let condition_span = self.current_token()?.span;
            self.parse_level_number()?;
            let (condition_name, _) = self.consume_identifier()?;
            let mut values = Vec::new();
            if self.consume_identifier_matching("VALUE")
                || self.consume_identifier_matching("VALUES")
            {
                self.consume_identifier_matching("IS");
                while let Some(first) = self.parse_literal() {
                    let through = if self.consume_identifier_matching("THRU")
                        || self.consume_identifier_matching("THROUGH")
                    {
                        self.parse_literal()
                    } else {
                        None
                    };
                    values.push(ConditionValue { first, through });
                    if self
                        .current_token()
                        .is_some_and(|token| matches!(token.kind, TokenKind::Comma))
                    {
                        self.advance();
                    }
                }
            }
            if self
                .current_token()
                .is_some_and(|token| matches!(token.kind, TokenKind::Period))
            {
                self.advance();
            }
            condition_names.push(ConditionName {
                span: condition_span,
                name: condition_name.clone(),
                values,
            });
            self.condition_names
                .insert(condition_name.to_ascii_uppercase());
        }

        let mut children = Vec::new();
        while let Some(item) = self.try_parse_data_item(level) {
            children.push(item);
        }

        Some(DataItem {
            span,
            level,
            name,
            picture,
            usage,
            value,
            occurs,
            occurs_keys,
            indexed_by,
            redefines,
            condition_names,
            children,
        })
    }

    fn parse_level_number(&mut self) -> Option<u8> {
        if let Some(token) = self.current_token()
            && let TokenKind::NumericLiteral(s) = &token.kind
            && let Ok(level) = s.parse::<u8>()
            && level <= 99
        {
            self.advance();
            return Some(level);
        }
        None
    }

    fn peek_level_number(&self) -> Option<u8> {
        if let Some(token) = self.current_token()
            && let TokenKind::NumericLiteral(s) = &token.kind
            && let Ok(level) = s.parse::<u8>()
            && level <= 99
        {
            return Some(level);
        }
        None
    }

    fn parse_literal(&mut self) -> Option<Literal> {
        if let Some((value, span)) = self.consume_numeric_literal() {
            return Some(Literal::Numeric(value, span));
        }
        if let Some(token) = self.current_token() {
            let result = match &token.kind {
                TokenKind::StringLiteral(s) => Some(Literal::String(s.clone(), token.span)),
                TokenKind::Identifier(name) if is_figurative_constant(name) => {
                    Some(Literal::FigurativeConstant(name.clone(), token.span))
                }
                _ => None,
            };
            if result.is_some() {
                self.advance();
            }
            result
        } else {
            None
        }
    }

    fn consume_numeric_literal(&mut self) -> Option<(String, Span)> {
        let token = self.current_token()?;
        let TokenKind::NumericLiteral(int_part) = &token.kind else {
            return None;
        };
        let int_part = int_part.clone();
        let int_span = token.span;
        if self.decimal_point_is_comma
            && !int_part.contains('.')
            && let (Some(comma), Some(frac_tok)) =
                (self.tokens.get(self.pos + 1), self.tokens.get(self.pos + 2))
            && matches!(comma.kind, TokenKind::Comma)
            && comma.span.file == int_span.file
            && comma.span.start == int_span.end
            && let TokenKind::NumericLiteral(frac_part) = &frac_tok.kind
            && !frac_part.contains('.')
            && frac_tok.span.file == int_span.file
            && frac_tok.span.start == comma.span.end
        {
            let value = format!("{int_part}.{frac_part}");
            let span = Span::new(int_span.file, int_span.start, frac_tok.span.end);
            self.pos += 3;
            return Some((value, span));
        }
        self.advance();
        Some((int_part, int_span))
    }

    fn try_parse_procedure_division(&mut self) -> Option<ProcedureDivision> {
        if !self.is_keyword_at(Keyword::Procedure) {
            return None;
        }

        let div_start = self.current_token()?.span;
        self.advance();
        self.expect_keyword(Keyword::Division).ok()?;
        let mut using = Vec::new();
        if self.consume_identifier_matching("USING") {
            while let Some(token) = self.current_token() {
                match &token.kind {
                    TokenKind::Period => break,
                    TokenKind::Comma => {
                        self.advance();
                    }
                    _ => {
                        self.consume_identifier_matching("BY");
                        let _ = self.consume_identifier_matching("REFERENCE")
                            || self.consume_identifier_matching("VALUE");
                        if let Some((name, _)) = self.consume_identifier() {
                            using.push(name);
                        } else {
                            break;
                        }
                    }
                }
            }
        }
        self.expect_period().ok()?;

        let statements = self.parse_procedure_statements();
        let mut paragraphs = Vec::new();
        let mut sections = Vec::new();
        loop {
            if self.is_procedure_section_start() {
                let (name, section_span) = self.consume_identifier()?;
                self.expect_keyword(Keyword::Section).ok()?;
                self.expect_period().ok()?;
                let section_statements = self.parse_procedure_statements();
                let mut section_paragraphs = Vec::new();
                while !self.is_procedure_section_start() {
                    if let Some(para) = self.try_parse_paragraph() {
                        paragraphs.push(para.clone());
                        section_paragraphs.push(para);
                    } else {
                        break;
                    }
                }
                sections.push(ProcedureSection {
                    span: section_span,
                    name,
                    statements: section_statements,
                    paragraphs: section_paragraphs,
                });
            } else if let Some(para) = self.try_parse_paragraph() {
                paragraphs.push(para);
            } else {
                break;
            }
        }

        Some(ProcedureDivision {
            span: div_start,
            using,
            statements,
            paragraphs,
            sections,
        })
    }

    fn try_parse_paragraph(&mut self) -> Option<Paragraph> {
        if !self.is_paragraph_start() {
            return None;
        }

        let (name, span) = self.consume_identifier()?;
        self.expect_period().ok()?;

        let statements = self.parse_procedure_statements();

        Some(Paragraph {
            span,
            name,
            statements,
        })
    }

    fn parse_procedure_statements(&mut self) -> Vec<Statement> {
        let mut statements = Vec::new();
        loop {
            if self.is_paragraph_start()
                || self.is_procedure_section_start()
                || self.is_keyword_at(Keyword::Procedure)
                || self.is_end_program_start()
            {
                break;
            }
            if self
                .current_token()
                .is_some_and(|token| matches!(token.kind, TokenKind::Period | TokenKind::Semicolon))
            {
                self.advance();
                continue;
            }

            let before = self.pos;
            if let Some(statement) = self.parse_statement_or_recover() {
                statements.push(statement);
            } else if self.pos == before {
                break;
            }
        }
        statements
    }

    fn try_parse_statement(&mut self) -> Result<Option<Statement>, ParseError> {
        let parsed = match self.current_token().map(|token| &token.kind) {
            Some(TokenKind::Keyword(Keyword::Move)) => Some(self.parse_move_statement()),
            Some(TokenKind::Keyword(Keyword::Display)) => Some(self.parse_display_statement()),
            Some(TokenKind::Keyword(Keyword::Accept)) => Some(self.parse_accept_statement()),
            Some(TokenKind::Keyword(Keyword::Perform)) => Some(self.parse_perform_statement()),
            Some(TokenKind::Keyword(Keyword::If)) => Some(self.parse_if_statement()),
            Some(TokenKind::Keyword(Keyword::Stop)) => Some(self.parse_stop_run_statement()),
            Some(TokenKind::Keyword(Keyword::Run)) => {
                let span = self.current_token().expect("token was matched").span;
                self.advance();
                Some(Ok(Statement::StopRun(span)))
            }
            Some(TokenKind::Identifier(id)) if id == "CONTINUE" || id == "EXIT" => {
                let span = self.current_token().expect("token was matched").span;
                let is_exit = id == "EXIT";
                self.advance();
                if is_exit && self.is_keyword_at(Keyword::Perform) {
                    self.advance();
                    let cycle = self.consume_identifier_matching("CYCLE");
                    Some(Ok(Statement::ExitPerform { cycle, span }))
                } else if is_exit && self.consume_identifier_matching("PROGRAM") {
                    Some(Ok(Statement::ExitProgram(span)))
                } else if is_exit && self.consume_identifier_matching("PARAGRAPH") {
                    Some(Ok(Statement::ExitParagraph(span)))
                } else {
                    Some(Ok(if is_exit {
                        Statement::Exit(span)
                    } else {
                        Statement::Continue(span)
                    }))
                }
            }
            Some(TokenKind::Identifier(id)) if id == "GOBACK" => {
                let span = self.current_token().expect("token was matched").span;
                self.advance();
                Some(Ok(Statement::Goback(span)))
            }
            Some(TokenKind::Identifier(id)) if matches!(id.as_str(), "GO" | "GOTO") => {
                Some(self.parse_goto_statement())
            }
            Some(TokenKind::Identifier(id)) if id == "ADD" => Some(self.parse_add_statement()),
            Some(TokenKind::Identifier(id)) if id == "SUBTRACT" => {
                Some(self.parse_subtract_statement())
            }
            Some(TokenKind::Identifier(id)) if id == "MULTIPLY" => {
                Some(self.parse_multiply_statement())
            }
            Some(TokenKind::Identifier(id)) if id == "DIVIDE" => {
                Some(self.parse_divide_statement())
            }
            Some(TokenKind::Identifier(id)) if id == "COMPUTE" => {
                Some(self.parse_compute_statement())
            }
            Some(TokenKind::Identifier(id)) if id == "SET" => Some(self.parse_set_statement()),
            Some(TokenKind::Identifier(id)) if id == "SEARCH" => {
                Some(self.parse_search_statement())
            }
            Some(TokenKind::Identifier(id)) if id == "INSPECT" => {
                Some(self.parse_inspect_statement())
            }
            Some(TokenKind::Identifier(id)) if id == "EVALUATE" => {
                Some(self.parse_evaluate_statement())
            }
            Some(TokenKind::Identifier(id)) if id == "OPEN" => Some(self.parse_open_statement()),
            Some(TokenKind::Identifier(id)) if id == "CLOSE" => Some(self.parse_close_statement()),
            Some(TokenKind::Identifier(id)) if id == "READ" => Some(self.parse_read_statement()),
            Some(TokenKind::Identifier(id)) if id == "WRITE" => Some(self.parse_write_statement()),
            Some(TokenKind::Identifier(id)) if id == "START" => Some(self.parse_start_statement()),
            Some(TokenKind::Identifier(id)) if id == "INITIALIZE" => {
                Some(self.parse_initialize_statement())
            }
            Some(TokenKind::Identifier(id)) if id == "CALL" => Some(self.parse_call_statement()),
            Some(TokenKind::Identifier(id)) if id == "STRING" => {
                Some(self.parse_string_statement())
            }
            Some(TokenKind::Identifier(id)) if id == "UNSTRING" => {
                Some(self.parse_unstring_statement())
            }
            _ => None,
        };
        parsed.transpose()
    }

    fn parse_statement_or_recover(&mut self) -> Option<Statement> {
        let start = self.pos;
        match self.try_parse_statement() {
            Ok(Some(statement)) => Some(statement),
            Ok(None) if self.at_statement_boundary() => None,
            Ok(None) => {
                self.report_unsupported(start, "procedure statement");
                self.recover_statement(start);
                None
            }
            Err(error) => {
                self.report_parse_error(start, error.to_string());
                self.recover_statement(start);
                None
            }
        }
    }

    fn at_statement_boundary(&self) -> bool {
        self.current_token()
            .is_none_or(|token| matches!(token.kind, TokenKind::Period | TokenKind::Semicolon))
            || self.is_keyword_at(Keyword::Else)
            || self.at_clause_boundary()
            || self.is_paragraph_start()
            || self.is_procedure_section_start()
            || self.is_keyword_at(Keyword::Procedure)
            || self.is_end_program_start()
    }

    /// Words that close or continue an enclosing statement (`WHEN`, `AT END`, `END-IF`...).
    fn at_clause_boundary(&self) -> bool {
        self.is_identifier_at("WHEN")
            || self.is_phrase_at(&["AT", "END"])
            || self.is_phrase_at(&["NOT", "AT", "END"])
            || self.is_phrase_at(&["INVALID", "KEY"])
            || self.is_phrase_at(&["NOT", "INVALID", "KEY"])
            || self.is_phrase_at(&["ON", "OVERFLOW"])
            || self.is_phrase_at(&["NOT", "ON", "OVERFLOW"])
            || self.is_phrase_at(&["ON", "SIZE", "ERROR"])
            || self.is_phrase_at(&["SIZE", "ERROR"])
            || self.is_phrase_at(&["NOT", "ON", "SIZE", "ERROR"])
            || self.is_phrase_at(&["NOT", "SIZE", "ERROR"])
            || matches!(
                self.current_token().map(|token| &token.kind),
                Some(TokenKind::Identifier(name)) if matches!(
                    name.as_str(),
                    "END-IF"
                        | "END-SEARCH"
                        | "END-EVALUATE"
                        | "END-READ"
                        | "END-WRITE"
                        | "END-START"
                        | "END-PERFORM"
                        | "END-STRING"
                        | "END-UNSTRING"
                        | "END-ADD"
                        | "END-SUBTRACT"
                        | "END-MULTIPLY"
                        | "END-DIVIDE"
                        | "END-COMPUTE"
                )
            )
    }

    fn is_phrase_at(&self, words: &[&str]) -> bool {
        words.iter().enumerate().all(|(offset, word)| {
            self.tokens.get(self.pos + offset).is_some_and(
                |token| matches!(&token.kind, TokenKind::Identifier(name) if name == word),
            )
        })
    }

    fn parse_statement_block(&mut self) -> Vec<Statement> {
        let mut statements = Vec::new();
        while !self.at_statement_boundary() {
            let before = self.pos;
            if let Some(statement) = self.parse_statement_or_recover() {
                statements.push(statement);
            } else if before == self.pos {
                break;
            }
        }
        statements
    }

    fn at_recovery_boundary(&self) -> bool {
        self.current_token()
            .is_none_or(|token| matches!(token.kind, TokenKind::Period | TokenKind::Semicolon))
            || self.is_keyword_at(Keyword::Else)
            || self.at_clause_boundary()
            || self.is_keyword_at(Keyword::Procedure)
            || self.is_end_program_start()
    }

    fn recover_statement(&mut self, start: usize) {
        let block = match self.tokens.get(start).map(|token| &token.kind) {
            Some(TokenKind::Identifier(name)) if name == "EVALUATE" => {
                Some(("EVALUATE", "END-EVALUATE"))
            }
            Some(TokenKind::Identifier(name)) if name == "SEARCH" => Some(("SEARCH", "END-SEARCH")),
            _ => None,
        };
        if let Some((opening, closing)) = block {
            let mut depth = 1_usize;
            self.advance();
            while let Some(token) = self.current_token() {
                match &token.kind {
                    TokenKind::Identifier(name) if name == opening => {
                        depth += 1;
                        self.advance();
                    }
                    TokenKind::Identifier(name) if name == closing => {
                        depth -= 1;
                        self.advance();
                        if depth == 0 {
                            if self.current_token().is_some_and(|token| {
                                matches!(token.kind, TokenKind::Period | TokenKind::Semicolon)
                            }) {
                                self.advance();
                            }
                            return;
                        }
                    }
                    _ => self.advance(),
                }
            }
            return;
        }

        if self.pos == start {
            self.advance();
        }
        while self.current_token().is_some() {
            if self.at_recovery_boundary() {
                if self.current_token().is_some_and(|token| {
                    matches!(token.kind, TokenKind::Period | TokenKind::Semicolon)
                }) {
                    self.advance();
                }
                return;
            }
            if self.is_statement_start() {
                return;
            }
            self.advance();
        }
    }

    fn parse_move_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.expect_keyword(Keyword::Move)?.span;
        let corresponding = self.consume_identifier_matching("CORRESPONDING")
            || self.consume_identifier_matching("CORR");
        let source = self.parse_expression()?;
        self.consume_identifier_matching("TO");
        let targets = self.parse_expression_list_until(&["ON"])?;
        Ok(Statement::Move(MoveStatement {
            span,
            corresponding,
            source,
            targets,
        }))
    }

    fn parse_compute_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("COMPUTE")?;
        let target = self.parse_expression()?;
        let rounded = self.consume_identifier_matching("ROUNDED");
        if self.consume_relational_operator().map(|(op, _)| op) != Some(BinaryOperator::Equal) {
            return Err(ParseError::InvalidStatement);
        }
        let expression = self.parse_expression()?;
        let (on_size_error, not_on_size_error) = self.parse_size_error_handlers("END-COMPUTE")?;
        Ok(Statement::Compute(ComputeStatement {
            span,
            target,
            rounded,
            expression,
            on_size_error,
            not_on_size_error,
        }))
    }

    fn parse_add_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("ADD")?;
        let operands = self.parse_expression_list_until(&["TO", "GIVING", "ON"])?;
        let (giving, targets, giving_targets) = if self.consume_identifier_matching("TO") {
            let targets = self.parse_expression_list_until(&["GIVING", "ON"])?;
            let giving_targets = if self.consume_identifier_matching("GIVING") {
                self.parse_expression_list_until(&["ON"])?
            } else {
                Vec::new()
            };
            (false, targets, giving_targets)
        } else if self.consume_identifier_matching("GIVING") {
            (true, self.parse_expression_list_until(&["ON"])?, Vec::new())
        } else {
            return Err(ParseError::InvalidStatement);
        };
        let (on_size_error, not_on_size_error) = self.parse_size_error_handlers("END-ADD")?;

        Ok(Statement::Add(AddStatement {
            span,
            operands,
            targets,
            giving,
            giving_targets,
            on_size_error,
            not_on_size_error,
        }))
    }

    fn parse_subtract_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("SUBTRACT")?;
        let operands = self.parse_expression_list_until(&["FROM", "ON"])?;
        if !self.consume_identifier_matching("FROM") {
            return Err(ParseError::InvalidStatement);
        }
        let from = self.parse_expression_list_until(&["GIVING", "ON"])?;
        let giving = if self.consume_identifier_matching("GIVING") {
            self.parse_expression_list_until(&["ON"])?
        } else {
            Vec::new()
        };
        let (on_size_error, not_on_size_error) = self.parse_size_error_handlers("END-SUBTRACT")?;

        Ok(Statement::Subtract(SubtractStatement {
            span,
            operands,
            from,
            giving,
            on_size_error,
            not_on_size_error,
        }))
    }

    fn parse_multiply_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("MULTIPLY")?;
        let factor = self.parse_expression()?;
        if !self.consume_identifier_matching("BY") {
            return Err(ParseError::InvalidStatement);
        }
        let by = self.parse_expression_list_until(&["GIVING", "ON"])?;
        let giving = if self.consume_identifier_matching("GIVING") {
            self.parse_expression_list_until(&["ON"])?
        } else {
            Vec::new()
        };
        let (on_size_error, not_on_size_error) = self.parse_size_error_handlers("END-MULTIPLY")?;

        Ok(Statement::Multiply(MultiplyStatement {
            span,
            factor,
            by,
            giving,
            on_size_error,
            not_on_size_error,
        }))
    }

    fn parse_divide_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("DIVIDE")?;
        let first = self.parse_expression()?;
        let into = if self.consume_identifier_matching("BY") {
            false
        } else if self.consume_identifier_matching("INTO") {
            true
        } else {
            return Err(ParseError::InvalidStatement);
        };
        let mut operands = if into {
            self.parse_expression_list_until(&["GIVING", "REMAINDER", "ON"])?
        } else {
            vec![self.parse_expression()?]
        };
        let giving = if self.consume_identifier_matching("GIVING") {
            self.parse_expression_list_until(&["REMAINDER", "ON"])?
        } else {
            Vec::new()
        };
        if into && !giving.is_empty() && operands.len() != 1 {
            return Err(ParseError::InvalidStatement);
        }
        let (dividend, divisor, into_targets) = if into {
            let dividend = operands[0].clone();
            let targets = if giving.is_empty() {
                std::mem::take(&mut operands)
            } else {
                Vec::new()
            };
            (dividend, first, targets)
        } else {
            (first, operands.remove(0), Vec::new())
        };
        let remainder = if self.consume_identifier_matching("REMAINDER") {
            Some(self.parse_expression()?)
        } else {
            None
        };
        let (on_size_error, not_on_size_error) = self.parse_size_error_handlers("END-DIVIDE")?;

        Ok(Statement::Divide(DivideStatement {
            span,
            dividend,
            divisor,
            into_targets,
            giving,
            remainder,
            on_size_error,
            not_on_size_error,
        }))
    }

    fn consume_verb(&mut self, verb: &str) -> Result<Span, ParseError> {
        if !self.consume_identifier_matching(verb) {
            return Err(ParseError::InvalidStatement);
        }
        Ok(self.tokens[self.pos - 1].span)
    }

    fn parse_expression_list_until(
        &mut self,
        stop_words: &[&str],
    ) -> Result<Vec<Expression>, ParseError> {
        let mut expressions = Vec::new();
        loop {
            if self.at_expression_list_end(stop_words) {
                break;
            }
            if self
                .current_token()
                .is_some_and(|token| matches!(token.kind, TokenKind::Comma | TokenKind::Semicolon))
            {
                self.advance();
                continue;
            }
            expressions.push(self.parse_expression()?);
        }
        if expressions.is_empty() {
            return Err(ParseError::InvalidStatement);
        }
        Ok(expressions)
    }

    fn at_expression_list_end(&self, stop_words: &[&str]) -> bool {
        if self.current_token().is_none_or(|token| {
            matches!(
                token.kind,
                TokenKind::Period | TokenKind::Semicolon | TokenKind::Keyword(_)
            )
        }) || self.is_statement_start()
            || self.is_identifier_at("ELSE")
            || self.at_clause_boundary()
        {
            return true;
        }
        stop_words.iter().any(|word| self.is_identifier_at(word))
    }

    fn is_statement_start(&self) -> bool {
        match self.current_token().map(|token| &token.kind) {
            Some(TokenKind::Keyword(
                Keyword::Move
                | Keyword::Display
                | Keyword::Accept
                | Keyword::Perform
                | Keyword::If
                | Keyword::Stop
                | Keyword::Run,
            )) => true,
            Some(TokenKind::Identifier(name)) => matches!(
                name.as_str(),
                "ADD"
                    | "SUBTRACT"
                    | "MULTIPLY"
                    | "DIVIDE"
                    | "COMPUTE"
                    | "GO"
                    | "GOTO"
                    | "GOBACK"
                    | "OPEN"
                    | "CLOSE"
                    | "READ"
                    | "WRITE"
                    | "START"
                    | "EVALUATE"
                    | "SEARCH"
                    | "SET"
                    | "INSPECT"
                    | "INITIALIZE"
                    | "CALL"
                    | "STRING"
                    | "UNSTRING"
                    | "CONTINUE"
                    | "EXIT"
            ),
            _ => false,
        }
    }

    fn parse_size_error_handlers(
        &mut self,
        closing: &str,
    ) -> Result<(Vec<Statement>, Vec<Statement>), ParseError> {
        let mut on_size_error = Vec::new();
        let mut not_on_size_error = Vec::new();
        for _ in 0..2 {
            if self.is_phrase_at(&["ON", "SIZE", "ERROR"]) {
                self.pos += 3;
                on_size_error = self.parse_statement_block();
            } else if self.is_phrase_at(&["SIZE", "ERROR"]) {
                self.pos += 2;
                on_size_error = self.parse_statement_block();
            } else if self.is_phrase_at(&["NOT", "ON", "SIZE", "ERROR"]) {
                self.pos += 4;
                not_on_size_error = self.parse_statement_block();
            } else if self.is_phrase_at(&["NOT", "SIZE", "ERROR"]) {
                self.pos += 3;
                not_on_size_error = self.parse_statement_block();
            } else if self.is_identifier_at("ON") {
                return Err(ParseError::InvalidStatement);
            } else {
                break;
            }
        }
        self.consume_identifier_matching(closing);
        Ok((on_size_error, not_on_size_error))
    }

    fn parse_display_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.expect_keyword(Keyword::Display)?.span;
        let mut items = Vec::new();
        let mut no_advancing = false;
        while let Some(token) = self.current_token() {
            if self.is_phrase_at(&["WITH", "NO", "ADVANCING"]) {
                self.pos += 3;
                no_advancing = true;
                continue;
            }
            if self.is_identifier_at("WITH") {
                self.report_unsupported(self.pos, "DISPLAY WITH clause");
                while self.current_token().is_some()
                    && !self.current_token().is_some_and(|token| {
                        matches!(token.kind, TokenKind::Period | TokenKind::Semicolon)
                    })
                    && !self.is_statement_start()
                {
                    self.advance();
                }
                break;
            }
            if self.is_statement_start()
                || self.is_identifier_at("ELSE")
                || self.at_clause_boundary()
            {
                break;
            }
            match &token.kind {
                TokenKind::StringLiteral(s) => {
                    items.push(DisplayItem::String(s.clone(), token.span));
                    self.advance();
                }
                TokenKind::Period => break,
                TokenKind::Keyword(_) => break,
                _ => {
                    items.push(DisplayItem::Expression(self.parse_expression()?));
                }
            }
        }
        Ok(Statement::Display(DisplayStatement {
            span,
            items,
            no_advancing,
        }))
    }

    fn parse_accept_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.expect_keyword(Keyword::Accept)?.span;
        let target = self.parse_expression()?;
        let from = if self.consume_identifier_matching("FROM") {
            if self.consume_identifier_matching("DATE") {
                if self.consume_identifier_matching("YYYYMMDD") {
                    Some(AcceptFrom::DateYyyyMmDd)
                } else {
                    Some(AcceptFrom::Date)
                }
            } else if self.consume_identifier_matching("DAY") {
                if self.consume_identifier_matching("YYYYDDD") {
                    Some(AcceptFrom::DayYyyyDdd)
                } else {
                    Some(AcceptFrom::Day)
                }
            } else if self.consume_identifier_matching("DAY-OF-WEEK") {
                Some(AcceptFrom::DayOfWeek)
            } else if self.consume_identifier_matching("TIME") {
                Some(AcceptFrom::Time)
            } else {
                self.report_unsupported(self.pos, "ACCEPT FROM source");
                self.advance();
                None
            }
        } else {
            None
        };
        Ok(Statement::Accept(AcceptStatement { span, target, from }))
    }

    fn parse_call_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("CALL")?;
        let program = self.parse_expression()?;
        let mut using = Vec::new();
        if self.consume_identifier_matching("USING") {
            while !self.at_statement_boundary()
                && !self.is_statement_start()
                && !self.is_identifier_at("RETURNING")
                && !self.is_identifier_at("END-CALL")
            {
                if matches!(
                    self.current_token().map(|token| &token.kind),
                    Some(TokenKind::Comma)
                ) {
                    self.advance();
                    continue;
                }
                self.consume_identifier_matching("BY");
                let mode = if self.consume_identifier_matching("CONTENT") {
                    CallPassingMode::Content
                } else if self.consume_identifier_matching("VALUE") {
                    CallPassingMode::Value
                } else {
                    self.consume_identifier_matching("REFERENCE");
                    CallPassingMode::Reference
                };
                using.push(CallArgument {
                    mode,
                    expression: self.parse_expression()?,
                });
            }
        }
        let returning = if self.consume_identifier_matching("RETURNING") {
            Some(self.parse_expression()?)
        } else {
            None
        };
        self.consume_identifier_matching("END-CALL");
        Ok(Statement::Call(CallStatement {
            span,
            program,
            using,
            returning,
        }))
    }

    fn parse_string_delimiters(&mut self) -> Result<Vec<StringDelimiter>, ParseError> {
        let mut delimiters = Vec::new();
        if !self.consume_identifier_matching("DELIMITED") {
            return Ok(delimiters);
        }
        if !self.consume_identifier_matching("BY") {
            return Err(ParseError::InvalidStatement);
        }
        loop {
            let all = self.consume_identifier_matching("ALL");
            let expression = self.parse_expression()?;
            delimiters.push(StringDelimiter { all, expression });
            if !self.consume_identifier_matching("OR") {
                break;
            }
        }
        Ok(delimiters)
    }

    fn parse_string_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("STRING")?;
        let mut sources = Vec::new();
        let mut operands = Vec::new();
        while !self.is_identifier_at("INTO") && !self.at_statement_boundary() {
            if matches!(
                self.current_token().map(|token| &token.kind),
                Some(TokenKind::Comma)
            ) {
                self.advance();
                continue;
            }
            if self.consume_identifier_matching("DELIMITED") {
                self.consume_identifier_matching("BY");
                let delimiter = if self.consume_identifier_matching("SIZE") {
                    None
                } else {
                    Some(self.parse_expression()?)
                };
                sources.push(StringSource {
                    operands: std::mem::take(&mut operands),
                    delimiter,
                });
            } else {
                operands.push(self.parse_expression()?);
            }
        }
        if !operands.is_empty() {
            sources.push(StringSource {
                operands,
                delimiter: None,
            });
        }
        if !self.consume_identifier_matching("INTO") {
            return Err(ParseError::InvalidStatement);
        }
        let target = self.parse_expression()?;
        let pointer = if self.consume_identifier_matching("WITH") {
            self.consume_identifier_matching("POINTER");
            Some(self.parse_expression()?)
        } else {
            None
        };
        let (on_overflow, not_on_overflow) = self.parse_overflow_handlers("END-STRING");
        Ok(Statement::String(StringStatement {
            span,
            sources,
            target,
            pointer,
            on_overflow,
            not_on_overflow,
        }))
    }

    fn parse_unstring_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("UNSTRING")?;
        let source = self.parse_expression()?;
        let mut delimiters = self.parse_string_delimiters()?;
        while self.consume_identifier_matching("OR") {
            let all = self.consume_identifier_matching("ALL");
            delimiters.push(StringDelimiter {
                all,
                expression: self.parse_expression()?,
            });
        }
        if !self.consume_identifier_matching("INTO") {
            return Err(ParseError::InvalidStatement);
        }
        let mut targets = Vec::new();
        let mut pointer = None;
        let mut tallying = None;
        while !self.at_statement_boundary()
            && !self.is_statement_start()
            && !self.is_phrase_at(&["ON", "OVERFLOW"])
            && !self.is_phrase_at(&["NOT", "ON", "OVERFLOW"])
            && !self.is_identifier_at("END-UNSTRING")
        {
            if self.is_phrase_at(&["WITH", "POINTER"]) {
                self.pos += 2;
                pointer = Some(self.parse_expression()?);
                continue;
            }
            if self.is_identifier_at("TALLYING") {
                self.advance();
                self.consume_identifier_matching("IN");
                tallying = Some(self.parse_expression()?);
                continue;
            }
            if matches!(
                self.current_token().map(|token| &token.kind),
                Some(TokenKind::Comma)
            ) {
                self.advance();
                continue;
            }
            let expression = self.parse_expression()?;
            let mut target = UnstringTarget {
                expression,
                delimiter_into: None,
                count_into: None,
            };
            loop {
                if self.is_phrase_at(&["DELIMITER", "IN"]) {
                    self.pos += 2;
                    target.delimiter_into = Some(self.parse_expression()?);
                } else if self.is_phrase_at(&["COUNT", "IN"]) {
                    self.pos += 2;
                    target.count_into = Some(self.parse_expression()?);
                } else {
                    break;
                }
            }
            targets.push(target);
        }
        let (on_overflow, not_on_overflow) = self.parse_overflow_handlers("END-UNSTRING");
        Ok(Statement::Unstring(UnstringStatement {
            span,
            source,
            delimiters,
            targets,
            pointer,
            tallying,
            on_overflow,
            not_on_overflow,
        }))
    }

    fn parse_overflow_handlers(&mut self, closing: &str) -> (Vec<Statement>, Vec<Statement>) {
        let mut on_overflow = Vec::new();
        let mut not_on_overflow = Vec::new();
        if self.is_phrase_at(&["ON", "OVERFLOW"]) {
            self.pos += 2;
            on_overflow = self.parse_statement_block();
        }
        if self.is_phrase_at(&["NOT", "ON", "OVERFLOW"]) {
            self.pos += 3;
            not_on_overflow = self.parse_statement_block();
        }
        self.consume_identifier_matching(closing);
        (on_overflow, not_on_overflow)
    }

    fn at_perform_option(&self) -> bool {
        self.is_identifier_at("UNTIL")
            || self.is_identifier_at("VARYING")
            || self.is_phrase_at(&["WITH", "TEST"])
            || self.is_times_option()
    }

    fn is_times_option(&self) -> bool {
        let times_next = self.tokens.get(self.pos + 1).is_some_and(
            |token| matches!(&token.kind, TokenKind::Identifier(name) if name == "TIMES"),
        );
        match self.current_token().map(|token| &token.kind) {
            Some(TokenKind::NumericLiteral(_)) => true,
            Some(TokenKind::Identifier(_)) => times_next,
            _ => false,
        }
    }

    fn parse_perform_varying(
        &mut self,
        span: Span,
        paragraph: Option<String>,
    ) -> Result<Box<PerformVarying>, ParseError> {
        if !self.consume_identifier_matching("VARYING") {
            return Err(ParseError::InvalidStatement);
        }
        let variable = self.parse_primary_expression()?;
        if !self.consume_identifier_matching("FROM") {
            return Err(ParseError::InvalidStatement);
        }
        let from = self.parse_expression()?;
        if !self.consume_identifier_matching("BY") {
            return Err(ParseError::InvalidStatement);
        }
        let by = self.parse_expression()?;
        if !self.consume_identifier_matching("UNTIL") {
            return Err(ParseError::InvalidStatement);
        }
        let condition = self.parse_condition()?;
        let mut after = Vec::new();
        while self.consume_identifier_matching("AFTER") {
            let variable = self.parse_primary_expression()?;
            if !self.consume_identifier_matching("FROM") {
                return Err(ParseError::InvalidStatement);
            }
            let after_from = self.parse_expression()?;
            if !self.consume_identifier_matching("BY") {
                return Err(ParseError::InvalidStatement);
            }
            let after_by = self.parse_expression()?;
            if !self.consume_identifier_matching("UNTIL") {
                return Err(ParseError::InvalidStatement);
            }
            let after_condition = self.parse_condition()?;
            after.push(PerformAfter {
                variable,
                from: after_from,
                by: after_by,
                condition: after_condition,
            });
        }
        let body = if paragraph.is_none() {
            self.parse_perform_body()
        } else {
            Vec::new()
        };
        Ok(Box::new(PerformVarying {
            span,
            paragraph,
            variable,
            from,
            by,
            condition,
            after,
            body,
        }))
    }

    /// Statements of an inline PERFORM, up to and including `END-PERFORM`.
    fn parse_perform_body(&mut self) -> Vec<Statement> {
        let body = self.parse_statement_block();
        self.consume_identifier_matching("END-PERFORM");
        body
    }

    fn parse_perform_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.expect_keyword(Keyword::Perform)?.span;
        self.consume_perform_test();
        if self.at_perform_option() || self.is_statement_start() || self.at_clause_boundary() {
            return self.parse_inline_perform(span);
        }

        let (name, _) = self.expect_identifier()?;
        if self.consume_identifier_matching("THRU") || self.consume_identifier_matching("THROUGH") {
            let (last, _) = self.expect_identifier()?;
            self.consume_perform_test();
            let control = self.parse_perform_control(span, Some(name.clone()))?;
            return Ok(Statement::Perform(PerformStatement::Thru {
                first: name,
                last,
                span,
                control,
            }));
        }
        self.consume_perform_test();
        if self.is_identifier_at("VARYING") {
            let varying = self.parse_perform_varying(span, Some(name))?;
            return Ok(Statement::Perform(PerformStatement::Varying(varying)));
        }
        if self.is_times_option() {
            let times = self.parse_primary_expression()?;
            self.consume_identifier_matching("TIMES");
            return Ok(Statement::Perform(PerformStatement::Times {
                times: Box::new(times),
                paragraph: name,
                span,
            }));
        }
        if self.consume_identifier_matching("UNTIL") {
            let condition = self.parse_condition()?;
            Ok(Statement::Perform(PerformStatement::Until {
                condition: Box::new(condition),
                paragraph: name,
                span,
            }))
        } else {
            Ok(Statement::Perform(PerformStatement::ProcedureName(
                name, span,
            )))
        }
    }

    fn parse_perform_control(
        &mut self,
        span: Span,
        paragraph: Option<String>,
    ) -> Result<Option<PerformControl>, ParseError> {
        if self.is_identifier_at("VARYING") {
            return Ok(Some(PerformControl::Varying(
                self.parse_perform_varying(span, paragraph)?,
            )));
        }
        if self.is_times_option() {
            let count = self.parse_primary_expression()?;
            self.consume_identifier_matching("TIMES");
            return Ok(Some(PerformControl::Times(count)));
        }
        if self.consume_identifier_matching("UNTIL") {
            return Ok(Some(PerformControl::Until(self.parse_condition()?)));
        }
        Ok(None)
    }

    fn consume_perform_test(&mut self) {
        if self.is_phrase_at(&["WITH", "TEST"]) {
            self.pos += 3;
            self.consume_identifier_matching("BEFORE");
            self.consume_identifier_matching("AFTER");
        }
    }

    fn parse_inline_perform(&mut self, span: Span) -> Result<Statement, ParseError> {
        if self.is_identifier_at("VARYING") {
            let varying = self.parse_perform_varying(span, None)?;
            return Ok(Statement::Perform(PerformStatement::Varying(varying)));
        }
        let mut times = None;
        let mut condition = None;
        if self.is_times_option() {
            times = Some(self.parse_primary_expression()?);
            self.consume_identifier_matching("TIMES");
        } else if self.consume_identifier_matching("UNTIL") {
            condition = Some(self.parse_condition()?);
        }
        let body = self.parse_perform_body();
        Ok(Statement::Perform(PerformStatement::Inline(
            PerformInline {
                span,
                times,
                condition,
                body,
            },
        )))
    }

    fn parse_if_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.expect_keyword(Keyword::If)?.span;
        let condition = self.parse_condition()?;
        self.consume_identifier_matching("THEN");
        let mut then_statements = Vec::new();
        while !self.at_statement_boundary() {
            let before = self.pos;
            if let Some(statement) = self.parse_statement_or_recover() {
                then_statements.push(statement);
            } else if before == self.pos {
                break;
            }
        }
        let else_statements = if self.is_keyword_at(Keyword::Else) {
            self.advance();
            let mut stmts = Vec::new();
            while !self.at_statement_boundary() {
                let before = self.pos;
                if let Some(statement) = self.parse_statement_or_recover() {
                    stmts.push(statement);
                } else if before == self.pos {
                    break;
                }
            }
            Some(stmts)
        } else {
            None
        };
        self.consume_identifier_matching("END-IF");
        Ok(Statement::If(IfStatement {
            span,
            condition,
            then_statements,
            else_statements,
        }))
    }

    fn parse_set_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("SET")?;
        let targets = self.parse_expression_list_until(&["TO", "UP", "DOWN"])?;
        let kind = if self.consume_identifier_matching("TO") {
            SetKind::To
        } else if self.consume_identifier_matching("UP") {
            self.consume_identifier_matching("BY");
            SetKind::UpBy
        } else if self.consume_identifier_matching("DOWN") {
            self.consume_identifier_matching("BY");
            SetKind::DownBy
        } else {
            return Err(ParseError::InvalidStatement);
        };
        let value = self.parse_expression()?;
        Ok(Statement::Set(SetStatement {
            span,
            targets,
            kind,
            value,
        }))
    }

    fn parse_search_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("SEARCH")?;
        let all = self.consume_identifier_matching("ALL");
        let table = self.parse_primary_expression()?;
        let varying = if self.consume_identifier_matching("VARYING") {
            Some(self.parse_expression()?)
        } else {
            None
        };
        let mut at_end = None;
        let mut whens = Vec::new();
        loop {
            if self.is_phrase_at(&["AT", "END"]) {
                self.pos += 2;
                at_end = Some(self.parse_statement_block());
            } else if self.is_identifier_at("WHEN") {
                let when_span = self.tokens[self.pos].span;
                self.advance();
                let condition = self.parse_condition()?;
                let statements = self.parse_statement_block();
                whens.push(SearchWhen {
                    span: when_span,
                    condition,
                    statements,
                });
            } else {
                break;
            }
        }
        if whens.is_empty() {
            return Err(ParseError::InvalidStatement);
        }
        self.consume_identifier_matching("END-SEARCH");
        Ok(Statement::Search(SearchStatement {
            span,
            all,
            table,
            varying,
            at_end,
            whens,
        }))
    }

    fn parse_evaluate_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("EVALUATE")?;
        let subject = self.parse_expression()?;
        let mut also_subjects = Vec::new();
        while self.consume_identifier_matching("ALSO") {
            also_subjects.push(self.parse_expression()?);
        }
        let mut whens = Vec::new();
        while self.is_identifier_at("WHEN") {
            let when_span = self.tokens[self.pos].span;
            let mut choices = Vec::new();
            let mut also_choices = Vec::new();
            let mut other = false;
            // Stacked `WHEN` clauses share one statement block.
            while self.is_identifier_at("WHEN") {
                self.advance();
                if self.consume_identifier_matching("OTHER") {
                    other = true;
                } else {
                    let mut row = vec![self.parse_evaluate_choice(&subject)?];
                    for also_subject in &also_subjects {
                        if !self.consume_identifier_matching("ALSO") {
                            return Err(ParseError::InvalidStatement);
                        }
                        row.push(self.parse_evaluate_choice(also_subject)?);
                    }
                    choices.push(row.remove(0));
                    also_choices.push(row);
                }
            }
            let statements = self.parse_statement_block();
            whens.push(EvaluateWhen {
                span: when_span,
                choices,
                also_choices,
                other,
                statements,
            });
        }
        if whens.is_empty() {
            return Err(ParseError::InvalidStatement);
        }
        self.consume_identifier_matching("END-EVALUATE");
        Ok(Statement::Evaluate(EvaluateStatement {
            span,
            subject,
            also_subjects,
            whens,
        }))
    }

    fn parse_evaluate_choice(
        &mut self,
        subject: &Expression,
    ) -> Result<EvaluateChoice, ParseError> {
        if self.consume_identifier_matching("ANY") {
            return Ok(EvaluateChoice::Any);
        }
        let condition_subject = matches!(
            subject,
            Expression::FigurativeConstant(word, _) if word == "TRUE" || word == "FALSE"
        );
        if condition_subject {
            return Ok(EvaluateChoice::Condition(self.parse_condition()?));
        }
        if let Some((class, negated, span)) = self.consume_class_condition() {
            return Ok(EvaluateChoice::Condition(Condition::Class {
                operand: subject.clone(),
                class,
                negated,
                span,
            }));
        }
        if let Some((op, op_span)) = self.consume_relational_operator() {
            let right = self.parse_expression()?;
            return Ok(EvaluateChoice::Condition(Condition::Relation {
                left: subject.clone(),
                op,
                right,
                span: op_span,
            }));
        }
        let first = self.parse_expression()?;
        if self.consume_identifier_matching("THRU") || self.consume_identifier_matching("THROUGH") {
            return Ok(EvaluateChoice::Range(first, self.parse_expression()?));
        }
        Ok(EvaluateChoice::Value(first))
    }

    fn consume_inspect_mode(&mut self, allow_first: bool) -> Option<InspectMode> {
        let mode = match self.current_token().map(|token| &token.kind) {
            Some(TokenKind::Identifier(name)) => match name.as_str() {
                "CHARACTERS" => InspectMode::Characters,
                "ALL" => InspectMode::All,
                "LEADING" => InspectMode::Leading,
                "FIRST" if allow_first => InspectMode::First,
                _ => return None,
            },
            _ => return None,
        };
        self.advance();
        Some(mode)
    }

    fn parse_inspect_region(&mut self) -> Result<InspectRegion, ParseError> {
        let mut region = InspectRegion::default();
        loop {
            let is_before = self.is_identifier_at("BEFORE");
            if !is_before && !self.is_identifier_at("AFTER") {
                return Ok(region);
            }
            self.advance();
            self.consume_identifier_matching("INITIAL");
            let limit = self.parse_primary_expression()?;
            if is_before {
                region.before = Some(limit);
            } else {
                region.after = Some(limit);
            }
        }
    }

    fn parse_inspect_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("INSPECT")?;
        let target = self.parse_primary_expression()?;
        let mut tallying = Vec::new();
        let mut replacing = Vec::new();
        let mut converting = None;
        loop {
            if self.consume_identifier_matching("TALLYING") {
                loop {
                    let counter = self.parse_primary_expression()?;
                    if !self.consume_identifier_matching("FOR") {
                        return Err(ParseError::InvalidStatement);
                    }
                    while let Some(mode) = self.consume_inspect_mode(false) {
                        let pattern = if mode == InspectMode::Characters {
                            None
                        } else {
                            Some(self.parse_primary_expression()?)
                        };
                        let region = self.parse_inspect_region()?;
                        tallying.push(InspectTally {
                            counter: counter.clone(),
                            mode,
                            pattern,
                            region,
                        });
                    }
                    if self.at_expression_list_end(&["REPLACING", "CONVERTING"]) {
                        break;
                    }
                }
            } else if self.consume_identifier_matching("REPLACING") {
                while let Some(mode) = self.consume_inspect_mode(true) {
                    let pattern = if mode == InspectMode::Characters {
                        None
                    } else {
                        Some(self.parse_primary_expression()?)
                    };
                    if !self.consume_identifier_matching("BY") {
                        return Err(ParseError::InvalidStatement);
                    }
                    let by = self.parse_primary_expression()?;
                    let region = self.parse_inspect_region()?;
                    replacing.push(InspectReplace {
                        mode,
                        pattern,
                        by,
                        region,
                    });
                }
            } else if self.consume_identifier_matching("CONVERTING") {
                let from = self.parse_primary_expression()?;
                if !self.consume_identifier_matching("TO") {
                    return Err(ParseError::InvalidStatement);
                }
                let to = self.parse_primary_expression()?;
                let region = self.parse_inspect_region()?;
                converting = Some(InspectConvert { from, to, region });
            } else {
                break;
            }
        }
        if tallying.is_empty() && replacing.is_empty() && converting.is_none() {
            return Err(ParseError::InvalidStatement);
        }
        Ok(Statement::Inspect(InspectStatement {
            span,
            target,
            tallying,
            replacing,
            converting,
        }))
    }

    fn consume_open_mode(&mut self) -> Option<String> {
        let mode = match self.current_token().map(|token| &token.kind) {
            Some(TokenKind::Identifier(name))
                if matches!(name.as_str(), "INPUT" | "OUTPUT" | "I-O" | "EXTEND") =>
            {
                name.clone()
            }
            _ => return None,
        };
        self.advance();
        Some(mode)
    }

    fn parse_file_names(&mut self) -> Vec<(String, Span)> {
        let mut files = Vec::new();
        while self.is_identifier_at_next()
            && !self.is_statement_start()
            && !self.at_clause_boundary()
            && !self.is_identifier_at("ELSE")
            && !matches!(
                self.current_token().map(|token| &token.kind),
                Some(TokenKind::Identifier(name))
                    if matches!(name.as_str(), "INPUT" | "OUTPUT" | "I-O" | "EXTEND")
            )
        {
            files.extend(self.consume_identifier());
        }
        files
    }

    fn parse_open_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("OPEN")?;
        let mut groups = Vec::new();
        while let Some(mode) = self.consume_open_mode() {
            let files = self.parse_file_names();
            if files.is_empty() {
                return Err(ParseError::InvalidStatement);
            }
            groups.push(OpenGroup { mode, files });
        }
        if groups.is_empty() {
            return Err(ParseError::InvalidStatement);
        }
        Ok(Statement::Open(OpenStatement { span, groups }))
    }

    fn parse_close_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("CLOSE")?;
        let files = self.parse_file_names();
        if files.is_empty() {
            return Err(ParseError::InvalidStatement);
        }
        Ok(Statement::Close(CloseStatement { span, files }))
    }

    fn parse_io_handlers(&mut self, end_word: &str) -> IoHandlers {
        let mut handlers = IoHandlers::default();
        loop {
            if self.is_phrase_at(&["AT", "END"]) {
                self.pos += 2;
                handlers.at_end = Some(self.parse_statement_block());
            } else if self.is_phrase_at(&["NOT", "AT", "END"]) {
                self.pos += 3;
                handlers.not_at_end = Some(self.parse_statement_block());
            } else if self.is_phrase_at(&["INVALID", "KEY"]) {
                self.pos += 2;
                handlers.invalid_key = Some(self.parse_statement_block());
            } else if self.is_phrase_at(&["NOT", "INVALID", "KEY"]) {
                self.pos += 3;
                handlers.not_invalid_key = Some(self.parse_statement_block());
            } else {
                break;
            }
        }
        self.consume_identifier_matching(end_word);
        handlers
    }

    fn parse_read_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("READ")?;
        let file = self.expect_identifier()?;
        self.consume_identifier_matching("NEXT");
        self.consume_identifier_matching("RECORD");
        let into = if self.consume_identifier_matching("INTO") {
            Some(self.parse_primary_expression()?)
        } else {
            None
        };
        let key = if self.consume_identifier_matching("KEY") {
            self.consume_identifier_matching("IS");
            Some(self.parse_primary_expression()?)
        } else {
            None
        };
        let handlers = self.parse_io_handlers("END-READ");
        Ok(Statement::Read(ReadStatement {
            span,
            file,
            into,
            key,
            handlers,
        }))
    }

    fn parse_write_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("WRITE")?;
        let record = self.parse_primary_expression()?;
        let from = if self.consume_identifier_matching("FROM") {
            Some(self.parse_primary_expression()?)
        } else {
            None
        };
        let advancing = self.parse_write_advancing()?;
        let handlers = self.parse_io_handlers("END-WRITE");
        Ok(Statement::Write(WriteStatement {
            span,
            record,
            from,
            advancing,
            handlers,
        }))
    }

    fn parse_write_advancing(&mut self) -> Result<Option<WriteAdvancing>, ParseError> {
        let before = if self.is_identifier_at("BEFORE") {
            true
        } else if self.is_identifier_at("AFTER") {
            false
        } else {
            return Ok(None);
        };
        self.advance();
        if !self.consume_identifier_matching("ADVANCING") {
            return Err(ParseError::InvalidStatement);
        }
        if self.consume_identifier_matching("PAGE") {
            return Ok(Some(WriteAdvancing {
                before,
                lines: None,
            }));
        }
        let lines = self.parse_primary_expression()?;
        self.consume_identifier_matching("LINE");
        self.consume_identifier_matching("LINES");
        Ok(Some(WriteAdvancing {
            before,
            lines: Some(lines),
        }))
    }

    fn parse_start_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("START")?;
        let file = self.expect_identifier()?;
        let key = if self.consume_identifier_matching("KEY") {
            self.consume_identifier_matching("IS");
            let op = self.parse_start_relation();
            Some((op, self.parse_primary_expression()?))
        } else {
            None
        };
        let handlers = self.parse_io_handlers("END-START");
        Ok(Statement::Start(StartStatement {
            span,
            file,
            key,
            handlers,
        }))
    }

    /// Parses the relation of `START ... KEY`; plain `KEY name` means equality.
    fn parse_start_relation(&mut self) -> BinaryOperator {
        self.consume_relational_operator()
            .map(|(op, _)| op)
            .unwrap_or(BinaryOperator::Equal)
    }

    fn parse_stop_run_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.expect_keyword(Keyword::Stop)?.span;
        self.expect_keyword(Keyword::Run)?;
        Ok(Statement::StopRun(span))
    }

    fn parse_goto_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.current_token().ok_or(ParseError::UnexpectedEof)?.span;
        self.advance();
        self.consume_identifier_matching("TO");
        let (target, _) = self.expect_identifier()?;
        Ok(Statement::GoTo(GoToStatement { span, target }))
    }

    fn parse_expression(&mut self) -> Result<Expression, ParseError> {
        self.parse_additive_expression()
    }

    fn parse_additive_expression(&mut self) -> Result<Expression, ParseError> {
        let mut expr = self.parse_multiplicative_expression()?;
        while let Some((op, _op_span)) = self.consume_additive_operator() {
            let right = self.parse_multiplicative_expression()?;
            let span = Span::new(expr.span().file, expr.span().start, right.span().end);
            expr = Expression::BinaryOp {
                left: Box::new(expr),
                op,
                right: Box::new(right),
                span,
            };
        }
        Ok(expr)
    }

    fn parse_multiplicative_expression(&mut self) -> Result<Expression, ParseError> {
        let mut expr = self.parse_unary_expression()?;
        while let Some((op, _op_span)) = self.consume_multiplicative_operator() {
            let right = self.parse_unary_expression()?;
            let span = Span::new(expr.span().file, expr.span().start, right.span().end);
            expr = Expression::BinaryOp {
                left: Box::new(expr),
                op,
                right: Box::new(right),
                span,
            };
        }
        Ok(expr)
    }

    fn parse_unary_expression(&mut self) -> Result<Expression, ParseError> {
        if let Some(op) = self.consume_unary_operator() {
            let operand = self.parse_unary_expression()?;
            let span = Span::new(op.span.file, op.span.start, operand.span().end);
            let unary_op = match op.kind {
                TokenKind::Plus => UnaryOperator::Plus,
                TokenKind::Minus => UnaryOperator::Minus,
                _ => UnaryOperator::Plus,
            };
            Ok(Expression::UnaryOp {
                op: unary_op,
                operand: Box::new(operand),
                span,
            })
        } else {
            self.parse_primary_expression()
        }
    }

    fn parse_primary_expression(&mut self) -> Result<Expression, ParseError> {
        if let Some((value, span)) = self.consume_numeric_literal() {
            return Ok(Expression::NumericLiteral(value, span));
        }
        if let Some(token) = self.current_token() {
            match &token.kind {
                TokenKind::Identifier(name) => {
                    if name == "FUNCTION" {
                        return self.parse_function_call(token.span);
                    }
                    if name == "LENGTH"
                        && self.tokens.get(self.pos + 1).is_some_and(
                            |t| matches!(&t.kind, TokenKind::Identifier(id) if id == "OF"),
                        )
                    {
                        let start = token.span;
                        self.advance();
                        self.advance();
                        let target = self.parse_primary_expression()?;
                        let end = target.span().end;
                        return Ok(Expression::FunctionCall {
                            name: "LENGTH".to_string(),
                            arguments: vec![target],
                            span: Span::new(start.file, start.start, end),
                        });
                    }
                    let mut identifier = name.clone();
                    let span = token.span;
                    self.advance();
                    if is_figurative_constant(&identifier) {
                        return Ok(Expression::FigurativeConstant(identifier, span));
                    }
                    let mut end = span.end;
                    while self.is_identifier_at("OF") || self.is_identifier_at("IN") {
                        let qualifier = if self.consume_identifier_matching("OF") {
                            "OF"
                        } else {
                            self.consume_identifier_matching("IN");
                            "IN"
                        };
                        let (parent, parent_span) = self.expect_identifier()?;
                        identifier.push_str(&format!(" {qualifier} {parent}"));
                        if parent_span.file == span.file {
                            end = parent_span.end;
                        }
                    }
                    if self
                        .current_token()
                        .is_some_and(|token| matches!(token.kind, TokenKind::LParen))
                    {
                        return self.parse_subscript(identifier, span);
                    }
                    Ok(Expression::Identifier(
                        identifier,
                        Span::new(span.file, span.start, end),
                    ))
                }
                TokenKind::NumericLiteral(n) => {
                    let result = Expression::NumericLiteral(n.clone(), token.span);
                    self.advance();
                    Ok(result)
                }
                TokenKind::StringLiteral(s) => {
                    let result = Expression::StringLiteral(s.clone(), token.span);
                    self.advance();
                    Ok(result)
                }
                TokenKind::LParen => {
                    self.advance();
                    let expr = self.parse_expression()?;
                    if let Some(token) = self.current_token()
                        && matches!(token.kind, TokenKind::RParen)
                    {
                        self.advance();
                    }
                    Ok(expr)
                }
                _ => Err(ParseError::unexpected_token("expression", &token.kind)),
            }
        } else {
            Err(ParseError::UnexpectedEof)
        }
    }

    fn parse_subscript(&mut self, name: String, start: Span) -> Result<Expression, ParseError> {
        let base = Expression::Identifier(name.clone(), start);
        self.parse_subscript_on(base, name, start)
    }

    fn parse_subscript_on(
        &mut self,
        base: Expression,
        name: String,
        start: Span,
    ) -> Result<Expression, ParseError> {
        self.advance();
        let mut indices = Vec::new();
        loop {
            if self
                .current_token()
                .is_some_and(|token| matches!(token.kind, TokenKind::Comma))
            {
                self.advance();
                continue;
            }
            if let Some(token) = self.current_token()
                && matches!(token.kind, TokenKind::RParen)
            {
                let end = token.span.end;
                self.advance();
                if indices.is_empty() {
                    return Err(ParseError::InvalidStatement);
                }
                let result = Expression::Subscript {
                    name,
                    indices,
                    span: Span::new(start.file, start.start, end),
                };
                return if self
                    .current_token()
                    .is_some_and(|token| matches!(token.kind, TokenKind::LParen))
                {
                    let nested_start = result.span();
                    let nested_name = expression_reference_name(&result);
                    self.parse_subscript_on(result, nested_name, nested_start)
                } else {
                    Ok(result)
                };
            }
            indices.push(self.parse_expression()?);
            if indices.len() == 1
                && self
                    .current_token()
                    .is_some_and(|token| matches!(token.kind, TokenKind::Colon))
            {
                return self.parse_ref_mod(base.clone(), name, start, indices.remove(0));
            }
        }
    }

    /// Parses the rest of `name(start:[length])`, after the start expression.
    fn parse_ref_mod(
        &mut self,
        base: Expression,
        name: String,
        span_start: Span,
        start: Expression,
    ) -> Result<Expression, ParseError> {
        self.advance();
        let length = if self
            .current_token()
            .is_some_and(|token| matches!(token.kind, TokenKind::RParen))
        {
            None
        } else {
            Some(Box::new(self.parse_expression()?))
        };
        let Some(token) = self.current_token() else {
            return Err(ParseError::UnexpectedEof);
        };
        if !matches!(token.kind, TokenKind::RParen) {
            return Err(ParseError::unexpected_token("')'", &token.kind));
        }
        let end = token.span.end;
        self.advance();
        let result = Expression::RefMod {
            name,
            base: Box::new(base),
            start: Box::new(start),
            length,
            span: Span::new(span_start.file, span_start.start, end),
        };
        if self
            .current_token()
            .is_some_and(|token| matches!(token.kind, TokenKind::LParen))
        {
            let nested_start = result.span();
            let nested_name = match &result {
                Expression::RefMod { name, .. } => name.clone(),
                _ => unreachable!(),
            };
            self.parse_subscript_on(result, nested_name, nested_start)
        } else {
            Ok(result)
        }
    }

    fn parse_initialize_statement(&mut self) -> Result<Statement, ParseError> {
        let span = self.consume_verb("INITIALIZE")?;
        let targets = self.parse_expression_list_until(&["REPLACING"])?;
        if targets.is_empty() {
            return Err(ParseError::InvalidStatement);
        }
        let mut replacing = Vec::new();
        if self.consume_identifier_matching("REPLACING") {
            while let Some(category) = self.consume_initialize_category() {
                self.consume_identifier_matching("DATA");
                self.consume_identifier_matching("BY");
                let value = self.parse_expression()?;
                replacing.push(InitializeReplacing { category, value });
            }
        }
        Ok(Statement::Initialize(InitializeStatement {
            span,
            targets,
            replacing,
        }))
    }

    fn consume_initialize_category(&mut self) -> Option<InitializeCategory> {
        let category = match self.current_token().map(|token| &token.kind) {
            Some(TokenKind::Identifier(id)) => match id.as_str() {
                "ALPHABETIC" => Some(InitializeCategory::Alphabetic),
                "ALPHANUMERIC" => Some(InitializeCategory::Alphanumeric),
                "NUMERIC" => Some(InitializeCategory::Numeric),
                "ALPHANUMERIC-EDITED" => Some(InitializeCategory::AlphanumericEdited),
                "NUMERIC-EDITED" => Some(InitializeCategory::NumericEdited),
                _ => None,
            },
            _ => None,
        };
        if category.is_some() {
            self.advance();
        }
        category
    }

    fn parse_condition(&mut self) -> Result<Condition, ParseError> {
        self.parse_or_condition()
    }

    fn is_condition_name_at(&self) -> bool {
        matches!(
            self.current_token().map(|token| &token.kind),
            Some(TokenKind::Identifier(name)) if self.condition_names.contains(name)
        )
    }

    fn parse_or_condition(&mut self) -> Result<Condition, ParseError> {
        let mut cond = self.parse_and_condition()?;
        while self.consume_identifier_matching("OR") {
            let right = if let Some((left, op)) = last_relation(&cond) {
                if self.is_expression_start() && !self.is_condition_name_at() {
                    let start = self.pos;
                    let starts_with_lparen = matches!(
                        self.current_token().map(|token| &token.kind),
                        Some(TokenKind::LParen)
                    );
                    let expression = self.parse_expression()?;
                    let closed_paren = !starts_with_lparen
                        || self
                            .tokens
                            .get(self.pos.saturating_sub(1))
                            .is_some_and(|token| matches!(token.kind, TokenKind::RParen));
                    let rel_pos = self.pos;
                    let has_rel_or_class = self.consume_relational_operator().is_some()
                        || self.consume_class_condition().is_some();
                    self.pos = rel_pos;
                    if closed_paren && !has_rel_or_class {
                        let span =
                            Span::new(left.span().file, left.span().start, expression.span().end);
                        Condition::Relation {
                            left: left.clone(),
                            op,
                            right: expression,
                            span,
                        }
                    } else {
                        self.pos = start;
                        self.parse_and_condition()?
                    }
                } else {
                    self.parse_and_condition()?
                }
            } else {
                self.parse_and_condition()?
            };
            let span = Span::new(cond.span().file, cond.span().start, right.span().end);
            cond = Condition::Or {
                left: Box::new(cond),
                right: Box::new(right),
                span,
            };
        }
        Ok(cond)
    }

    fn parse_and_condition(&mut self) -> Result<Condition, ParseError> {
        let mut cond = self.parse_relation_condition()?;
        while self.consume_identifier_matching("AND") {
            let right = self.parse_relation_condition()?;
            let span = Span::new(cond.span().file, cond.span().start, right.span().end);
            cond = Condition::And {
                left: Box::new(cond),
                right: Box::new(right),
                span,
            };
        }
        Ok(cond)
    }

    fn parse_relation_condition(&mut self) -> Result<Condition, ParseError> {
        if self.consume_identifier_matching("NOT") {
            let cond = self.parse_relation_condition()?;
            let span = cond.span();
            return Ok(Condition::Not {
                condition: Box::new(cond),
                span,
            });
        }
        if matches!(
            self.current_token().map(|token| &token.kind),
            Some(TokenKind::LParen)
        ) {
            let start = self.pos;
            self.advance();
            if let Ok(cond) = self.parse_condition()
                && matches!(
                    self.current_token().map(|token| &token.kind),
                    Some(TokenKind::RParen)
                )
            {
                self.advance();
                let next_is_expr_or_op = self.current_token().is_some_and(|token| {
                    matches!(
                        token.kind,
                        TokenKind::Plus
                            | TokenKind::Minus
                            | TokenKind::Star
                            | TokenKind::Slash
                            | TokenKind::Power
                            | TokenKind::Eq
                            | TokenKind::Lt
                            | TokenKind::Gt
                            | TokenKind::LtEq
                            | TokenKind::GtEq
                    ) || matches!(
                        &token.kind,
                        TokenKind::Identifier(id)
                            if matches!(id.as_str(), "EQUAL" | "GREATER" | "LESS" | "IS")
                    ) || (matches!(&token.kind, TokenKind::Identifier(id) if id == "NOT")
                        && self.tokens.get(self.pos + 1).is_some_and(|next| {
                            matches!(
                                next.kind,
                                TokenKind::Eq
                                    | TokenKind::Lt
                                    | TokenKind::Gt
                                    | TokenKind::LtEq
                                    | TokenKind::GtEq
                            ) || matches!(
                                &next.kind,
                                TokenKind::Identifier(id)
                                    if matches!(
                                        id.as_str(),
                                        "EQUAL"
                                            | "GREATER"
                                            | "LESS"
                                            | "NUMERIC"
                                            | "ALPHABETIC"
                                            | "ALPHABETIC-LOWER"
                                            | "ALPHABETIC-UPPER"
                                    )
                            )
                        }))
                });
                if !next_is_expr_or_op {
                    return Ok(cond);
                }
            }
            self.pos = start;
        }
        let left = self.parse_expression()?;
        if let Some((op, _op_span)) = self.consume_relational_operator() {
            let right = self.parse_expression()?;
            let span = Span::new(left.span().file, left.span().start, right.span().end);
            Ok(Condition::Relation {
                left,
                op,
                right,
                span,
            })
        } else if let Some((class, negated, end_span)) = self.consume_class_condition() {
            let span = Span::new(left.span().file, left.span().start, end_span.end);
            Ok(Condition::Class {
                operand: left,
                class,
                negated,
                span,
            })
        } else {
            match left {
                Expression::Identifier(name, span) => Ok(Condition::ConditionName {
                    name,
                    indices: Vec::new(),
                    span,
                }),
                Expression::Subscript {
                    name,
                    indices,
                    span,
                } => Ok(Condition::ConditionName {
                    name,
                    indices,
                    span,
                }),
                _ => Err(ParseError::InvalidStatement),
            }
        }
    }

    fn consume_class_condition(&mut self) -> Option<(ClassKind, bool, Span)> {
        let start = self.pos;
        self.consume_identifier_matching("IS");
        let negated = self.consume_identifier_matching("NOT");
        let class = match self.current_token().map(|token| &token.kind) {
            Some(TokenKind::Identifier(id)) => match id.as_str() {
                "NUMERIC" => Some((ClassKind::Numeric, self.current_token()?.span)),
                "ALPHABETIC" => Some((ClassKind::Alphabetic, self.current_token()?.span)),
                "ALPHABETIC-LOWER" => {
                    Some((ClassKind::AlphabeticLower, self.current_token()?.span))
                }
                "ALPHABETIC-UPPER" => {
                    Some((ClassKind::AlphabeticUpper, self.current_token()?.span))
                }
                _ => None,
            },
            _ => None,
        };
        let Some((class, end_span)) = class else {
            self.pos = start;
            return None;
        };
        self.advance();
        Some((class, negated, end_span))
    }

    fn consume_additive_operator(&mut self) -> Option<(BinaryOperator, Span)> {
        if let Some(token) = self.current_token() {
            let op = match token.kind {
                TokenKind::Plus => Some((BinaryOperator::Add, token.span)),
                TokenKind::Minus => Some((BinaryOperator::Subtract, token.span)),
                _ => None,
            };
            if op.is_some() {
                self.advance();
            }
            op
        } else {
            None
        }
    }

    fn consume_multiplicative_operator(&mut self) -> Option<(BinaryOperator, Span)> {
        if let Some(token) = self.current_token() {
            let op = match token.kind {
                TokenKind::Star => Some((BinaryOperator::Multiply, token.span)),
                TokenKind::Slash => Some((BinaryOperator::Divide, token.span)),
                TokenKind::Power => Some((BinaryOperator::Power, token.span)),
                _ => None,
            };
            if op.is_some() {
                self.advance();
            }
            op
        } else {
            None
        }
    }

    fn consume_relational_operator(&mut self) -> Option<(BinaryOperator, Span)> {
        let start = self.pos;
        let first_span = self.current_token()?.span;
        self.consume_identifier_matching("IS");
        let negated = self.consume_identifier_matching("NOT");

        let core = match self.current_token().map(|token| &token.kind) {
            Some(TokenKind::Eq) => {
                self.advance();
                Some(BinaryOperator::Equal)
            }
            Some(TokenKind::Lt) => {
                self.advance();
                Some(BinaryOperator::LessThan)
            }
            Some(TokenKind::Gt) => {
                self.advance();
                Some(BinaryOperator::GreaterThan)
            }
            Some(TokenKind::LtEq) => {
                self.advance();
                Some(BinaryOperator::LessThanOrEqual)
            }
            Some(TokenKind::GtEq) => {
                self.advance();
                Some(BinaryOperator::GreaterThanOrEqual)
            }
            Some(TokenKind::Identifier(id)) if id == "EQUAL" => {
                self.advance();
                self.consume_identifier_matching("TO");
                Some(BinaryOperator::Equal)
            }
            Some(TokenKind::Identifier(id)) if id == "GREATER" => {
                self.advance();
                self.consume_identifier_matching("THAN");
                if self.is_identifier_at("OR")
                    && self.tokens.get(self.pos + 1).is_some_and(
                        |t| matches!(&t.kind, TokenKind::Identifier(id) if id == "EQUAL"),
                    )
                {
                    self.advance();
                    self.advance();
                    self.consume_identifier_matching("TO");
                    Some(BinaryOperator::GreaterThanOrEqual)
                } else {
                    Some(BinaryOperator::GreaterThan)
                }
            }
            Some(TokenKind::Identifier(id)) if id == "LESS" => {
                self.advance();
                self.consume_identifier_matching("THAN");
                if self.is_identifier_at("OR")
                    && self.tokens.get(self.pos + 1).is_some_and(
                        |t| matches!(&t.kind, TokenKind::Identifier(id) if id == "EQUAL"),
                    )
                {
                    self.advance();
                    self.advance();
                    self.consume_identifier_matching("TO");
                    Some(BinaryOperator::LessThanOrEqual)
                } else {
                    Some(BinaryOperator::LessThan)
                }
            }
            _ => None,
        };

        let Some(base) = core else {
            self.pos = start;
            return None;
        };

        let op = if negated {
            match base {
                BinaryOperator::Equal => BinaryOperator::NotEqual,
                BinaryOperator::NotEqual => BinaryOperator::Equal,
                BinaryOperator::LessThan => BinaryOperator::GreaterThanOrEqual,
                BinaryOperator::LessThanOrEqual => BinaryOperator::GreaterThan,
                BinaryOperator::GreaterThan => BinaryOperator::LessThanOrEqual,
                BinaryOperator::GreaterThanOrEqual => BinaryOperator::LessThan,
                other => other,
            }
        } else {
            base
        };
        Some((op, first_span))
    }

    fn consume_unary_operator(&mut self) -> Option<Token> {
        if let Some(token) = self.current_token()
            && matches!(token.kind, TokenKind::Plus | TokenKind::Minus)
        {
            let result = token.clone();
            self.advance();
            return Some(result);
        }
        None
    }

    fn consume_identifier_matching(&mut self, name: &str) -> bool {
        if self.is_identifier_at(name) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn is_keyword_at(&self, keyword: Keyword) -> bool {
        self.current_token()
            .map(|t| matches!(&t.kind, TokenKind::Keyword(k) if *k == keyword))
            .unwrap_or(false)
    }

    fn is_identifier_at(&self, name: &str) -> bool {
        self.current_token()
            .map(|t| matches!(&t.kind, TokenKind::Identifier(id) if id == name))
            .unwrap_or(false)
    }

    fn is_identifier_at_next(&self) -> bool {
        self.current_token()
            .map(|t| matches!(t.kind, TokenKind::Identifier(_)))
            .unwrap_or(false)
    }

    /// A paragraph header is a name and a period that begins a new sentence.
    fn is_paragraph_start(&self) -> bool {
        self.is_identifier_at_next()
            && self
                .tokens
                .get(self.pos + 1)
                .is_some_and(|token| matches!(token.kind, TokenKind::Period))
            && (self.pos == 0 || matches!(self.tokens[self.pos - 1].kind, TokenKind::Period))
            && !self.is_identifier_at("CONTINUE")
            && !self.is_identifier_at("EXIT")
            && !self.is_identifier_at("GOBACK")
    }

    fn is_procedure_section_start(&self) -> bool {
        self.is_identifier_at_next()
            && self
                .tokens
                .get(self.pos + 1)
                .is_some_and(|token| matches!(&token.kind, TokenKind::Keyword(Keyword::Section)))
    }

    fn is_level_number_at(&self) -> bool {
        self.current_token()
            .map(|t| matches!(t.kind, TokenKind::NumericLiteral(_)))
            .unwrap_or(false)
    }
}

fn is_figurative_constant(word: &str) -> bool {
    matches!(
        word,
        "ZERO"
            | "TRUE"
            | "FALSE"
            | "ZEROS"
            | "ZEROES"
            | "SPACE"
            | "SPACES"
            | "HIGH-VALUE"
            | "HIGH-VALUES"
            | "LOW-VALUE"
            | "LOW-VALUES"
            | "QUOTE"
            | "QUOTES"
            | "NULL"
            | "NULLS"
    )
}

impl Expression {
    fn span(&self) -> Span {
        match self {
            Expression::Identifier(_, span) => *span,
            Expression::NumericLiteral(_, span) => *span,
            Expression::StringLiteral(_, span) => *span,
            Expression::FigurativeConstant(_, span) => *span,
            Expression::Subscript { span, .. } | Expression::RefMod { span, .. } => *span,
            Expression::FunctionCall { span, .. } => *span,
            Expression::BinaryOp { span, .. } => *span,
            Expression::UnaryOp { span, .. } => *span,
        }
    }
}

fn expression_reference_name(expression: &Expression) -> String {
    match expression {
        Expression::Identifier(name, _) => name.clone(),
        Expression::Subscript { name, indices, .. } => format!(
            "{}({})",
            name,
            indices
                .iter()
                .map(expression_reference_name)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Expression::RefMod {
            name,
            start,
            length,
            ..
        } => match length {
            Some(length) => format!(
                "{}({}:{})",
                name,
                expression_reference_name(start),
                expression_reference_name(length)
            ),
            None => format!("{}({}:)", name, expression_reference_name(start)),
        },
        _ => "<expression>".to_string(),
    }
}

fn has_decimal_point_is_comma(tokens: &[Token]) -> bool {
    let mut i = 0;
    while i < tokens.len() {
        if matches!(&tokens[i].kind, TokenKind::Identifier(id) if id == "DECIMAL-POINT") {
            let mut next = i + 1;
            if tokens
                .get(next)
                .is_some_and(|t| matches!(&t.kind, TokenKind::Identifier(id) if id == "IS"))
            {
                next += 1;
            }
            if tokens
                .get(next)
                .is_some_and(|t| matches!(&t.kind, TokenKind::Identifier(id) if id == "COMMA"))
            {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn is_usage_word(word: &str) -> bool {
    matches!(
        word,
        "DISPLAY"
            | "COMP"
            | "COMP-1"
            | "COMP-2"
            | "COMP-3"
            | "COMP-4"
            | "COMP-5"
            | "COMPUTATIONAL"
            | "COMPUTATIONAL-1"
            | "COMPUTATIONAL-2"
            | "COMPUTATIONAL-3"
            | "COMPUTATIONAL-4"
            | "COMPUTATIONAL-5"
            | "BINARY"
            | "PACKED-DECIMAL"
    )
}

fn is_data_clause_start(token: Option<&Token>) -> bool {
    let Some(token) = token else {
        return true;
    };
    match &token.kind {
        TokenKind::Picture | TokenKind::Period => true,
        TokenKind::Identifier(id) => {
            matches!(
                id.as_str(),
                "VALUE"
                    | "VALUES"
                    | "OCCURS"
                    | "INDEXED"
                    | "REDEFINES"
                    | "USAGE"
                    | "ASCENDING"
                    | "DESCENDING"
                    | "SIGN"
                    | "BLANK"
                    | "JUSTIFIED"
                    | "JUST"
                    | "SYNCHRONIZED"
                    | "SYNC"
            ) || is_usage_word(id)
        }
        _ => false,
    }
}

fn last_relation(condition: &Condition) -> Option<(&Expression, BinaryOperator)> {
    match condition {
        Condition::Relation { left, op, .. } => Some((left, *op)),
        Condition::And { right, .. } | Condition::Or { right, .. } => last_relation(right),
        Condition::Not { condition, .. } => last_relation(condition),
        Condition::ConditionName { .. } | Condition::Class { .. } => None,
    }
}

impl Condition {
    fn span(&self) -> Span {
        match self {
            Condition::ConditionName { span, .. } => *span,
            Condition::Class { span, .. } => *span,
            Condition::Relation { span, .. } => *span,
            Condition::And { span, .. } => *span,
            Condition::Or { span, .. } => *span,
            Condition::Not { span, .. } => *span,
        }
    }
}
