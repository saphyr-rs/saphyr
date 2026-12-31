#![allow(clippy::bool_assert_comparison)]
#![allow(clippy::float_cmp)]

use saphyr_parser::{Event, Parser, ScanError};

/// Run the parser through the string, returning all the scalars, and collecting their spans to strings.
fn run_parser_and_deref_scalar_spans(input: &str) -> Result<Vec<(String, String)>, ScanError> {
    let mut events = vec![];
    for x in Parser::new_from_str(input) {
        let x = x?;
        if let Event::Scalar(s, ..) = x.0 {
            let start = x.1.start.index();
            let end = x.1.end.index();
            let input_s = input.chars().skip(start).take(end - start).collect();
            events.push((s.into(), input_s));
        }
    }
    Ok(events)
}

/// Run the parser through the string, returning all the scalars, and collecting their spans to strings.
fn run_parser_and_deref_seq_spans(input: &str) -> Result<Vec<String>, ScanError> {
    let mut events = vec![];
    let mut start_stack = vec![];
    for x in Parser::new_from_str(input) {
        let x = x?;
        match x.0 {
            Event::SequenceStart(_, _) => start_stack.push(x.1.start.index()),
            Event::SequenceEnd => {
                let start = start_stack.pop().unwrap();
                let end = x.1.end.index();
                let input_s = input.chars().skip(start).take(end - start).collect();
                events.push(input_s);
            }
            _ => {}
        }
    }
    Ok(events)
}

fn deref_pairs(pairs: &[(String, String)]) -> Vec<(&str, &str)> {
    pairs
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect()
}

#[test]
fn test_plain() {
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: bar").unwrap()),
        [("foo", "foo"), ("bar", "bar"),]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: bar ").unwrap()),
        [("foo", "foo"), ("bar", "bar"),]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo :  \t  bar\t ").unwrap()),
        [("foo", "foo"), ("bar", "bar"),]
    );

    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo :  \n  - bar\n  - baz\n ").unwrap()),
        [("foo", "foo"), ("bar", "bar"), ("baz", "baz")]
    );
}

#[test]
fn test_plain_utf8() {
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("a: 你好").unwrap()),
        [("a", "a"), ("你好", "你好")]
    );
}

#[test]
fn test_quoted() {
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans(r#"foo: "bar""#).unwrap()),
        [("foo", "foo"), ("bar", r#""bar""#),]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans(r"foo: 'bar'").unwrap()),
        [("foo", "foo"), ("bar", r"'bar'"),]
    );

    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans(r#"foo: "bar ""#).unwrap()),
        [("foo", "foo"), ("bar ", r#""bar ""#),]
    );
}

#[test]
fn test_quoted_ends_at_closing_quote() {
    for (input, expected) in [
        ("foo: 'bar'  # baz\n", [("foo", "foo"), ("bar", "'bar'")]),
        ("foo: \"bar\"\t \n", [("foo", "foo"), ("bar", "\"bar\"")]),
        ("'foo'  : \"bar\"", [("foo", "'foo'"), ("bar", "\"bar\"")]),
        ("- 'foo' \n- 'bar' ", [("foo", "'foo'"), ("bar", "'bar'")]),
        (
            "['foo' , \"bar\" # baz\n]",
            [("foo", "'foo'"), ("bar", "\"bar\"")],
        ),
        (
            "{'foo' : 'é\n  b' }",
            [("foo", "'foo'"), ("é b", "'é\n  b'")],
        ),
        (
            "foo: !!str 'bar' # baz",
            [("foo", "foo"), ("bar", "!!str 'bar'")],
        ),
    ] {
        assert_eq!(
            deref_pairs(&run_parser_and_deref_scalar_spans(input).unwrap()),
            expected,
            "input {input:?}"
        );
    }
}

#[test]
fn test_flow_collection_ends_at_closing_bracket() {
    assert_eq!(
        run_parser_and_deref_seq_spans("foo: [a, [b ] , c ]  # d\n").unwrap(),
        ["[b ]", "[a, [b ] , c ]"]
    );

    let input = "- {a: {b: c } } # d\n";
    let ends: Vec<_> = Parser::new_from_str(input)
        .map(Result::unwrap)
        .filter(|(event, _)| matches!(event, Event::MappingEnd))
        .map(|(_, span)| &input[span.start.index()..span.end.index()])
        .collect();
    assert_eq!(ends, ["}", "}"]);
}

#[test]
fn test_flow_mapping_ends_at_closing_brace_after_trailing_comma() {
    for input in ["{a: b,}", "{a: b , # c\n}", "{a,}", "{a: b}", "{}"] {
        let (_, span) = Parser::new_from_str(input)
            .map(Result::unwrap)
            .find(|(event, _)| matches!(event, Event::MappingEnd))
            .unwrap();
        assert_eq!(
            &input[span.start.index()..span.end.index()],
            "}",
            "input {input:?}"
        );
        assert_eq!(span.end.index(), input.len(), "input {input:?}");
    }
}

#[test]
fn test_indentless_seq_end_is_empty() {
    // The token after the sequence is the `?` of the next key.
    let input = "a:\n- b\n? c\n: d\n";
    let (_, span) = Parser::new_from_str(input)
        .map(Result::unwrap)
        .find(|(event, _)| matches!(event, Event::SequenceEnd))
        .unwrap();
    assert_eq!((span.start.index(), span.end.index()), (7, 7));
}

#[test]
fn test_literal() {
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: |\n  bar").unwrap()),
        [("foo", "foo"), ("bar\n", "|\n  bar"),]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: |\n  bar\n  more").unwrap()),
        [("foo", "foo"), ("bar\nmore\n", "|\n  bar\n  more"),]
    );
}

#[test]
fn test_block() {
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: >\n  bar").unwrap()),
        [("foo", "foo"), ("bar\n", ">\n  bar"),]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: >\n  bar\n  more").unwrap()),
        [("foo", "foo"), ("bar more\n", ">\n  bar\n  more"),]
    );
}

#[test]
fn test_block_scalar_header() {
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: |-2 # c\n   bar").unwrap()),
        [("foo", "foo"), (" bar", "|-2 # c\n   bar"),]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: >+\n  bar\n\n").unwrap()),
        [("foo", "foo"), ("bar\n\n", ">+\n  bar\n\n"),]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: |\nbar: !!str |\n  baz").unwrap()),
        [
            ("foo", "foo"),
            ("", "|\n"),
            ("bar", "bar"),
            ("baz\n", "!!str |\n  baz"),
        ]
    );
}

#[test]
fn test_seq() {
    assert_eq!(
        run_parser_and_deref_seq_spans("[a, b]").unwrap(),
        ["[a, b]"]
    );
    assert_eq!(
        run_parser_and_deref_seq_spans("- a\n- b").unwrap(),
        ["- a\n- b"]
    );
    assert_eq!(
        run_parser_and_deref_seq_spans("foo:\n  - a\n  - b").unwrap(),
        ["- a\n  - b"]
    );
    assert_eq!(
        run_parser_and_deref_seq_spans("foo:\n  - a\n  - bar:\n    - b\n    - c").unwrap(),
        ["b\n    - c", "- a\n  - bar:\n    - b\n    - c"]
    );
}

#[test]
fn test_literal_utf8() {
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: |\n  你好").unwrap()),
        [("foo", "foo"), ("你好\n", "|\n  你好"),]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: |\n  one:你好\n  two:你好").unwrap()),
        [
            ("foo", "foo"),
            ("one:你好\ntwo:你好\n", "|\n  one:你好\n  two:你好"),
        ]
    );
}

