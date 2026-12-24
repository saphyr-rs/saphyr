use saphyr_parser::{Event, Parser};

fn scalars(input: &str) -> Vec<String> {
    Parser::new_from_str(input)
        .filter_map(|item| match item.expect("input is valid").0 {
            Event::Scalar(value, ..) => Some(value.into_owned()),
            _ => None,
        })
        .collect()
}

/// A comment that is less indented than the content ends the scalar, even if the scalar is empty.
#[test]
fn comment_after_empty_scalar_with_indentation_indicator() {
    assert_eq!(scalars("|2\n# c\n"), [""]);
    assert_eq!(scalars("- |2\n # c\n- b\n"), ["", "b"]);
    assert_eq!(
        scalars("a:\n  b: >4-\n    # c\n  d: e\n"),
        ["a", "b", "", "d", "e"]
    );
    assert_eq!(scalars("- |2+\n\n # c\n- b\n"), ["\n", "b"]);
}

/// `#` at the indentation of the content is content.
#[test]
fn hash_at_content_indentation() {
    assert_eq!(scalars("- |2\n  # c\n- b\n"), ["# c\n", "b"]);
}

/// Anything else there is still an error.
#[test]
fn other_text_after_empty_scalar_with_indentation_indicator() {
    assert!(Parser::new_from_str("- |2\n x\n- b\n").any(|item| item.is_err()));
}

/// Without an indicator, the empty lines must not be indented more than the comment, see
/// yaml-test-suite S98Z.
#[test]
fn comment_less_indented_than_leading_empty_lines() {
    assert!(Parser::new_from_str("- |\n   \n # c\n- b\n").any(|item| item.is_err()));
}
