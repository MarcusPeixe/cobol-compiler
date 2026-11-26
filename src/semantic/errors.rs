use crate::diagnostics::Diagnostic;
use crate::semantic::DataType;
use crate::source::Span;

pub(crate) const IDENTIFIER_DUPLICATE: &str = "cobol::semantic::identifier_duplicate";
pub(crate) const MOVE_INCOMPATIBLE: &str = "cobol::semantic::move_incompatible";
pub(crate) const UNDEFINED_IDENTIFIER: &str = "cobol::semantic::undefined_identifier";
pub(crate) const AMBIGUOUS_IDENTIFIER: &str = "cobol::semantic::ambiguous_identifier";
pub(crate) const UNDEFINED_PARAGRAPH: &str = "cobol::semantic::undefined_paragraph";
pub(crate) const FILE_NOT_DECLARED: &str = "cobol::semantic::file_not_declared";
pub(crate) const INVALID_PICTURE: &str = "cobol::semantic::invalid_picture";
pub(crate) const TYPE_MISMATCH: &str = "cobol::semantic::type_mismatch";
pub(crate) const NUMERIC_OPERAND_REQUIRED: &str = "cobol::semantic::numeric_operand_required";

pub(crate) fn duplicate_identifier(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        IDENTIFIER_DUPLICATE,
        format!("Identifier '{name}' is declared more than once"),
    )
    .with_span(span)
}

pub(crate) fn undefined_identifier(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        UNDEFINED_IDENTIFIER,
        format!("Identifier '{name}' is not defined"),
    )
    .with_span(span)
}

pub(crate) fn ambiguous_identifier(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        AMBIGUOUS_IDENTIFIER,
        format!("Identifier '{name}' is ambiguous; qualify it with OF or IN"),
    )
    .with_span(span)
}

pub(crate) fn undefined_paragraph(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        UNDEFINED_PARAGRAPH,
        format!("Paragraph '{name}' is not defined"),
    )
    .with_span(span)
}

pub(crate) fn incompatible_move(source: &str, target: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        MOVE_INCOMPATIBLE,
        format!("Cannot MOVE {source} to {target}"),
    )
    .with_span(span)
}

pub(crate) fn invalid_picture(picture: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        INVALID_PICTURE,
        format!("Invalid PICTURE clause '{picture}'"),
    )
    .with_span(span)
}

pub(crate) fn numeric_operand_required(span: Span) -> Diagnostic {
    Diagnostic::error(
        NUMERIC_OPERAND_REQUIRED,
        "Numeric operand required for arithmetic operation",
    )
    .with_span(span)
}

pub(crate) fn file_not_declared(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(FILE_NOT_DECLARED, format!("File '{name}' is not declared")).with_span(span)
}

pub(crate) fn type_mismatch(span: Span, left: DataType, right: DataType) -> Diagnostic {
    Diagnostic::error(
        TYPE_MISMATCH,
        format!("Cannot compare values of type {left:?} and {right:?}"),
    )
    .with_span(span)
}

pub(crate) const SUBSCRIPT_ON_NON_TABLE: &str = "cobol::semantic::subscript_on_non_table";
pub(crate) const SUBSCRIPT_COUNT: &str = "cobol::semantic::subscript_count";
pub(crate) const SUBSCRIPT_OUT_OF_BOUNDS: &str = "cobol::semantic::subscript_out_of_bounds";
pub(crate) const INVALID_SUBSCRIPT_VALUE: &str = "cobol::semantic::invalid_subscript_value";
pub(crate) const INVALID_OCCURS: &str = "cobol::semantic::invalid_occurs";
pub(crate) const VALUE_TYPE_MISMATCH: &str = "cobol::semantic::value_type_mismatch";
pub(crate) const VALUE_TOO_LONG: &str = "cobol::semantic::value_too_long";
pub(crate) const GROUP_WITH_PICTURE: &str = "cobol::semantic::group_with_picture";
pub(crate) const MISSING_PICTURE: &str = "cobol::semantic::missing_picture";
pub(crate) const NOT_A_RECORD: &str = "cobol::semantic::not_a_record";
pub(crate) const SEARCH_REQUIRES_TABLE: &str = "cobol::semantic::search_requires_table";
pub(crate) const INVALID_FILE_KEY: &str = "cobol::semantic::invalid_file_key";
pub(crate) const INVALID_OPERAND_TYPE: &str = "cobol::semantic::invalid_operand_type";
pub(crate) const INVALID_REDEFINES: &str = "cobol::semantic::invalid_redefines";
pub(crate) const NOT_A_CONDITION_NAME: &str = "cobol::semantic::not_a_condition_name";

