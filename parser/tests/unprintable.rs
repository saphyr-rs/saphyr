use saphyr_parser::{Event, Parser, ScanError, Span};

fn parse(input: &str) -> Result<Vec<(Event<'_>, Span)>, ScanError> {
    let events: Result<Vec<_>, _> = Parser::new_from_str(input).collect();
    assert_eq!(
        events,
        Parser::new_from_iter(input.chars()).collect(),
        "{input:?}"
    );
    events
}

#[test]
fn unprintable_characters_are_rejected() {
    // YAML 1.2.2, 5.1: only `c-printable` characters may appear raw in a
    // stream. Control characters must be written as escape sequences in
    // double-quoted scalars instead.
    for yaml in [
        "a: x\u{1}y\n",
        "a: x\u{7f}y\n",
        "a: x\u{86}y\n",
        "a: x\u{fffe}y\n",
        "a: 'x\u{1}y'\n",
        "a: \"x\u{1}y\"\n",
        "a: |\n  x\u{1}y\n",
        "# comment \u{1}\na: 1\n",
        "a: &x\u{1} 1\n",
        "\u{1}\n",
    ] {
        let error = parse(yaml).unwrap_err();
        assert_eq!(error.info(), "found unprintable character", "{yaml:?}");
    }
}

#[test]
fn printable_and_escaped_characters_are_accepted() {
    for yaml in [
        "a: \"x\\u0001y\"\n",
        "a: x\ty\n",
        "a: x\u{85}y\n",
        "a: x\u{a0}y\n",
        "a: \"\u{feff}\"\n",
    ] {
        assert!(parse(yaml).is_ok(), "{yaml:?}: {:?}", parse(yaml));
    }
}
