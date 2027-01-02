pub mod testing;

use testing::{add_start_and_end_events, parse_events, plain};

use saphyr_parser::{Event, ScalarStyle};

#[test]
fn compact_pair_keeps_every_entry_of_its_nested_mapping() {
    let truth = add_start_and_end_events(vec![
        Event::SequenceStart(0, None),
        Event::MappingStart(0, None),
        plain("k"),
        Event::MappingStart(0, None),
        plain("a"),
        plain("1"),
        plain("b"),
        plain("2"),
        Event::MappingEnd,
        Event::MappingEnd,
        Event::SequenceEnd,
    ]);
    for input in [
        "[k: {a: 1, b: 2}]",
        "[{k: {a: 1, b: 2}}]",
        "[? k : {a: 1, b: 2}]",
    ] {
        assert_eq!(parse_events(input).unwrap(), truth, "{input}");
    }
}

#[test]
fn preceding_mapping_does_not_change_compact_pair_events() {
    let truth = add_start_and_end_events(vec![
        Event::MappingStart(0, None),
        plain("before"),
        Event::MappingStart(0, None),
        plain("x"),
        plain("0"),
        Event::MappingEnd,
        plain("values"),
        Event::SequenceStart(0, None),
        Event::MappingStart(0, None),
        plain("k"),
        Event::MappingStart(0, None),
        plain("a"),
        plain("1"),
        plain("b"),
        plain("2"),
        Event::MappingEnd,
        Event::MappingEnd,
        Event::SequenceEnd,
        Event::MappingEnd,
    ]);
    for input in [
        "before: {x: 0}\nvalues: [k: {a: 1, b: 2}]",
        "before:\n  x: 0\nvalues: [k: {a: 1, b: 2}]",
    ] {
        assert_eq!(parse_events(input).unwrap(), truth, "{input}");
    }
}

#[test]
fn compact_pairs_survive_nested_sequences_and_mapping_values() {
    let truth = add_start_and_end_events(vec![
        Event::SequenceStart(0, None),
        Event::SequenceStart(0, None),
        Event::MappingStart(0, None),
        plain("k"),
        Event::MappingStart(0, None),
        plain("a"),
        Event::SequenceStart(0, None),
        plain("1"),
        plain("2"),
        Event::SequenceEnd,
        plain("b"),
        Event::MappingStart(0, None),
        plain("c"),
        plain("3"),
        plain("d"),
        plain("4"),
        Event::MappingEnd,
        Event::MappingEnd,
        Event::MappingEnd,
        Event::SequenceEnd,
        Event::SequenceEnd,
    ]);
    assert_eq!(
        parse_events("[[k: {a: [1, 2], b: {c: 3, d: 4}}]]").unwrap(),
        truth
    );
}

#[test]
fn each_sequence_entry_has_its_own_pair_state() {
    let truth = add_start_and_end_events(vec![
        Event::SequenceStart(0, None),
        Event::MappingStart(0, None),
        plain("k"),
        Event::MappingStart(0, None),
        plain("a"),
        plain("1"),
        plain("b"),
        plain("2"),
        Event::MappingEnd,
        Event::MappingEnd,
        Event::MappingStart(0, None),
        plain("j"),
        Event::MappingStart(0, None),
        plain("c"),
        plain("3"),
        plain("d"),
        plain("4"),
        Event::MappingEnd,
        Event::MappingEnd,
        Event::SequenceEnd,
    ]);
    for input in [
        "[k: {a: 1, b: 2}, j: {c: 3, d: 4}]",
        "[? k : {a: 1, b: 2}, j: {c: 3, d: 4}]",
        "[{k: {a: 1, b: 2}}, j: {c: 3, d: 4}]",
    ] {
        assert_eq!(parse_events(input).unwrap(), truth, "{input}");
    }
}

