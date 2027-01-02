/// Test suite infrastructure for reuse across tests.
use saphyr_parser::{
    Event, EventReceiver, Parser, ScalarStyle, ScanError, Span, SpannedEventReceiver,
};

/// Parse into an Event vec or return ScanError on error.
/// Panics if `new_from_str` or `new_from_iter` disagree.
pub fn parse_events(input: &str) -> Result<Vec<Event<'_>>, ScanError> {
    Ok(parse_events_and_spans(input)?
        .into_iter()
        .map(|x| x.0)
        .collect())
}

/// Parse into an Event and Span vec or return ScanError on error.
/// Panics if `new_from_str` or `new_from_iter` disagree.
pub fn parse_events_and_spans(input: &str) -> Result<Vec<(Event<'_>, Span)>, ScanError> {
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
        Ok(str_events)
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

/// EventSink implements the EventReceiver trait.
pub struct EventSink<'input> {
    pub events: Vec<Event<'input>>,
}

impl<'input> EventReceiver<'input> for EventSink<'input> {
    fn on_event(&mut self, ev: Event<'input>) {
        self.events.push(ev);
    }
}

/// SpannedSink implements the SpannedEventReceiver trait.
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

/// Parse into an Event vector using the EventSink impl of the EventReceiver trait.
pub fn parse_events_into_sink(yaml: &str) -> Result<Vec<Event<'_>>, ScanError> {
    let mut sink = EventSink { events: Vec::new() };
    Parser::new_from_str(yaml).load(&mut sink, true)?;
    Ok(sink.events)
}

/// Parse into an Event and Scan vector using a spanned sink.
pub fn parse_events_and_spans_into_sink(
    yaml: &str,
    multi: bool,
) -> Result<Vec<(Event<'_>, Span)>, ScanError> {
    let mut sink = SpannedSink::new();
    Parser::new_from_str(yaml).load(&mut sink, multi)?;
    Ok(sink.events)
}

/// Parse into an Event vector.
pub fn parse_events_from_str(yaml: &str) -> Result<Vec<Event<'_>>, ScanError> {
    Parser::new_from_str(yaml)
        .map(|res| res.map(|(ev, _)| ev))
        .collect()
}

/// Parse into an Event and Span vector.
pub fn parse_events_and_spans_from_str(yaml: &str) -> Result<Vec<(Event<'_>, Span)>, ScanError> {
    Parser::new_from_str(yaml).collect()
}

/// Parse into an Event vector using iterators.
pub fn parse_events_from_iter(yaml: &str) -> Result<Vec<Event<'_>>, ScanError> {
    Parser::new_from_iter(yaml.chars())
        .map(|res| res.map(|(ev, _)| ev))
        .collect()
}

/// Parse into an Event and Span vector using iterators.
pub fn parse_events_and_spans_from_iter(yaml: &str) -> Result<Vec<(Event<'_>, Span)>, ScanError> {
    Parser::new_from_iter(yaml.chars()).collect()
}

/// Parse into an Event vec using the peek + next event interfaces.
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

/// Cross-validate unknown anchors using every entry point.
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

/// Generate nested maps.
pub fn nested_map(levels: usize) -> String {
    let mut text = String::from("a:\n");
    for level in 0..levels {
        text.push_str(&" ".repeat(level + 1));
        text.push_str("k:\n");
    }
    text.push_str(&" ".repeat(levels + 1));
    text.push_str("v: 1\n");
    text
}

/// Generate nested sequences.
pub fn nested_seq(levels: usize) -> String {
    let mut text = String::new();
    for level in 0..levels {
        text.push_str(&" ".repeat(level * 2));
        text.push_str("- k:\n");
    }
    text
}

/// Parse in a separate thread with a preset stack size.
pub fn parse_in_thread(text: String) -> Result<usize, String> {
    let handle = std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(move || {
            Parser::new_from_str(&text)
                .map(|e| e.map(|_| ()))
                .collect::<Result<Vec<_>, _>>()
                .map(|v| v.len())
                .map_err(|e| e.to_string())
        })
        .unwrap();
    handle.join().unwrap()
}

/// Parse scalars into a String vec.
pub fn scalars(input: &str) -> Vec<String> {
    Parser::new_from_str(input)
        .filter_map(|item| match item.expect("input is valid").0 {
            Event::Scalar(value, ..) => Some(value.into_owned()),
            _ => None,
        })
        .collect()
}

/// Collect scalar events or return the first error.
pub fn try_scalars(input: &str) -> Result<Vec<String>, ScanError> {
    let mut values = Vec::new();
    for event in Parser::new_from_str(input) {
        if let Event::Scalar(value, ..) = event?.0 {
            values.push(value.into_owned());
        }
    }
    Ok(values)
}

/// Parse documents into a String vec.
pub fn documents(input: &str) -> Vec<String> {
    let mut documents = Vec::new();
    let mut scalars = Vec::new();
    for item in Parser::new_from_str(input) {
        match item.expect("input is valid").0 {
            Event::Scalar(s, ..) => scalars.push(s.to_string()),
            Event::DocumentEnd => documents.push(core::mem::take(&mut scalars).join("|")),
            _ => {}
        }
    }
    documents
}

/// Parse scalar tags into a String vec.
pub fn scalar_tags(input: &str) -> Result<Vec<String>, ScanError> {
    let mut tags = vec![];
    for event in Parser::new_from_str(input) {
        if let (Event::Scalar(_, _, _, Some(tag)), _) = event? {
            tags.push(format!("{}{}", tag.handle, tag.suffix));
        }
    }
    Ok(tags)
}

/// Create a plain Event::Scalar.
pub fn plain(value: &'static str) -> Event<'static> {
    Event::Scalar(value.into(), ScalarStyle::Plain, 0, None)
}

/// Decorate an Event vec with stream start/end and document start/end events.
pub fn add_start_and_end_events(body: Vec<Event<'static>>) -> Vec<Event<'static>> {
    let mut events = vec![Event::StreamStart, Event::DocumentStart(false)];
    events.extend(body);
    events.extend([Event::DocumentEnd, Event::StreamEnd]);
    events
}
