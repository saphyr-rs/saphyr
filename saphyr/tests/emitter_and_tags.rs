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
