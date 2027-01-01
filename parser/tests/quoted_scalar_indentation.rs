use saphyr_parser::{Event, Parser, ScanError};

/// Collects the values of the scalar events, or the first error.
fn scalars(input: &str) -> Result<Vec<String>, ScanError> {
    let mut values = Vec::new();
    for event in Parser::new_from_str(input) {
        if let Event::Scalar(value, ..) = event?.0 {
            values.push(value.into_owned());
        }
    }
    Ok(values)
}

#[test]
fn quoted_scalar_in_sequence_needs_indented_continuation_lines() {
    // A node in a block sequence entry is indented by one more column than the `-`
    // (YAML 1.2.2, 8.2.1), so the continuation lines of a multi-line quoted scalar must be
    // indented further than the `-`, as they already must be for a mapping value.
    for input in [
        "- 'multi\nline'\n",
        "- \"multi\nline\"\n",
        "- &a 'multi\nline'\n",
        "- - 'multi\n  line'\n",
        "- - \"multi\n  line\"\n",
        "-   - 'multi\n    line'\n",
        "a:\n  - - 'multi\n    line'\n",
    ] {
        let err = scalars(input).expect_err(input);
        assert_eq!(
            err.info(),
            "invalid indentation in quoted scalar",
            "{input:?}"
        );
    }
}

#[test]
fn quoted_scalar_in_sequence_with_indented_continuation_lines() {
    for (input, expected) in [
        ("- 'multi\n line'\n", vec!["multi line"]),
        ("- \"multi\n line\"\n", vec!["multi line"]),
        ("- - 'multi\n   line'\n", vec!["multi line"]),
        ("-   - 'multi\n     line'\n", vec!["multi line"]),
        ("a:\n- 'multi\n line'\n", vec!["a", "multi line"]),
        ("-\n  'multi\n line'\n", vec!["multi line"]),
    ] {
        assert_eq!(scalars(input).unwrap(), expected, "{input:?}");
    }
}
