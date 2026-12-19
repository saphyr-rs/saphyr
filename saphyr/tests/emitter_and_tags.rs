use saphyr::{LoadableYamlNode, Yaml, YamlEmitter};

fn roundtrip_from_string(input: &str) {
    let yaml = Yaml::load_from_str(input).unwrap();
    let mut emitted = String::new();
    YamlEmitter::new(&mut emitted).dump(&yaml[0]).unwrap();
    println!("{emitted}");
    let roundtripped = Yaml::load_from_str(&emitted).unwrap();
    assert_eq!(yaml, roundtripped);
}

#[test]
fn tagged_mapping_in_sequence() {
    let s = r"
foo:
  - !tag
    name: Alice
    age: 5
    ";

    roundtrip_from_string(s);
}

#[test]
fn tagged_key_in_mapping_in_sequence() {
    let s = r"
foo:
  - !tag name: Alice
    age: 5
    ";

    roundtrip_from_string(s);

    let s = r"
foo:
  - !!str name: Alice
    age: 5
    ";
    roundtrip_from_string(s);
}

#[test]
fn tagged_sequence() {
    let s = r"
foo: !tag
  - name: Alice
    age: 5
    ";

    roundtrip_from_string(s);
}

#[test]
fn tagged_global_mapping() {
    let s = r"
!tag
foo:
  - name: Alice
    age: 5
    ";

    roundtrip_from_string(s);
}

#[test]
fn tagged_key_in_global_mapping() {
    let s = r"
!tag foo:
  - name: Alice
    age: 5
    ";

    roundtrip_from_string(s);
}

#[test]
fn tagged_collection_as_key() {
    // Tagged collections used as keys must be written in explicit form like untagged ones.
    // `{!tag [a, b]: x}` was written as `!tag\n  - a\n  - b: x`, which reads back as a
    // tagged sequence holding `a` and `{b: x}`.
    for s in [
        "{!tag [a, b]: x}",
        "{!tag {a: 1}: x}",
        "{x: 1, !tag [a]: 2}",
        "? !tag [a]\n: x",
        "{!tag []: x, !tag {}: y}",
        "- {!tag [a]: x}",
    ] {
        roundtrip_from_string(s);

        let yaml = Yaml::load_from_str(s).unwrap();
        let mut emitted = String::new();
        let mut emitter = YamlEmitter::new(&mut emitted);
        emitter.compact(false);
        emitter.dump(&yaml[0]).unwrap();
        assert_eq!(yaml, Yaml::load_from_str(&emitted).unwrap(), "{emitted}");
    }
}

#[test]
fn tagged_empty_sequence() {
    let s = r"
foo: !tag []
    ";

    roundtrip_from_string(s);
}

#[test]
fn tagged_empty_mapping() {
    let s = r"
foo: !tag {}
    ";

    roundtrip_from_string(s);
}

fn emit(yaml: &Yaml) -> String {
    let mut emitted = String::new();
    YamlEmitter::new(&mut emitted).dump(yaml).unwrap();
    emitted
}

#[test]
fn non_specific_tag() {
    // The non-specific tag `!` used to be written as `!!`, which does not parse.
    roundtrip_from_string("! a");
    roundtrip_from_string("! 12");
    roundtrip_from_string("- ! [1]\n- ! {a: 1}");
    let yaml = Yaml::load_from_str("! 12").unwrap();
    assert_eq!(emit(&yaml[0]), "---\n! 12");
}

#[test]
fn verbatim_tag() {
    // Verbatim tags used to be written without `!<...>`: as a different, local tag, or, with a
    // `,` in the tag, as a tag that does not parse.
    roundtrip_from_string("!<tag:example.com:x> a");
    roundtrip_from_string("!<tag:example.com,2000:a#b> c");
    roundtrip_from_string("!<!local> c");
    let yaml = Yaml::load_from_str("!<tag:example.com,2000:a%20b> c").unwrap();
    assert_eq!(emit(&yaml[0]), "---\n!<tag:example.com,2000:a%20b> c");
    roundtrip_from_string("!<tag:example.com,2000:a%20b> c");
}

#[test]
fn local_tag_with_escaped_characters() {
    // The suffix of a tag shorthand cannot hold `!`, `%` or flow indicators unescaped.
    roundtrip_from_string("!a%21b c");
    roundtrip_from_string("!a%25b c");
    roundtrip_from_string("!a%2Cb [1]");
    let yaml = Yaml::load_from_str("!a%21b c").unwrap();
    assert_eq!(emit(&yaml[0]), "---\n!a%21b c");
}

#[test]
fn tag_with_declared_handle() {
    // The parser resolves handles declared with `%TAG` to their prefix. They used to be written
    // as `prefix!suffix`, which was read back as a plain string.
    let yaml = Yaml::load_from_str("%TAG !e! tag:example.com,2000:\n--- !e!x%2Fy a").unwrap();
    let emitted = emit(&yaml[0]);
    assert_eq!(emitted, "---\n!<tag:example.com,2000:x/y> a");
    let reloaded = Yaml::load_from_str(&emitted).unwrap();
    let (Yaml::Tagged(tag, node), Yaml::Tagged(reloaded_tag, reloaded_node)) =
        (&yaml[0], &reloaded[0])
    else {
        panic!("expected tagged nodes: {yaml:?}, {reloaded:?}");
    };
    assert_eq!(
        format!("{}{}", tag.handle, tag.suffix),
        format!("{}{}", reloaded_tag.handle, reloaded_tag.suffix)
    );
    assert_eq!(node, reloaded_node);
}

#[test]
fn constructed_core_tags() {
    // Tags built by hand may use the `!!` handle, or the core schema prefix with an empty suffix.
    let tagged = |handle: &str, suffix: &str| {
        Yaml::Tagged(
            std::borrow::Cow::Owned(saphyr_parser::Tag {
                handle: handle.into(),
                suffix: suffix.into(),
            }),
            Box::new(Yaml::Value(saphyr::Scalar::String("a".into()))),
        )
    };
    assert_eq!(emit(&tagged("!!", "x")), "---\n!!x a");
    assert_eq!(
        emit(&tagged("tag:yaml.org,2002:", "")),
        "---\n!<tag:yaml.org,2002:> a"
    );
    assert_eq!(emit(&tagged("!!", "")), "---\n!<tag:yaml.org,2002:> a");
    let reloaded = Yaml::load_from_str("!<tag:yaml.org,2002:> a").unwrap();
    assert_eq!(emit(&reloaded[0]), "---\n!<tag:yaml.org,2002:> a");
}

#[test]
fn core_tag_without_early_parse() {
    // Without early parsing, scalars keep their resolved tag in `Yaml::Representation`.
    let mut parser = saphyr_parser::Parser::new_from_str("!!str 12");
    let mut loader = saphyr::YamlLoader::<Yaml>::default();
    loader.early_parse(false);
    parser.load(&mut loader, true).unwrap();
    let docs = loader.into_documents();
    assert_eq!(emit(&docs[0]), "---\n!!str 12");
}
