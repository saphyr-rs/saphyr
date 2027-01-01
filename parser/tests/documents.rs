pub mod testing;

use saphyr_parser::{Event, Parser};

use testing::{
    EventSink, SpannedSink, assert_unknown_anchor_all_apis, parse_events_and_spans_from_iter,
    parse_events_and_spans_from_str, parse_events_and_spans_into_sink, parse_events_from_iter,
    parse_events_from_str, parse_events_into_sink, parse_scalars, peek_and_next_events,
};

#[test]
fn bom_before_document() {
    let expected = [("a".to_owned(), 0), ("1".to_owned(), 3)];
    assert_eq!(parse_scalars("\u{FEFF}a: 1").unwrap(), expected);
    assert_eq!(parse_scalars("\u{FEFF}\u{FEFF}a: 1").unwrap(), expected);
    assert_eq!(parse_scalars("\u{FEFF}# comment\na: 1").unwrap(), expected);
    assert_eq!(
        parse_scalars("\u{FEFF}%YAML 1.2\n---\na: 1").unwrap(),
        expected
    );
    assert!(parse_scalars("\u{FEFF}").unwrap().is_empty());

    // 9.1.1. Document Prefix, each document may start with a byte order mark.
    assert_eq!(
        parse_scalars("a\n...\n\u{FEFF}b").unwrap(),
        [("a".into(), 0), ("b".into(), 0)]
    );
}

#[test]
fn bom_after_document() {
    // 9.2. Streams, a byte order mark ends a document like `...` if only byte order marks,
    // comments, and document markers follow it.
    for yaml in [
        "- a\n\u{FEFF}\u{FEFF}... \n",
        "--- >\nx\n\u{FEFF}",
        "---\n\u{FEFF}--- b",
        "a: 1\n\u{FEFF}# comment\n--- b",
    ] {
        let explicit = yaml.replace('\u{FEFF}', "...\n");
        assert_eq!(
            parse_scalars(yaml).unwrap(),
            parse_scalars(&explicit).unwrap(),
            "{yaml:?}"
        );
    }
}

#[test]
fn bom_inside_document() {
    // Example 5.2, a byte order mark must not appear inside a document.
    for yaml in [
        "- Invalid use of BOM\n\u{FEFF}\n- Inside a document.",
        "a: \u{FEFF}b",
        "a: b\u{FEFF}c",
        "[a,\n\u{FEFF}b]",
        "---\n\u{FEFF}a: 1",
        "%YAML 1.2\n\u{FEFF}---\na",
        "a\n\u{FEFF}%YAML 1.2\n--- b",
        // 5.4.
        "# x\u{FEFF}y\na: 1",
        "a\n... # x\u{FEFF}y",
        "a: |\n  a line longer than the input buffer\u{FEFF}",
    ] {
        let error = parse_scalars(yaml).unwrap_err();
        let bom = yaml.chars().position(|c| c == '\u{FEFF}').unwrap();
        assert_eq!(
            (error.info(), error.marker().index()),
            ("a byte order mark must not appear inside a document", bom),
            "{yaml:?}"
        );
    }

    // BOMs can appear in quoted scalars.
    assert_eq!(parse_scalars("a: \"\u{FEFF}b\"").unwrap()[1].0, "\u{FEFF}b");
    assert_eq!(parse_scalars("a: '\u{FEFF}b'").unwrap()[1].0, "\u{FEFF}b");
}

#[test]
fn cross_document_anchor_rejected_after_explicit_doc_start() {
    assert_unknown_anchor_all_apis("&a 1\n---\n*a\n");
}

#[test]
fn cross_document_anchor_rejected_after_explicit_doc_end() {
    assert_unknown_anchor_all_apis("&a 1\n...\n*a\n");
    assert_unknown_anchor_all_apis("&a 1\n...\n---\n*a\n");
}

#[test]
fn cross_document_anchor_rejected_in_collections() {
    assert_unknown_anchor_all_apis("a: &x 1\n---\nb: *x\n");
    assert_unknown_anchor_all_apis("[&x 1]\n---\n[*x]\n");
}

#[test]
fn cross_document_anchor_rejected_across_empty_document() {
    assert_unknown_anchor_all_apis("&a 1\n---\n---\n*a\n");
}

