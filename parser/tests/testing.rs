/// Test suite infrastructure for reuse across tests.
use saphyr_parser::{Event, EventReceiver, Parser, ScanError, Span, SpannedEventReceiver};

/// Run the parser from a string.
///
/// Returns events if parsing succeeds and the ScanError otherwise.
pub fn parse_events(input: &str) -> Result<Vec<Event<'_>>, ScanError> {
    let mut str_events = vec![];
    let mut str_error = None;
    let mut iter_events = vec![];
    let mut iter_error = None;

    for x in Parser::new_from_str(input) {
        match x {
            Ok(event) => str_events.push(event),
            Err(e) => {
                str_error = Some(e);
                break;
            }
        }
    }
    for x in Parser::new_from_iter(input.chars()) {
        match x {
            Ok(event) => iter_events.push(event),
            Err(e) => {
                iter_error = Some(e);
                break;
            }
        }
    }

    // eprintln!("str_events");
    // for x in &str_events {
    //     eprintln!("\t{x:?}");
    // }
    // eprintln!("iter_events");
    // for x in &iter_events {
    //     eprintln!("\t{x:?}");
    // }

    assert_eq!(str_events, iter_events);
    assert_eq!(str_error, iter_error);

    if let Some(err) = str_error {
        Err(err)
    } else {
        Ok(str_events.into_iter().map(|x| x.0).collect())
    }
}

/// Returns the scalars in `input` and the columns where they start. Parsing from a `str` and from
/// an iterator must agree.
pub fn parse_scalars(input: &str) -> Result<Vec<(String, usize)>, ScanError> {
    let events: Result<Vec<_>, _> = Parser::new_from_str(input).collect();
    assert_eq!(
        events,
        Parser::new_from_iter(input.chars()).collect(),
        "{input:?}"
    );
    let mut scalars = vec![];
    for (event, span) in events? {
        if let Event::Scalar(s, ..) = event {
            scalars.push((s.into(), span.start.col()));
        }
    }
    Ok(scalars)
}

pub struct EventSink<'input> {
    pub events: Vec<Event<'input>>,
}

impl<'input> EventReceiver<'input> for EventSink<'input> {
    fn on_event(&mut self, ev: Event<'input>) {
        self.events.push(ev);
    }
}

#[derive(Default)]
pub struct SpannedSink<'input> {
    pub events: Vec<(Event<'input>, Span)>,
}

impl SpannedSink<'_> {
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }
}

impl<'input> SpannedEventReceiver<'input> for SpannedSink<'input> {
    fn on_event(&mut self, ev: Event<'input>, span: Span) {
        self.events.push((ev, span));
    }
}

pub fn parse_events_into_sink(yaml: &str) -> Result<Vec<Event<'_>>, ScanError> {
    let mut sink = EventSink { events: Vec::new() };
    Parser::new_from_str(yaml).load(&mut sink, true)?;
    Ok(sink.events)
}

pub fn parse_events_and_spans_into_sink(
    yaml: &str,
    multi: bool,
) -> Result<Vec<(Event<'_>, Span)>, ScanError> {
    let mut sink = SpannedSink::new();
    Parser::new_from_str(yaml).load(&mut sink, multi)?;
    Ok(sink.events)
}

pub fn parse_events_from_str(yaml: &str) -> Result<Vec<Event<'_>>, ScanError> {
    Parser::new_from_str(yaml)
        .map(|res| res.map(|(ev, _)| ev))
        .collect()
}

pub fn parse_events_and_spans_from_str(yaml: &str) -> Result<Vec<(Event<'_>, Span)>, ScanError> {
    Parser::new_from_str(yaml).collect()
}

pub fn parse_events_from_iter(yaml: &str) -> Result<Vec<Event<'_>>, ScanError> {
    Parser::new_from_iter(yaml.chars())
        .map(|res| res.map(|(ev, _)| ev))
        .collect()
}

pub fn parse_events_and_spans_from_iter(yaml: &str) -> Result<Vec<(Event<'_>, Span)>, ScanError> {
    Parser::new_from_iter(yaml.chars()).collect()
}

pub fn peek_and_next_events(yaml: &str) -> Result<Vec<Event<'_>>, ScanError> {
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

pub fn assert_unknown_anchor_all_apis(yaml: &str) {
    let expected = "while parsing node, found unknown anchor";

    let load_err =
        parse_events_into_sink(yaml).expect_err("Parser::load should reject cross-document alias");
    assert_eq!(load_err.info(), expected);

    let str_err = parse_events_from_str(yaml)
        .expect_err("Parser::new_from_str iterator should reject cross-document alias");
    assert_eq!(str_err.info(), expected);

    let iter_err = parse_events_from_iter(yaml)
        .expect_err("Parser::new_from_iter iterator should reject cross-document alias");
    assert_eq!(iter_err.info(), expected);

    let peek_err = peek_and_next_events(yaml)
        .expect_err("Parser::peek/next_event should reject cross-document alias");
    assert_eq!(peek_err.info(), expected);
}
