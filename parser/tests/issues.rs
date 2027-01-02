pub mod testing;

use testing::{parse_events, parse_events_and_spans};

use saphyr::Marker;
use saphyr_parser::{Event, ScalarStyle, Span};

#[test]
fn test_pr12() {
    assert_eq!(
        parse_events("---\n- |\n  a").unwrap(),
        [
            Event::StreamStart,
            Event::DocumentStart(true),
            Event::SequenceStart(0, None),
            Event::Scalar("a\n".into(), ScalarStyle::Literal, 0, None),
            Event::SequenceEnd,
            Event::DocumentEnd,
            Event::StreamEnd,
        ]
    );
}

#[test]
fn test_issue14() {
    // The following input creates an infinite loop.
    // https://github.com/saphyr-rs/saphyr/issues/14
    let s = "{---";
    let Err(error) = parse_events(s) else {
        panic!()
    };
    assert_eq!(
        error.info(),
        "while parsing a flow mapping, did not find expected ',' or '}'"
    );
    assert_eq!(
        error.to_string(),
        "while parsing a flow mapping, did not find expected ',' or '}' at byte 4 line 2 column 1"
    );
}

#[test]
fn test_issue14_v2() {
    let s = "{...";
    let Err(error) = parse_events(s) else {
        panic!()
    };
    assert_eq!(
        error.info(),
        "while parsing a flow mapping, did not find expected ',' or '}'"
    );
    assert!(error.to_string().ends_with("at byte 4 line 2 column 1"));
}

#[test]
fn test_issue13() {
    // The following input creates an infinite loop.
    // https://github.com/saphyr-rs/saphyr/issues/13
    let s = r"---
array:
  - object:
      array:
        - object:
            array:
              - text: >-
                  Line 1
                  Line 2
...";

    assert_eq!(
        parse_events(s).unwrap(),
        [
            Event::StreamStart,
            Event::DocumentStart(true),
            Event::MappingStart(0, None),
            Event::Scalar("array".into(), ScalarStyle::Plain, 0, None),
            Event::SequenceStart(0, None),
            Event::MappingStart(0, None),
            Event::Scalar("object".into(), ScalarStyle::Plain, 0, None),
            Event::MappingStart(0, None),
            Event::Scalar("array".into(), ScalarStyle::Plain, 0, None),
            Event::SequenceStart(0, None),
            Event::MappingStart(0, None),
            Event::Scalar("object".into(), ScalarStyle::Plain, 0, None),
            Event::MappingStart(0, None),
            Event::Scalar("array".into(), ScalarStyle::Plain, 0, None),
            Event::SequenceStart(0, None),
            Event::MappingStart(0, None),
            Event::Scalar("text".into(), ScalarStyle::Plain, 0, None),
            Event::Scalar("Line 1 Line 2".into(), ScalarStyle::Folded, 0, None),
            Event::MappingEnd,
            Event::SequenceEnd,
            Event::MappingEnd,
            Event::MappingEnd,
            Event::SequenceEnd,
            Event::MappingEnd,
            Event::MappingEnd,
            Event::SequenceEnd,
            Event::MappingEnd,
            Event::DocumentEnd,
            Event::StreamEnd
        ]
    );
}

#[test]
fn test_issue22() {
    // The ellipsis is parsed as a document end.
    // https://github.com/saphyr-rs/saphyr/issues/22
    let s = "comment: hello ... world";
    assert_eq!(
        parse_events(s).unwrap(),
        [
            Event::StreamStart,
            Event::DocumentStart(false),
            Event::MappingStart(0, None),
            Event::Scalar("comment".into(), ScalarStyle::Plain, 0, None),
            Event::Scalar("hello ... world".into(), ScalarStyle::Plain, 0, None),
            Event::MappingEnd,
            Event::DocumentEnd,
            Event::StreamEnd
        ]
    );
}