#[test]
fn cross_document_anchor_redefined_uses_new_document_anchor_id() {
    let yaml = "&a 1\n---\n- &a 2\n- *a\n";

    let loaded = parse_events_into_sink(yaml).unwrap();
    let iterated_str = parse_events_from_str(yaml).unwrap();
    let iterated_chars = parse_events_from_iter(yaml).unwrap();
    let peeked = peek_and_next_events(yaml).unwrap();

    assert_eq!(loaded, iterated_str);
    assert_eq!(loaded, iterated_chars);
    assert_eq!(loaded, peeked);
    assert!(loaded.contains(&Event::Alias(2)));
    assert!(!loaded.contains(&Event::Alias(1)));
}

#[test]
fn same_document_anchors_work_across_multiple_documents() {
    let yaml = "[&a 1, *a]\n---\n[&b 2, *b]\n";

    let loaded = parse_events_into_sink(yaml).unwrap();
    let iterated_str = parse_events_from_str(yaml).unwrap();
    let peeked = peek_and_next_events(yaml).unwrap();

    assert_eq!(loaded, iterated_str);
    assert_eq!(loaded, peeked);
    assert!(loaded.contains(&Event::Alias(1)));
    assert!(loaded.contains(&Event::Alias(2)));
}

#[test]
fn single_document_load_clears_anchors_before_next_load() {
    let yaml = "&a 1\n---\n*a\n";
    let mut parser = Parser::new_from_str(yaml);
    let mut sink = EventSink { events: Vec::new() };

    parser.load(&mut sink, false).unwrap();
    let err = parser
        .load(&mut sink, false)
        .expect_err("second document load should reject previous document's anchor");
    assert_eq!(err.info(), "while parsing node, found unknown anchor");
}

/// Test case 4H7K in yaml_test_suite
#[test]
fn misplaced_closing_bracket() {
    let yaml = "---\n[ a, b, c ] ]\n";
    let parser = Parser::new_from_str(yaml);

    for next in parser {
        match next {
            Ok((Event::DocumentEnd, _)) => {
                panic!("Document end before any error");
            }
            Err(err) => {
                assert_eq!(
                    err.info(),
                    "misplaced bracket",
                    "4H7K: misplaced bracket should result the error"
                );
                break; // fine
            }
            _ => {}
        }
    }
}

/// Anything left after the root node is an error, and it must be reported before `DocumentEnd`.
/// A caller that only reads one document stops at that event and would never see the error.
#[test]
fn trailing_content_is_an_error_before_document_end() {
    for yaml in [
        "---\n[a] trailing\n",
        "---\n[a],\n",
        "---\n{a: b} trailing\n",
        "--- \"a\" trailing\n",
    ] {
        let mut saw_error = false;
        for next in Parser::new_from_str(yaml) {
            match next {
                Ok((Event::DocumentEnd, _)) => {
                    panic!("{yaml:?}: document end before any error");
                }
                Err(_) => {
                    saw_error = true;
                    break;
                }
                _ => {}
            }
        }
        assert!(saw_error, "{yaml:?}: expected an error");
    }
}

/// Input that may legally follow an implicit document end still parses.
#[test]
fn document_markers_and_bom_may_follow_implicit_document_end() {
    for yaml in [
        "---\n[a]\n",
        "---\n[a]\n---\n[b]\n",
        "---\n[a]\n...\n",
        "---\n[a]\n\u{feff}---\n[b]\n",
        "[a]\n# comment\n",
    ] {
        for next in Parser::new_from_str(yaml) {
            assert!(next.is_ok(), "{yaml:?}: {next:?}");
        }
    }
}

#[test]
fn peek_before_load_multi_matches_plain_load_and_iter() {
    let cases = [
        "a: 1\nb: [2, 3]\n",
        "---\nhello\n",
        "a\n---\nb\n...\nc\n",
        "",
        "# just a comment\n",
    ];

    for yaml in cases {
        let expected_str = parse_events_and_spans_from_str(yaml).unwrap();
        let expected_chars = parse_events_and_spans_from_iter(yaml).unwrap();
        assert_eq!(
            expected_str,
            parse_events_and_spans_into_sink(yaml, true).unwrap()
        );

        // StrInput
        let mut p = Parser::new_from_str(yaml);
        let peeked = p.peek().unwrap().unwrap().clone();
        assert_eq!(peeked, expected_str[0]);
        assert_eq!(peeked.0, Event::StreamStart);
        let mut sink = SpannedSink::new();
        p.load(&mut sink, true).unwrap();
        assert_eq!(sink.events, expected_str);
        assert!(p.peek().is_none());
        assert!(p.next_event().is_none());

        // BufferedInput
        let mut p = Parser::new_from_iter(yaml.chars());
        let peeked = p.peek().unwrap().unwrap().clone();
        assert_eq!(peeked, expected_chars[0]);
        assert_eq!(peeked.0, Event::StreamStart);
        let mut sink = SpannedSink::new();
        p.load(&mut sink, true).unwrap();
        assert_eq!(sink.events, expected_chars);
        assert!(p.peek().is_none());
        assert!(p.next_event().is_none());
    }
}