#[test]
fn explicit_pair_ends_at_the_sequence_entry_boundary() {
    for (pairs, mappings) in [
        ("[? a : b, : d]", "[{a: b}, {: d}]"),
        ("[? a, : d]", "[{a: }, {: d}]"),
        (
            "[? a : [? b : c, : d], : e]",
            "[{a: [{b: c}, {: d}]}, {: e}]",
        ),
    ] {
        assert_eq!(
            parse_events(pairs).unwrap(),
            parse_events(mappings).unwrap(),
            "{pairs:?}"
        );
    }

    for input in [
        "[? a : b, c\n : d]",
        "[? a : b, \"c\"\n : d]",
        "[? a : [? b : c, d\n : e]]",
    ] {
        assert!(parse_events(input).is_err(), "{input:?}");
    }
}

#[test]
fn mismatched_or_missing_closers_return_the_same_error_without_panicking() {
    for input in [
        "[k: {a: 1, b: 2]",
        "[k: {a: 1, b: 2]]",
        "[k: {a: 1, b: 2}}]",
        "[k: {a: 1, b: 2}, j: [1, 2}",
        "{x: [k: {a: 1, b: 2}], y: 3",
    ] {
        assert!(parse_events(input).is_err(), "{input}");
    }
}

#[test]
fn tab_separates_explicit_key_in_flow_sequence() {
    let truth = add_start_and_end_events(vec![
        Event::SequenceStart(0, None),
        Event::MappingStart(0, None),
        plain("f"),
        plain(""),
        Event::MappingEnd,
        Event::SequenceEnd,
    ]);
    for input in ["[?\tf]", "[? \tf]", "[?\t f]", "[?\n\tf]", "[?\t#c\n f]"] {
        assert_eq!(parse_events(input).unwrap(), truth, "{input:?}");
    }
}

#[test]
fn tab_separates_explicit_key_in_flow_mapping() {
    let truth = add_start_and_end_events(vec![
        Event::MappingStart(0, None),
        plain("f"),
        plain("v"),
        Event::MappingEnd,
    ]);
    for input in ["{?\tf: v}", "{? \tf: v}", "{?\n\tf: v}"] {
        assert_eq!(parse_events(input).unwrap(), truth, "{input:?}");
    }
}

#[test]
fn tab_after_explicit_key_with_empty_content() {
    let truth = add_start_and_end_events(vec![
        Event::MappingStart(0, None),
        plain(""),
        plain(""),
        Event::MappingEnd,
    ]);
    for input in ["{?\t}", "{?\n\t}"] {
        assert_eq!(parse_events(input).unwrap(), truth, "{input:?}");
    }
}

#[test]
fn tab_separates_explicit_key_in_flow_nested_in_block() {
    let truth = add_start_and_end_events(vec![
        Event::SequenceStart(0, None),
        Event::SequenceStart(0, None),
        Event::MappingStart(0, None),
        plain("f"),
        plain(""),
        Event::MappingEnd,
        Event::SequenceEnd,
        Event::SequenceEnd,
    ]);
    assert_eq!(parse_events("- [?\tf]").unwrap(), truth);
}

