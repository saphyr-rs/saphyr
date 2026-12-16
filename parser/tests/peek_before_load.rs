use saphyr_parser::{Event, Parser, ScanError, Span, SpannedEventReceiver};

struct SpannedSink<'input> {
    events: Vec<(Event<'input>, Span)>,
}

impl<'input> SpannedSink<'input> {
    fn new() -> Self {
        Self { events: Vec::new() }
    }
}

impl<'input> SpannedEventReceiver<'input> for SpannedSink<'input> {
    fn on_event(&mut self, ev: Event<'input>, span: Span) {
        self.events.push((ev, span));
    }
}

fn iter_str_events(yaml: &str) -> Result<Vec<(Event<'_>, Span)>, ScanError> {
    Parser::new_from_str(yaml).collect()
}

fn iter_chars_events(yaml: &str) -> Result<Vec<(Event<'_>, Span)>, ScanError> {
    Parser::new_from_iter(yaml.chars()).collect()
}

fn load_str_events(yaml: &str, multi: bool) -> Result<Vec<(Event<'_>, Span)>, ScanError> {
    let mut sink = SpannedSink::new();
    Parser::new_from_str(yaml).load(&mut sink, multi)?;
    Ok(sink.events)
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
        let expected_str = iter_str_events(yaml).unwrap();
        let expected_chars = iter_chars_events(yaml).unwrap();
        assert_eq!(expected_str, load_str_events(yaml, true).unwrap());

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
    let expected = iter_str_events(yaml).unwrap();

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
    assert_eq!(sink.events, load_str_events(yaml, false).unwrap());
    assert_eq!(p.peek().unwrap().unwrap().0, Event::StreamEnd);
}

#[test]
fn peek_before_and_between_documents() {
    let yaml = "a\n---\nb\n";
    let expected = iter_str_events(yaml).unwrap();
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
        let expected = iter_str_events(yaml).unwrap();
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
    let expected = iter_str_events(yaml).unwrap();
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
        let expected = iter_str_events(yaml).unwrap();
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
    let expected = iter_str_events(yaml).unwrap();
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
        let expected = iter_str_events(yaml).unwrap();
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
    let expected_err = load_str_events(yaml, true).unwrap_err();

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
    let expected = iter_str_events(yaml).unwrap();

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
