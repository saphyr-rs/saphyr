use saphyr_parser::{Event, EventReceiver, Parser, ScanError};

struct EventSink<'input> {
    events: Vec<Event<'input>>,
}

impl<'input> EventReceiver<'input> for EventSink<'input> {
    fn on_event(&mut self, ev: Event<'input>) {
        self.events.push(ev);
    }
}

fn load_events(yaml: &str) -> Result<Vec<Event<'_>>, ScanError> {
    let mut sink = EventSink { events: Vec::new() };
    Parser::new_from_str(yaml).load(&mut sink, true)?;
    Ok(sink.events)
}

fn iter_str_events(yaml: &str) -> Result<Vec<Event<'_>>, ScanError> {
    Parser::new_from_str(yaml)
        .map(|res| res.map(|(ev, _)| ev))
        .collect()
}

fn iter_chars_events(yaml: &str) -> Result<Vec<Event<'_>>, ScanError> {
    Parser::new_from_iter(yaml.chars())
        .map(|res| res.map(|(ev, _)| ev))
        .collect()
}

fn peek_and_next_events(yaml: &str) -> Result<Vec<Event<'_>>, ScanError> {
    let mut parser = Parser::new_from_str(yaml);
    let mut events = Vec::new();
    while let Some(peeked) = parser.peek() {
        let peeked_ev = peeked.map(|(ev, _)| ev.clone())?;
        let (ev, _) = parser.next_event().unwrap()?;
        assert_eq!(ev, peeked_ev);
        events.push(ev);
    }
    Ok(events)
}

fn assert_unknown_anchor_all_apis(yaml: &str) {
    let expected = "while parsing node, found unknown anchor";

    let load_err = load_events(yaml).expect_err("Parser::load should reject cross-document alias");
    assert_eq!(load_err.info(), expected);

    let str_err = iter_str_events(yaml)
        .expect_err("Parser::new_from_str iterator should reject cross-document alias");
    assert_eq!(str_err.info(), expected);

    let iter_err = iter_chars_events(yaml)
        .expect_err("Parser::new_from_iter iterator should reject cross-document alias");
    assert_eq!(iter_err.info(), expected);

    let peek_err = peek_and_next_events(yaml)
        .expect_err("Parser::peek/next_event should reject cross-document alias");
    assert_eq!(peek_err.info(), expected);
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

    let loaded = load_events(yaml).unwrap();
    let iterated_str = iter_str_events(yaml).unwrap();
    let iterated_chars = iter_chars_events(yaml).unwrap();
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

    let loaded = load_events(yaml).unwrap();
    let iterated_str = iter_str_events(yaml).unwrap();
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