#[test]
#[allow(clippy::too_many_lines)]
fn test_issue1_implicit_mappings_with_nested_flow_sequence() {
    // https://github.com/saphyr-rs/saphyr-parser/issues/1

    // Implicit mappings with a nested flow sequence prematurely end the mapping.
    //
    // [a: [42]]
    //        ^ This closing sequence character
    // ^ is interpreted as closing this sequence, where the implicit mapping starts.
    //
    // The current implementation does not allow for nested implicit mapping:
    //
    // [a: [b: c]]
    //      ^ this implicit mapping would be ignored
    let reference = r"
- a:
  - 42
";

    let expected = [
        Event::StreamStart,
        Event::DocumentStart(false),
        Event::SequenceStart(0, None),
        Event::MappingStart(0, None),
        Event::Scalar("a".into(), ScalarStyle::Plain, 0, None),
        Event::SequenceStart(0, None),
        Event::Scalar("42".into(), ScalarStyle::Plain, 0, None),
        Event::SequenceEnd,
        Event::MappingEnd,
        Event::SequenceEnd,
        Event::DocumentEnd,
        Event::StreamEnd,
    ];
    assert_eq!(parse_events(reference).unwrap(), expected);
    assert_eq!(parse_events("[{a: [42]}]").unwrap(), expected);
    assert_eq!(parse_events("[a: [42]]").unwrap(), expected);

    // Other test cases derived from the bug

    // Implicit mapping in a complex key.
    assert_eq!(
        parse_events("[foo: [bar]]: baz").unwrap(),
        [
            Event::StreamStart,
            Event::DocumentStart(false),
            Event::MappingStart(0, None),
            Event::SequenceStart(0, None),
            Event::MappingStart(0, None),
            Event::Scalar("foo".into(), ScalarStyle::Plain, 0, None),
            Event::SequenceStart(0, None),
            Event::Scalar("bar".into(), ScalarStyle::Plain, 0, None),
            Event::SequenceEnd,
            Event::MappingEnd,
            Event::SequenceEnd,
            Event::Scalar("baz".into(), ScalarStyle::Plain, 0, None),
            Event::MappingEnd,
            Event::DocumentEnd,
            Event::StreamEnd,
        ]
    );

    // Implicit mappings with implicit null keys
    assert_eq!(
        parse_events("[:]").unwrap(),
        [
            Event::StreamStart,
            Event::DocumentStart(false),
            Event::SequenceStart(0, None),
            Event::MappingStart(0, None),
            Event::Scalar("".into(), ScalarStyle::Plain, 0, None),
            Event::Scalar("".into(), ScalarStyle::Plain, 0, None),
            Event::MappingEnd,
            Event::SequenceEnd,
            Event::DocumentEnd,
            Event::StreamEnd,
        ]
    );

    // Nested implicit mappings with implicit null keys
    assert_eq!(
        parse_events("[: [:]]").unwrap(),
        [
            Event::StreamStart,
            Event::DocumentStart(false),
            Event::SequenceStart(0, None),
            Event::MappingStart(0, None),
            Event::Scalar("".into(), ScalarStyle::Plain, 0, None),
            Event::SequenceStart(0, None),
            Event::MappingStart(0, None),
            Event::Scalar("".into(), ScalarStyle::Plain, 0, None),
            Event::Scalar("".into(), ScalarStyle::Plain, 0, None),
            Event::MappingEnd,
            Event::SequenceEnd,
            Event::MappingEnd,
            Event::SequenceEnd,
            Event::DocumentEnd,
            Event::StreamEnd,
        ]
    );

    // Interleaved nested implicit and non-implicit mappings.
    assert_eq!(
        parse_events("[a: [  [b:]]]").unwrap(),
        //            ^   ^  ^ has an implicit mapping
        //            |   ` has no implicit mapping
        //            ` has an implicit mapping
        // We must make sure that the `MappingEnd` events are correctly issued for the first and
        // third nested sequences, but not the second.
        [
            Event::StreamStart,
            Event::DocumentStart(false),
            Event::SequenceStart(0, None),
            Event::MappingStart(0, None),
            Event::Scalar("a".into(), ScalarStyle::Plain, 0, None),
            Event::SequenceStart(0, None),
            // No `MappingStart` here.
            Event::SequenceStart(0, None),
            Event::MappingStart(0, None),
            Event::Scalar("b".into(), ScalarStyle::Plain, 0, None),
            Event::Scalar("".into(), ScalarStyle::Plain, 0, None),
            Event::MappingEnd,
            Event::SequenceEnd,
            // No `MappingEnd` here.
            Event::SequenceEnd,
            Event::MappingEnd,
            Event::SequenceEnd,
            Event::DocumentEnd,
            Event::StreamEnd,
        ]
    );

    // There needs to be a space between a `:` in a flow sequence and the value.
    assert!(parse_events("[:[:]]").is_err());
    assert!(parse_events("[a:[42]]").is_err());

    // Double-quoted keys may have a value without a space for JSON-compatibility.
    assert_eq!(
        parse_events(r#"["a":[]]"#).unwrap(),
        [
            Event::StreamStart,
            Event::DocumentStart(false),
            Event::SequenceStart(0, None),
            Event::MappingStart(0, None),
            Event::Scalar("a".into(), ScalarStyle::DoubleQuoted, 0, None),
            Event::SequenceStart(0, None),
            Event::SequenceEnd,
            Event::MappingEnd,
            Event::SequenceEnd,
            Event::DocumentEnd,
            Event::StreamEnd,
        ]
    );
}
