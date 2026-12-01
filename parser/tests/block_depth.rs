use saphyr_parser::{Event, ParseOptions, Parser};

fn nested_map(levels: usize) -> String {
    let mut text = String::from("a:\n");
    for level in 0..levels {
        text.push_str(&" ".repeat(level + 1));
        text.push_str("k:\n");
    }
    text.push_str(&" ".repeat(levels + 1));
    text.push_str("v: 1\n");
    text
}

fn nested_seq(levels: usize) -> String {
    let mut text = String::new();
    for level in 0..levels {
        text.push_str(&" ".repeat(level * 2));
        text.push_str("- k:\n");
    }
    text
}

fn scan(text: String) -> Result<usize, String> {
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

#[test]
fn deep_block_mapping_is_rejected() {
    let err = scan(nested_map(12_000)).unwrap_err();
    assert!(err.contains("recursion limit exceeded"), "{err}");
}

#[test]
fn deep_block_sequence_is_rejected() {
    let err = scan(nested_seq(700)).unwrap_err();
    assert!(err.contains("recursion limit exceeded"), "{err}");
}

#[test]
fn moderate_block_nesting_is_accepted() {
    assert!(scan(nested_map(100)).is_ok());
    assert!(scan(nested_seq(100)).is_ok());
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
