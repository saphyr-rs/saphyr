pub mod testing;

use testing::{documents, nested_map, nested_seq, parse_in_thread, scalars};

use saphyr_parser::{Event, ParseOptions, Parser};

#[test]
fn deep_block_mapping_is_rejected() {
    let err = parse_in_thread(nested_map(12_000)).unwrap_err();
    assert!(err.contains("recursion limit exceeded"), "{err}");
}

#[test]
fn deep_block_sequence_is_rejected() {
    let err = parse_in_thread(nested_seq(700)).unwrap_err();
    assert!(err.contains("recursion limit exceeded"), "{err}");
}

#[test]
fn moderate_block_nesting_is_accepted() {
    assert!(parse_in_thread(nested_map(100)).is_ok());
    assert!(parse_in_thread(nested_seq(100)).is_ok());
}

#[test]
fn deep_block_mapping_loads_without_hanging() {
    use saphyr_parser::{Parser as P, SpannedEventReceiver};
    struct R;
    impl<'a> SpannedEventReceiver<'a> for R {
        fn on_event(&mut self, _: Event<'a>, _: saphyr_parser::Span) {}
    }
    let text = nested_map(12_000);
    let res = std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(move || {
            P::new_from_str(&text)
                .load(&mut R, true)
                .map_err(|e| e.to_string())
        })
        .unwrap()
        .join()
        .unwrap();
    assert!(res.is_err());
}

/// `depth` nested block mappings.
fn maps(depth: usize) -> String {
    (0..depth).fold(String::new(), |mut text, i| {
        text.push_str(&" ".repeat(i));
        text.push_str("k:\n");
        text
    })
}

/// `depth` nested block sequences, written on one line.
fn seqs(depth: usize) -> String {
    format!("{}v\n", "- ".repeat(depth))
}

/// Alternating block sequences and mappings, `2 * pairs` deep.
fn mixed(pairs: usize) -> String {
    (0..pairs).fold(String::new(), |mut text, i| {
        text.push_str(&" ".repeat(i * 3));
        text.push_str("- k:\n");
        text
    })
}

fn parses(text: &str, options: ParseOptions) -> bool {
    Parser::new_from_str_with_options(text, options).all(|event| event.is_ok())
}

#[test]
fn max_block_depth_is_exact() {
    for limit in [1, 2, 7, 300] {
        let options = ParseOptions::default().max_block_depth(limit);
        assert!(parses(&maps(limit), options.clone()), "maps {limit}");
        assert!(!parses(&maps(limit + 1), options.clone()), "maps {limit}");
        assert!(parses(&seqs(limit), options.clone()), "seqs {limit}");
        assert!(!parses(&seqs(limit + 1), options), "seqs {limit}");
    }
    let options = ParseOptions::default().max_block_depth(10);
    assert!(parses(&mixed(5), options.clone()));
    assert!(!parses(&mixed(6), options));
}

#[test]
fn default_max_block_depth_applies_to_every_constructor() {
    let limit = ParseOptions::DEFAULT_MAX_BLOCK_DEPTH;
    assert_eq!(ParseOptions::default().max_block_depth, limit);
    for (depth, ok) in [(limit, true), (limit + 1, false)] {
        let text = maps(depth);
        assert_eq!(Parser::new_from_str(&text).all(|e| e.is_ok()), ok);
        assert_eq!(Parser::new_from_iter(text.chars()).all(|e| e.is_ok()), ok);
    }
}

#[test]
fn max_block_depth_applies_to_iter_input() {
    let options = ParseOptions::default().max_block_depth(2);
    let text = maps(3);
    let mut parser = Parser::new_from_iter_with_options(text.chars(), options);
    assert!(parser.any(|e| e.is_err()));
}

#[test]
fn closed_blocks_do_not_count_towards_max_block_depth() {
    let options = ParseOptions::default().max_block_depth(2);
    assert!(parses(&"- a: 1\n  b: 2\n".repeat(20), options.clone()));
    assert!(parses(&"a:\n  b: 1\n---\n".repeat(20), options));
}

#[test]
fn zero_max_block_depth_rejects_only_block_collections() {
    let options = ParseOptions::default().max_block_depth(0);
    assert!(parses("scalar\n", options.clone()));
    assert!(parses("{a: [b]}\n", options.clone()));
    assert!(!parses("a: b\n", options.clone()));
    assert!(!parses("- a\n", options));
}

#[test]
fn keep_tags_can_be_set_through_options() {
    let text = "%TAG !p! tag:example.com,2011:\n--- !p!A\na: b\n--- !p!B\nc: d\n";
    assert!(!parses(text, ParseOptions::default()));
    assert!(parses(text, ParseOptions::default().keep_tags(true)));
}

#[test]
fn indentless_sequences_do_not_count_towards_max_block_depth() {
    // Each `-` after the first is in the same column as the key above it. Only the outermost
    // sequence and the 9 mappings are counted, although 18 collections are nested.
    let options = ParseOptions::default().max_block_depth(10);
    assert!(parses(&nested_seq(9), options.clone()));
    assert!(!parses(&nested_seq(10), options));
}

/// A comment that is less indented than the content ends the scalar, even if the scalar is empty.
#[test]
fn comment_after_empty_scalar_with_indentation_indicator() {
    assert_eq!(scalars("|2\n# c\n"), [""]);
    assert_eq!(scalars("- |2\n # c\n- b\n"), ["", "b"]);
    assert_eq!(
        scalars("a:\n  b: >4-\n    # c\n  d: e\n"),
        ["a", "b", "", "d", "e"]
    );
    assert_eq!(scalars("- |2+\n\n # c\n- b\n"), ["\n", "b"]);
}

/// `#` at the indentation of the content is content.
#[test]
fn hash_at_content_indentation() {
    assert_eq!(scalars("- |2\n  # c\n- b\n"), ["# c\n", "b"]);
}

/// Anything else there is still an error.
#[test]
fn other_text_after_empty_scalar_with_indentation_indicator() {
    assert!(Parser::new_from_str("- |2\n x\n- b\n").any(|item| item.is_err()));
}

/// Without an indicator, the empty lines must not be indented more than the comment, see
/// yaml-test-suite S98Z.
#[test]
fn comment_less_indented_than_leading_empty_lines() {
    assert!(Parser::new_from_str("- |\n   \n # c\n- b\n").any(|item| item.is_err()));
}

/// A block scalar that is not indented at the root ends at a line with `---`, as it does at
/// `...`.
#[test]
fn unindented_block_scalar_ends_at_document_start() {
    assert_eq!(documents("|-\nz\n---\na\n"), ["z", "a"]);
    assert_eq!(documents("|\nz\n\n---\na\n"), ["z\n", "a"]);
    assert_eq!(documents(">-\nz\ny\n--- b\n"), ["z y", "b"]);
    assert_eq!(documents("|-\nz\n...\n---\na\n"), ["z", "a"]);
    // Not markers.
    assert_eq!(documents("|-\nz\n---a\n"), ["z\n---a"]);
    assert_eq!(documents("|-\nz\n --- \n"), ["z\n --- "]);
}

/// A last line holding only indentation, with no line break after it, is an empty line, which
/// clip chomping drops.
#[test]
fn clip_drops_unterminated_whitespace_line() {
    assert_eq!(scalars("|\n a\n "), ["a\n"]);
    assert_eq!(scalars(">\n a\n "), ["a\n"]);
    assert_eq!(scalars("|\n |\n "), ["|\n"]);
    assert_eq!(scalars(">\n\n folded>-\n\n "), ["\nfolded>-\n"]);
    assert_eq!(scalars("|2\n  a\n  "), ["a\n"]);
    assert_eq!(scalars("k: |\n  a\n  "), ["k", "a\n"]);
    assert_eq!(scalars("|-\n a\n "), ["a"]);
}

/// Keep chomping keeps that empty line, as yaml-test-suite JEF9 does for `- |+\n   `.
#[test]
fn keep_keeps_unterminated_whitespace_line() {
    assert_eq!(scalars("|+\n a\n "), ["a\n\n"]);
    assert_eq!(scalars("--- |+\n ab\n \n "), ["ab\n\n\n"]);
    assert_eq!(scalars("|+\n a"), ["a\n"]);
}