#[test]
fn repeated_peek_before_load() {
    let yaml = "a: 1\n";
    let expected = parse_events_and_spans_from_str(yaml).unwrap();

    // multi = true
    let mut p = Parser::new_from_str(yaml);
    let p1 = p.peek().unwrap().unwrap().clone();
    let p2 = p.peek().unwrap().unwrap().clone();
    let p3 = p.peek().unwrap().unwrap().clone();
    assert_eq!(p1, p2);
    assert_eq!(p2, p3);
    assert_eq!(p1.0, Event::StreamStart);
    let mut sink = SpannedSink::new();
    p.load(&mut sink, true).unwrap();
    assert_eq!(sink.events, expected);
    assert!(p.peek().is_none());

    // multi = false
    let mut p = Parser::new_from_str(yaml);
    assert_eq!(p.peek().unwrap().unwrap().0, Event::StreamStart);
    assert_eq!(p.peek().unwrap().unwrap().0, Event::StreamStart);
    let mut sink = SpannedSink::new();
    p.load(&mut sink, false).unwrap();
    assert_eq!(
        sink.events,
        parse_events_and_spans_into_sink(yaml, false).unwrap()
    );
    assert_eq!(p.peek().unwrap().unwrap().0, Event::StreamEnd);
}

#[test]
fn peek_before_and_between_documents() {
    let yaml = "a\n---\nb\n";
    let expected = parse_events_and_spans_from_str(yaml).unwrap();
    let mut p = Parser::new_from_str(yaml);
    let mut all = Vec::new();

    // Before first document
    let pk0 = p.peek().unwrap().unwrap().clone();
    assert_eq!(pk0.0, Event::StreamStart);
    assert_eq!(p.peek().unwrap().unwrap(), &pk0);

    let mut s1 = SpannedSink::new();
    p.load(&mut s1, false).unwrap();
    assert_eq!(s1.events.first().unwrap().0, Event::StreamStart);
    assert_eq!(s1.events.last().unwrap().0, Event::DocumentEnd);
    all.extend(s1.events);

    // Between document 1 and document 2
    let pk1 = p.peek().unwrap().unwrap().clone();
    assert_eq!(pk1.0, Event::DocumentStart(true));
    assert_eq!(p.peek().unwrap().unwrap(), &pk1);

    let mut s2 = SpannedSink::new();
    p.load(&mut s2, false).unwrap();
    assert_eq!(s2.events.first().unwrap(), &pk1);
    assert_eq!(s2.events.last().unwrap().0, Event::DocumentEnd);
    all.extend(s2.events);

    // After last document, before StreamEnd is consumed
    let pk2 = p.peek().unwrap().unwrap().clone();
    assert_eq!(pk2.0, Event::StreamEnd);
    assert_eq!(p.peek().unwrap().unwrap(), &pk2);

    let mut s3 = SpannedSink::new();
    p.load(&mut s3, false).unwrap();
    assert_eq!(s3.events, vec![pk2]);
    all.extend(s3.events);

    // Stream is now exhausted
    assert!(p.peek().is_none());
    assert!(p.peek().is_none());
    assert!(p.next_event().is_none());

    let mut s4 = SpannedSink::new();
    p.load(&mut s4, false).unwrap();
    assert!(s4.events.is_empty());

    assert_eq!(all, expected);
}

#[test]
fn peek_loop_with_single_document_load_terminates_and_matches_iter() {
    let cases = [
        "",
        "a\n",
        "a\n---\nb\n",
        "a\n...\nb\n",
        "a\n---\n",
        "---\n---\n",
    ];

    for yaml in cases {
        let expected = parse_events_and_spans_from_str(yaml).unwrap();
        let mut p = Parser::new_from_str(yaml);
        let mut sink = SpannedSink::new();
        while p.peek().is_some() {
            p.load(&mut sink, false).unwrap();
        }
        assert_eq!(sink.events, expected);
        assert!(p.next_event().is_none());
    }
}

