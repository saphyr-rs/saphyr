pub mod testing;

use testing::try_scalars;

use saphyr_parser::{Event, Parser, ScalarStyle, ScanError};

// Regression guards for StrInput::next_can_be_plain_scalar simplification.
// YAML 1.2 7.3.3: indicator characters can end a plain scalar in certain positions.

#[test]
fn colon_followed_by_space_ends_plain_scalar_not_part_of_value() {
    // After "foo:", seeing "a: b" means the colon after 'a' is treated as YAML syntax,
    // not as part of the plain scalar. Without a newline/indentation or flow braces,
    // this input is invalid in YAML and our parser must error (it must NOT accept
    // "a: b" as a single scalar value).
    let s = "foo: a: b\n";

    let it = Parser::new_from_str(s);
    let mut got_err: Option<ScanError> = None;
    for res in it {
        if let Err(e) = res {
            got_err = Some(e);
            break;
        }
    }
    let err = got_err.expect("no error on inline nested mapping without indentation");
    assert_eq!(err.info(), "mapping values are not allowed in this context");
}

#[test]
fn colon_without_space_is_part_of_scalar_value() {
    // When there is no blank after ':', the ':' is part of the plain scalar (7.3.3).
    // Here the value should be the single scalar "a:b".
    let s = "k: a:b\n";
    let events: Vec<_> = Parser::new_from_str(s).map(|r| r.unwrap().0).collect();
    assert_eq!(
        events,
        vec![
            Event::StreamStart,
            Event::DocumentStart(false),
            Event::MappingStart(0, None),
            Event::Scalar("k".into(), ScalarStyle::Plain, 0, None),
            Event::Scalar("a:b".into(), ScalarStyle::Plain, 0, None),
            Event::MappingEnd,
            Event::DocumentEnd,
            Event::StreamEnd,
        ]
    );
}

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
fn dash_continuing_plain_scalar_may_precede_flow_indicator() {
    // Only the first character of a plain scalar restricts what may follow a `-`.
    for (input, expected) in [
        ("[a -]", &["a -"][..]),
        ("[a\n-]", &["a -"]),
        ("[a -, b]", &["a -", "b"]),
        ("[a  -  ]", &["a  -"]),
        ("{a -}", &["a -", ""]),
        ("{a -: b -}", &["a -", "b -"]),
    ] {
        assert_eq!(scalars(input).unwrap(), expected, "{input:?}");
    }
}

#[test]
fn plain_scalar_cannot_start_with_dash_followed_by_flow_indicator() {
    for input in ["[-]", "[a, -]", "{-}", "[a,\n-]"] {
        let err = scalars(input).unwrap_err();
        assert_eq!(
            err.info(),
            "plain scalar cannot start with '-' followed by ,[]{}",
            "{input:?}"
        );
    }
}

#[test]
fn plain_scalar_cannot_start_with_block_scalar_indicator_in_flow() {
    for (input, expected) in [
        ("[| a]", "unexpected character: `|'"),
        ("[>]", "unexpected character: `>'"),
        ("{| a}", "unexpected character: `|'"),
        ("{x: |\n a}", "unexpected character: `|'"),
        ("[a, >-\n b]", "unexpected character: `>'"),
    ] {
        let err = scalars(input).unwrap_err();
        assert_eq!(err.info(), expected, "{input:?}");
    }

    for (input, expected) in [
        ("[a|b, a >b]", &["a|b", "a >b"][..]),
        ("[\"| a\"]", &["| a"]),
        ("- |\n [| a]\n", &["[| a]\n"]),
    ] {
        assert_eq!(scalars(input).unwrap(), expected, "{input:?}");
    }
}

#[test]
fn tab_in_block_literal_body_is_allowed() {
    // A tab in the body of a literal block scalar (|) should be accepted.
    let yaml = "key: |\n  a\tb"; // 'a\tb' inside the block content
    let scalars = try_scalars(yaml).expect("parser should accept tab inside block scalar body");
    // Literal style preserves newlines; a single content line ends with a trailing \n
    assert_eq!(scalars, vec!["key".to_string(), "a\tb\n".to_string()]);
}

#[test]
fn tab_in_block_folded_body_is_allowed() {
    // A tab in the body of a folded block scalar (>) should be accepted as content.
    let yaml = "key: >\n  a\tb";
    let scalars =
        try_scalars(yaml).expect("parser should accept tab inside folded block scalar body");
    // For a single content line, folded and literal both end with a trailing \n
    assert_eq!(scalars, vec!["key".to_string(), "a\tb\n".to_string()]);
}

#[test]
fn tab_at_start_of_block_scalar_is_rejected() {
    // If the first content character of the block scalar is a tab, it must be rejected.
    // This means the content line starts with a tab instead of spaces for indentation.
    let yaml = "key: |\n\tvalue";

    let mut got_err: Option<ScanError> = None;
    for item in Parser::new_from_str(yaml) {
        match item {
            Ok(_) => continue,
            Err(e) => {
                got_err = Some(e);
                break;
            }
        }
    }

    let err =
        got_err.expect("expected a ScanError due to leading tab at start of block scalar content");
    // The scanner has a specific error for this case.
    assert!(
        err.info()
            .contains("a block scalar content cannot start with a tab"),
        "unexpected error message: {}",
        err.info()
    );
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
        let err = try_scalars(input).expect_err(input);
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
        assert_eq!(try_scalars(input).unwrap(), expected, "{input:?}");
    }
}

/// Comment intercepting the multiline text is invalid YAML (case BS4K)
#[test]
fn bs4k_comment_between_plain_scalar_lines_should_fail() {
    let yaml = r#"word1  # comment
word2
"#;

    let parser = Parser::new_from_str(yaml);
    for next in parser {
        match next {
            Ok((Event::DocumentEnd, _)) => {
                panic!("Document end before any error");
            }
            Err(err) => {
                assert_eq!(
                    err.info(),
                    "comment intercepting the multiline text",
                    "BS4K: comment intercepting the multiline text is invalid YAML"
                );
                break; // fine
            }
            _ => {}
        }
    }
}

#[test]
fn bs4k_comment_between_plain_scalar_lines_in_map_should_fail() {
    let yaml = r#"
key: word1  # comment
  word2
"#;

    let parser = Parser::new_from_str(yaml);
    let mut got_error = false;
    for next in parser {
        if let Err(err) = next {
            assert_eq!(
                err.info(),
                "comment intercepting the multiline text",
                "BS4K: comment intercepting the multiline text is invalid YAML in a map"
            );
            got_error = true;
            break;
        }
    }
    assert!(got_error, "Should have encountered BS4K error in map");
}

#[test]
fn multiline_plain_scalar_in_map_without_comment_is_valid() {
    let yaml = r#"
key: word1
  word2
"#;

    let parser = Parser::new_from_str(yaml);
    let mut events = Vec::new();
    for next in parser {
        events.push(next.unwrap().0);
    }

    assert!(events.contains(&Event::Scalar(
        "word1 word2".into(),
        ScalarStyle::Plain,
        0,
        None
    )));
}