#[test]
fn test_block_utf8() {
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: >\n  你好").unwrap()),
        [("foo", "foo"), ("你好\n", ">\n  你好")],
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: >\n  one:你好\n  two:你好").unwrap()),
        [
            ("foo", "foo"),
            ("one:你好 two:你好\n", ">\n  one:你好\n  two:你好")
        ],
    );
}

#[test]
fn test_node_properties() {
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: !!str bar").unwrap()),
        [("foo", "foo"), ("bar", "!!str bar")]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: &a !!str bar").unwrap()),
        [("foo", "foo"), ("bar", "&a !!str bar")]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: !!str &a\n  bar").unwrap()),
        [("foo", "foo"), ("bar", "!!str &a\n  bar")]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("!a foo: bar").unwrap()),
        [("foo", "!a foo"), ("bar", "bar")]
    );
    assert_eq!(
        run_parser_and_deref_seq_spans("foo: !!seq [a]").unwrap(),
        ["!!seq [a]"]
    );
    assert_eq!(
        run_parser_and_deref_seq_spans("foo: &a\n  - a").unwrap(),
        ["&a\n  - a"]
    );
}

#[test]
fn test_empty_node_properties() {
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: !!str").unwrap()),
        [("foo", "foo"), ("", "!!str")]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("foo: &a !!str\nbar: baz").unwrap()),
        [
            ("foo", "foo"),
            ("", "&a !!str"),
            ("bar", "bar"),
            ("baz", "baz")
        ]
    );
    assert_eq!(
        deref_pairs(&run_parser_and_deref_scalar_spans("[&a , !b ]").unwrap()),
        [("", "&a"), ("", "!b")]
    );
}

#[test]
fn test_marker_position() {
    // `é` is one character but two bytes.
    let (_, span) = Parser::new_from_str("é: x")
        .map(Result::unwrap)
        .find(|(event, _)| matches!(event, Event::Scalar(s, ..) if s == "x"))
        .unwrap();
    assert_eq!(
        (span.start.index(), span.start.line(), span.start.col()),
        (3, 1, 3)
    );
}

#[test]
fn test_reserved_directive_utf8_span_matches_iter() {
    let cases = [
        "%あいう\n---\nx\n",
        "%FOO あいう bar\n---\nx\n",
        "%é\t😀\n---\nx\n",
    ];
    for input in cases {
        let str_events: Vec<_> = Parser::new_from_str(input)
            .collect::<Result<_, _>>()
            .unwrap();
        let iter_events: Vec<_> = Parser::new_from_iter(input.chars())
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(str_events, iter_events, "input: {input:?}");

        let (_, span) = str_events
            .iter()
            .find(|(event, _)| matches!(event, Event::Scalar(s, ..) if s == "x"))
            .unwrap();
        let expected_index = input.chars().count() - 2; // before "x\n"
        assert_eq!(
            (span.start.index(), span.start.line(), span.start.col()),
            (expected_index, 3, 0),
            "input: {input:?}"
        );
    }

    // Error on the same line after a non-ASCII reserved directive must report char column.
    let input = "%あいう \u{FEFF}x\n---\n";
    let str_err = Parser::new_from_str(input).find_map(Result::err).unwrap();
    let iter_err = Parser::new_from_iter(input.chars())
        .find_map(Result::err)
        .unwrap();
    assert_eq!(str_err, iter_err);
    assert_eq!(
        (
            str_err.marker().index(),
            str_err.marker().line(),
            str_err.marker().col()
        ),
        (5, 1, 5)
    );
}