pub(crate) fn not_a_condition_name(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        NOT_A_CONDITION_NAME,
        format!("'{name}' is used as a condition but is not a level-88 condition-name"),
    )
    .with_span(span)
}

pub(crate) fn subscript_on_non_table(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        SUBSCRIPT_ON_NON_TABLE,
        format!("'{name}' is subscripted but is not part of a table (no OCCURS)"),
    )
    .with_span(span)
}

pub(crate) fn subscript_count(name: &str, expected: usize, found: usize, span: Span) -> Diagnostic {
    Diagnostic::error(
        SUBSCRIPT_COUNT,
        format!("'{name}' needs {expected} subscript(s) but {found} given"),
    )
    .with_span(span)
}

pub(crate) fn subscript_out_of_bounds(
    name: &str,
    index: &str,
    bound: usize,
    span: Span,
) -> Diagnostic {
    Diagnostic::error(
        SUBSCRIPT_OUT_OF_BOUNDS,
        format!("Subscript {index} for '{name}' is outside the range 1..={bound}"),
    )
    .with_span(span)
}

pub(crate) fn invalid_subscript_value(span: Span) -> Diagnostic {
    Diagnostic::error(
        INVALID_SUBSCRIPT_VALUE,
        "Subscript must be an integer value",
    )
    .with_span(span)
}

pub(crate) fn invalid_file_key(name: &str, file: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        INVALID_FILE_KEY,
        format!("'{name}' is not a key declared for file '{file}'"),
    )
    .with_span(span)
}

pub(crate) fn invalid_operand_type(expected: &str, actual: DataType, span: Span) -> Diagnostic {
    Diagnostic::error(
        INVALID_OPERAND_TYPE,
        format!("Expected {expected} operand, found {actual:?}"),
    )
    .with_span(span)
}

pub(crate) fn invalid_redefines(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        INVALID_REDEFINES,
        format!("REDEFINES target '{name}' must be an earlier item at the same level"),
    )
    .with_span(span)
}

pub(crate) fn invalid_occurs(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        INVALID_OCCURS,
        format!("OCCURS count of '{name}' must be a positive integer"),
    )
    .with_span(span)
}

pub(crate) fn value_type_mismatch(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        VALUE_TYPE_MISMATCH,
        format!("VALUE of '{name}' does not match its PICTURE category"),
    )
    .with_span(span)
}

pub(crate) fn value_too_long(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        VALUE_TOO_LONG,
        format!("VALUE of '{name}' does not fit its PICTURE"),
    )
    .with_span(span)
}

pub(crate) fn group_with_picture(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        GROUP_WITH_PICTURE,
        format!("Group item '{name}' cannot have a PICTURE clause"),
    )
    .with_span(span)
}

pub(crate) fn missing_picture(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        MISSING_PICTURE,
        format!("Elementary item '{name}' requires a PICTURE clause"),
    )
    .with_span(span)
}

pub(crate) fn not_a_record(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        NOT_A_RECORD,
        format!("'{name}' is not a record of a file declared in the FILE SECTION"),
    )
    .with_span(span)
}

pub(crate) fn search_requires_table(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        SEARCH_REQUIRES_TABLE,
        format!("SEARCH requires a table item with OCCURS, but '{name}' has none"),
    )
    .with_span(span)
}