#[test]
#[rustfmt::skip]
fn test_issue37() {
    // MarkedYaml: Empty scalars get the span of the next value.
    // With the fix they get the position of the ":" for block maps and the "-" for block arrays.
    let s = r"---
    hash_block_null_value:
    hash_flow: {hash_flow_null_value: null}
    array_block_null_value:
      -
      - ~
      - null
    array_flow_null_value: [~, null]
    indentless_array_block_null_value:
    -
    - ~
    - null
    ";

    assert_eq!(
        parse_events_and_spans(s).unwrap(),
        [
            (Event::StreamStart,                                                          Span::new(Marker::new(0, 1, 0), Marker::new(0, 1, 0))),
            (Event::DocumentStart(true),                                                  Span::new(Marker::new(0, 1, 0), Marker::new(3, 1, 3))),
            (Event::MappingStart(0, None),                                                Span::new(Marker::new(8, 2, 4), Marker::new(8, 2, 4))),
            (Event::Scalar("hash_block_null_value".into(), ScalarStyle::Plain, 0, None),  Span::new(Marker::new(8, 2, 4), Marker::new(29, 2, 25))),

            (Event::Scalar("".into(), ScalarStyle::Plain, 0, None),                      Span::new(Marker::new(29, 2, 25), Marker::new(29, 2, 25))),

            (Event::Scalar("hash_flow".into(), ScalarStyle::Plain, 0, None),              Span::new(Marker::new(35, 3, 4), Marker::new(44, 3, 13))),
            (Event::MappingStart(0, None),                                                Span::new(Marker::new(46, 3, 15), Marker::new(47, 3, 16))),
            (Event::Scalar("hash_flow_null_value".into(), ScalarStyle::Plain, 0, None),   Span::new(Marker::new(47, 3, 16), Marker::new(67, 3, 36))),
            (Event::Scalar("null".into(), ScalarStyle::Plain, 0, None),                   Span::new(Marker::new(69, 3, 38), Marker::new(73, 3, 42))),
            (Event::MappingEnd,                                                           Span::new(Marker::new(73, 3, 42), Marker::new(74, 3, 43))),
            (Event::Scalar("array_block_null_value".into(), ScalarStyle::Plain, 0, None), Span::new(Marker::new(79, 4, 4), Marker::new(101, 4, 26))),
            (Event::SequenceStart(0, None),                                               Span::new(Marker::new(109, 5, 6), Marker::new(109, 5, 6))),

            (Event::Scalar("".into(), ScalarStyle::Plain, 0, None),                      Span::new(Marker::new(110, 5, 7), Marker::new(110, 5, 7))),

            (Event::Scalar("~".into(), ScalarStyle::Plain, 0, None),                                 Span::new(Marker::new(119, 6, 8), Marker::new(120, 6, 9))),
            (Event::Scalar("null".into(), ScalarStyle::Plain, 0, None),                              Span::new(Marker::new(129, 7, 8), Marker::new(133, 7, 12))),
            (Event::SequenceEnd,                                                                     Span::new(Marker::new(138, 8, 4), Marker::new(138, 8, 4))),
            (Event::Scalar("array_flow_null_value".into(), ScalarStyle::Plain, 0, None),             Span::new(Marker::new(138, 8, 4), Marker::new(159, 8, 25))),
            (Event::SequenceStart(0, None),                                                          Span::new(Marker::new(161, 8, 27), Marker::new(162, 8, 28))),
            (Event::Scalar("~".into(), ScalarStyle::Plain, 0, None),                                 Span::new(Marker::new(162, 8, 28), Marker::new(163, 8, 29))),
            (Event::Scalar("null".into(), ScalarStyle::Plain, 0, None),                              Span::new(Marker::new(165, 8, 31), Marker::new(169, 8, 35))),
            (Event::SequenceEnd,                                                                     Span::new(Marker::new(169, 8, 35), Marker::new(170, 8, 36))),
            (Event::Scalar("indentless_array_block_null_value".into(), ScalarStyle::Plain, 0, None), Span::new(Marker::new(175, 9, 4), Marker::new(208, 9, 37))),
            (Event::SequenceStart(0, None),                                                          Span::new(Marker::new(215, 10, 5), Marker::new(215, 10, 5))),

            (Event::Scalar("".into(), ScalarStyle::Plain, 0, None),    Span::new(Marker::new(215, 10, 5), Marker::new(215, 10, 5))),

            (Event::Scalar("~".into(), ScalarStyle::Plain, 0, None),    Span::new(Marker::new(222, 11, 6), Marker::new(223, 11, 7))),
            (Event::Scalar("null".into(), ScalarStyle::Plain, 0, None), Span::new(Marker::new(230, 12, 6), Marker::new(234, 12, 10))),
            (Event::SequenceEnd,                                        Span::new(Marker::new(239, 14, 0), Marker::new(239, 14, 0))),
            (Event::MappingEnd,                                         Span::new(Marker::new(239, 14, 0), Marker::new(239, 14, 0))),
            (Event::DocumentEnd,                                        Span::new(Marker::new(239, 14, 0), Marker::new(239, 14, 0))),
            (Event::StreamEnd,                                          Span::new(Marker::new(239, 14, 0), Marker::new(239, 14, 0)))
        ]
    );
}

#[test]
fn test_issue84() {
    // https://github.com/saphyr-rs/saphyr/issues/84
    let s = r"hello:
  world: this is a string
    --- still a string";

    assert_eq!(
        parse_events(s).unwrap(),
        [
            Event::StreamStart,
            Event::DocumentStart(false),
            Event::MappingStart(0, None),
            Event::Scalar("hello".into(), ScalarStyle::Plain, 0, None),
            Event::MappingStart(0, None),
            Event::Scalar("world".into(), ScalarStyle::Plain, 0, None),
            Event::Scalar(
                "this is a string --- still a string".into(),
                ScalarStyle::Plain,
                0,
                None
            ),
            Event::MappingEnd,
            Event::MappingEnd,
            Event::DocumentEnd,
            Event::StreamEnd,
        ]
    );
}

