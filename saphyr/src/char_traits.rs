//! Holds functions to determine if a character belongs to a specific character set.

/// Check whether `c` is printable per YAML 1.2 (`c-printable`).
///
/// ```no_compile
///     #x9 | #xA | #xD | [#x20-#x7E]          /* 8 bit */
///   | #x85 | [#xA0-#xD7FF] | [#xE000-#xFFFD] /* 16 bit */
///   | [#x10000-#x10FFFF]                     /* 32 bit */
/// ```
#[inline]
pub(crate) fn is_printable(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\r'
            | '\x20'..='\x7e'
            | '\u{0085}'
            | '\u{00a0}'..='\u{d7ff}'
            | '\u{e000}'..='\u{fffd}'
            | '\u{10000}'..='\u{10ffff}'
    )
}

/// Check whether `c` is a YAML line-break character (`\n`, `\r`, U+0085 NEL, U+2028 LS, U+2029 PS).
#[inline]
pub(crate) fn is_yaml_line_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{0085}' | '\u{2028}' | '\u{2029}')
}

/// Check if the string can be expressed as a valid literal block scalar.
///
/// Every character must be YAML 1.2 printable, excluding `#xFEFF` (BOM, disallowed inside a
/// document outside quoted scalars) and non-LF line breaks (`#xD`, `#x85`, `#x2028`, `#x2029`),
/// which parsers that recognize them as line breaks normalize or treat as terminating an indented
/// block.
#[inline]
pub(crate) fn is_valid_literal_block_scalar(string: &str) -> bool {
    string
        .chars()
        .all(|c| is_printable(c) && c != '\u{feff}' && (c == '\n' || !is_yaml_line_break(c)))
}

/// Check if the string can be written verbatim on a single line inside YAML single quotes.
///
/// Every character must be YAML 1.2 printable and not a YAML line break (`\n`, `\r`, `#x85`,
/// `#x2028`, `#x2029`), since line breaks may be folded by parsers and non-printable characters
/// cannot be escaped in single-quoted scalars.
#[inline]
pub(crate) fn is_valid_single_quoted_scalar(string: &str) -> bool {
    string
        .chars()
        .all(|c| is_printable(c) && !is_yaml_line_break(c))
}