#[test]
fn peek_between_documents_then_load_multi() {
    let yaml = "a\n---\nb\n---\nc\n";
    let expected = parse_events_and_spans_from_str(yaml).unwrap();
    let mut p = Parser::new_from_str(yaml);
    let mut sink = SpannedSink::new();

    p.load(&mut sink, false).unwrap();
    assert_eq!(p.peek().unwrap().unwrap().0, Event::DocumentStart(true));
    p.load(&mut sink, true).unwrap();

    assert_eq!(sink.events, expected);
    assert!(p.peek().is_none());
    assert!(p.next_event().is_none());
}

#[test]
fn peek_after_load_returns_none_and_second_load_is_noop() {
    for yaml in ["a: 1\n", ""] {
        let expected = parse_events_and_spans_from_str(yaml).unwrap();
        let mut p = Parser::new_from_str(yaml);
        let mut s1 = SpannedSink::new();
        p.load(&mut s1, true).unwrap();
        assert_eq!(s1.events, expected);

        assert!(p.peek().is_none());
        assert!(p.peek().is_none());
        assert!(p.next_event().is_none());

        let mut s2 = SpannedSink::new();
        p.load(&mut s2, true).unwrap();
        assert!(s2.events.is_empty());

        let mut s3 = SpannedSink::new();
        p.load(&mut s3, false).unwrap();
        assert!(s3.events.is_empty());
    }
}

#[test]
fn single_doc_load_false_then_peek_and_load_stream_end() {
    let yaml = "a\n";
    let expected = parse_events_and_spans_from_str(yaml).unwrap();
    let mut p = Parser::new_from_str(yaml);
    let mut all = Vec::new();

    let mut s1 = SpannedSink::new();
    p.load(&mut s1, false).unwrap();
    all.extend(s1.events);

    let pk = p.peek().unwrap().unwrap().clone();
    assert_eq!(pk.0, Event::StreamEnd);

    let mut s2 = SpannedSink::new();
    p.load(&mut s2, false).unwrap();
    assert_eq!(s2.events, vec![pk]);
    all.extend(s2.events);

    assert_eq!(all, expected);
    assert!(p.peek().is_none());
    assert!(p.next_event().is_none());
}

#[test]
fn next_event_stream_start_then_peek_then_load() {
    for yaml in ["a: 1\n", ""] {
        let expected = parse_events_and_spans_from_str(yaml).unwrap();
        let mut p = Parser::new_from_str(yaml);

        let first = p.next_event().unwrap().unwrap();
        assert_eq!(first, expected[0]);
        assert_eq!(first.0, Event::StreamStart);

        let second = p.peek().unwrap().unwrap().clone();
        assert_eq!(second, expected[1]);

        let mut sink = SpannedSink::new();
        p.load(&mut sink, true).unwrap();
        assert_eq!(sink.events, expected[1..]);
        assert!(p.peek().is_none());
    }
}

#[test]
fn peek_before_load_preserves_parse_error() {
    let yaml = "%YAML 1.2\n";
    let expected_err = parse_events_and_spans_into_sink(yaml, true).unwrap_err();

    let mut p = Parser::new_from_str(yaml);
    assert_eq!(p.peek().unwrap().unwrap().0, Event::StreamStart);
    let mut sink = SpannedSink::new();
    let err = p.load(&mut sink, true).unwrap_err();
    assert_eq!(err, expected_err);
    assert_eq!(sink.events.len(), 1);
    assert_eq!(sink.events[0].0, Event::StreamStart);
}

#[test]
fn clone_after_peek_then_load() {
    let yaml = "a: 1\n---\nb: 2\n";
    let expected = parse_events_and_spans_from_str(yaml).unwrap();

    let mut p1 = Parser::new_from_str(yaml);
    assert_eq!(p1.peek().unwrap().unwrap().0, Event::StreamStart);
    let mut p2 = p1.clone();

    let mut s1 = SpannedSink::new();
    p1.load(&mut s1, true).unwrap();
    let mut s2 = SpannedSink::new();
    p2.load(&mut s2, true).unwrap();

    assert_eq!(s1.events, expected);
    assert_eq!(s2.events, expected);
    assert!(p1.peek().is_none());
    assert!(p2.peek().is_none());
}