#[test]
fn test_raw_nul_truncates_document() {
    for s in [
        "key: a\0b\n",
        "key: a\0b\nother: c\n",
        "k\0ey: a\n",
        "# note\0\nkey: a\n",
    ] {
        assert!(parse_events(s).is_err(), "expected an error for {s:?}");
    }
}

#[test]
fn test_escaped_nul_is_preserved() {
    let events = parse_events(r#"key: "a\0b""#).unwrap();
    assert!(events.contains(&Event::Scalar(
        "a\0b".into(),
        ScalarStyle::DoubleQuoted,
        0,
        None
    )));
}

#[test]
fn test_empty_block_scalar_at_eof_is_empty() {
    // YAML 1.2.2, 8.1.1.2: the line break ending the header is not content.
    for (s, style) in [
        ("a: |\n", ScalarStyle::Literal),
        ("a: >\n", ScalarStyle::Folded),
        ("a: |+\n", ScalarStyle::Literal),
        ("a: |-\n", ScalarStyle::Literal),
        ("a: |", ScalarStyle::Literal),
        ("- |\n", ScalarStyle::Literal),
        ("a: |\nb: 1\n", ScalarStyle::Literal),
    ] {
        let events = parse_events(s).unwrap();
        assert!(
            events.contains(&Event::Scalar("".into(), style, 0, None)),
            "expected an empty scalar for {s:?}, got {events:?}"
        );
    }
}

#[test]
fn test_empty_block_scalar_before_document_marker() {
    // A document marker is not content (YAML 1.2.2, 9.1.2), so it is not a wrongly indented line.
    for (header, contents) in [
        ("|2\n", ""),
        (">2\n", ""),
        ("|2+\n\n", "\n"),
        ("|\n \n", ""),
        ("|+\n  \n\n", "\n\n"),
        ("--- >1-\n", ""),
    ] {
        for end in ["...\n", "...", "---\na\n", "--- a\n"] {
            let s = format!("{header}{end}");
            let events = parse_events(&s).unwrap();
            let scalars: Vec<_> = events
                .iter()
                .filter_map(|event| match event {
                    Event::Scalar(value, ..) => Some(value.as_ref()),
                    _ => None,
                })
                .collect();
            let expected: &[&str] = if end.contains('a') {
                &[contents, "a"]
            } else {
                &[contents]
            };
            assert_eq!(scalars, expected, "for {s:?}");
        }
    }

    // Without a blank after it, `...` and `---` are not document markers.
    assert!(parse_events("|2\n...a\n").is_err());
    assert!(parse_events("|2\n ...\n").is_err());
}

#[test]
fn test_explicit_key_at_eof() {
    // `b-comment` may be the end of the input (YAML 1.2.2, 6.6), so nothing needs to follow `?`.
    for (s, with_break) in [("?", "?\n"), ("- ?", "- ?\n")] {
        assert_eq!(parse_events(s).unwrap(), parse_events(with_break).unwrap());
    }
    assert!(parse_events("?\0").is_err());
}

#[test]
fn test_tab_after_value_indicator() {
    // A tab may separate `:` from a flow node (YAML 1.2.2, 8.2.3), but not from a block collection.
    for (tab, space) in [
        ("a:\tb", "a: b"),
        ("a:\t-1", "a: -1"),
        ("- a:\tb", "- a: b"),
        ("{a:\tb}", "{a: b}"),
        ("[a:\tb]", "[a: b]"),
        ("? a\n:\tb", "? a\n: b"),
    ] {
        assert_eq!(parse_events(tab).unwrap(), parse_events(space).unwrap());
    }
    for s in ["a:\t- b", "? a\n:\t- b", "? a\n:\tb: c", "? a\n:\t&x b: c"] {
        assert!(parse_events(s).is_err(), "expected an error for {s:?}");
    }
}

#[test]
fn test_empty_explicit_key_in_flow_sequence() {
    // Both nodes of an explicit entry may be empty (YAML 1.2.2, 7.4.2, `ns-flow-map-explicit-entry`),
    // so a pair in a flow sequence reads like the same pair in a flow mapping.
    for (pair, mapping) in [
        ("[? ]", "[{? }]"),
        ("[?\n]", "[{? }]"),
        ("[? , a]", "[{? }, a]"),
        ("[a, ? ]", "[a, {? }]"),
        ("[? : v]", "[{? : v}]"),
        ("[? : v, a]", "[{? : v}, a]"),
        ("[? : , a]", "[{? : }, a]"),
        ("[[? ], a]", "[[{? }], a]"),
    ] {
        assert_eq!(
            parse_events(pair).unwrap(),
            parse_events(mapping).unwrap(),
            "for {pair:?}"
        );
    }

    // The entry does not hide a missing or a doubled separator.
    for s in ["[? , , a]", "[? ", "[[? ]", "[? : 'v' a]"] {
        assert!(parse_events(s).is_err(), "expected an error for {s:?}");
    }
}
