#![allow(clippy::bool_assert_comparison)]
#![allow(clippy::float_cmp)]

use std::fmt::Write;

use saphyr::{LoadableYamlNode, Scalar, Yaml, YamlEmitter, YamlLoader};
use saphyr_parser::Parser;

#[test]
fn test_api() {
    let s = "
# from yaml-cpp example
- name: Ogre
  position: [0, 5, 0]
  powers:
    - name: Club
      damage: 10
    - name: Fist
      damage: 8
- name: Dragon
  position: [1, 0, 10]
  powers:
    - name: Fire Breath
      damage: 25
    - name: Claws
      damage: 15
- name: Wizard
  position: [5, -3, 0]
  powers:
    - name: Acid Rain
      damage: 50
    - name: Staff
      damage: 3
";
    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];

    assert_eq!(doc[0]["name"].as_str().unwrap(), "Ogre");

    let mut writer = String::new();
    {
        let mut emitter = YamlEmitter::new(&mut writer);
        emitter.dump(doc).unwrap();
    }

    assert!(!writer.is_empty());
}

#[test]
fn test_coerce() {
    let s = "---
a: 1
b: 2.2
c: [1, 2]
";
    let out = Yaml::load_from_str(s).unwrap();
    let doc = &out[0];
    assert_eq!(doc["a"].as_integer().unwrap(), 1i64);
    assert_eq!(doc["b"].as_floating_point().unwrap(), 2.2f64);
    assert_eq!(doc["c"][1].as_integer().unwrap(), 2i64);
    assert!(!doc.contains_mapping_key("d"));
}

#[test]
fn test_anchor() {
    let s = "
a1: &DEFAULT
    b1: 4
    b2: d
a2: *DEFAULT
";
    let out = Yaml::load_from_str(s).unwrap();
    let doc = &out[0];
    assert_eq!(doc["a2"]["b1"].as_integer().unwrap(), 4);
}

#[test]
fn test_bad_anchor() {
    let s = "
a1: &DEFAULT
    b1: 4
    b2: *DEFAULT
";
    let out = Yaml::load_from_str(s).unwrap();
    let doc = &out[0];
    assert_eq!(doc["a1"]["b2"], Yaml::BadValue);
}

#[test]
fn test_legitimate_alias_fanout_is_not_rejected() {
    // Five levels of 9-way anchor reuse materialize ~14k nodes (well under the
    // default 100_000-node alias budget) and must still load normally.
    let s = "
a: &a [\"lol\"]
b: &b [*a,*a,*a,*a,*a,*a,*a,*a,*a]
c: &c [*b,*b,*b,*b,*b,*b,*b,*b,*b]
d: &d [*c,*c,*c,*c,*c,*c,*c,*c,*c]
e: [*d,*d,*d,*d,*d,*d,*d,*d,*d]
";
    let docs = Yaml::load_from_str(s).unwrap();
    assert_eq!(docs.len(), 1);
}

#[test]
fn test_alias_bomb_is_rejected() {
    // Regression test for https://github.com/saphyr-rs/saphyr/issues/109 (YAML
    // "billion laughs" alias-bomb): unconditional deep-cloning of anchor subtrees
    // during Event::Alias resolution let a tiny nested-anchor payload expand into
    // an exponential number of nodes, exhausting memory. This is the same 9-way
    // fan-out from the issue, but truncated to six anchor levels: that already
    // materializes ~125k nodes through alias resolution alone (crossing the
    // default 100_000-node budget), while staying cheap enough to actually
    // allocate here -- the issue's full 9-level payload legitimately tries to
    // produce ~43 million nodes, which is unsafe to run in a test.
    let s = "
a: &a [\"lol\"]
b: &b [*a,*a,*a,*a,*a,*a,*a,*a,*a]
c: &c [*b,*b,*b,*b,*b,*b,*b,*b,*b]
d: &d [*c,*c,*c,*c,*c,*c,*c,*c,*c]
e: &e [*d,*d,*d,*d,*d,*d,*d,*d,*d]
f: [*e,*e,*e,*e,*e,*e,*e,*e,*e]
";
    let err = Yaml::load_from_str(s).expect_err("alias bomb should be rejected");
    assert!(err.to_string().contains("alias"), "unexpected error: {err}");
}

#[test]
fn test_alias_bomb_in_mapping_keys_is_rejected() {
    // Regression test for https://github.com/saphyr-rs/saphyr/issues/167:
    // alias fan-out placed inside mapping keys must also consume the alias
    // expansion budget. Five levels of 10-way fan-out cross the default
    // 100_000-node budget while remaining small enough to fail fast if the
    // guard is broken.
    let s = "
? &a1 {? [1,1,1,1,1,1,1,1,1,1] : 0}
: x
? &a2 {? [*a1,*a1,*a1,*a1,*a1,*a1,*a1,*a1,*a1,*a1] : 0}
: x
? &a3 {? [*a2,*a2,*a2,*a2,*a2,*a2,*a2,*a2,*a2,*a2] : 0}
: x
? &a4 {? [*a3,*a3,*a3,*a3,*a3,*a3,*a3,*a3,*a3,*a3] : 0}
: x
? &a5 {? [*a4,*a4,*a4,*a4,*a4,*a4,*a4,*a4,*a4,*a4] : 0}
: x
";
    let err = Yaml::load_from_str(s).expect_err("mapping-key alias bomb should be rejected");
    assert!(err.to_string().contains("alias"), "unexpected error: {err}");
}

#[test]
fn test_alias_limit_counts_mapping_key_subtrees() {
    // `&a` is a mapping (1) with a 3-element sequence key (1 + 3 = 4) and a
    // scalar value (1), for 6 nodes total. Expanding `*a` must require a budget
    // of at least 6 nodes.
    let s = "
first: &a
  ? [1, 2, 3]
  : 0
second: *a
";
    let load_with_limit = |limit| {
        let mut parser = Parser::new_from_str(s);
        let mut loader = YamlLoader::<Yaml>::default();
        loader.alias_limit(limit);
        parser.load(&mut loader, true).unwrap();
        loader.error().cloned()
    };

    let err = load_with_limit(5).expect("budget of 5 should reject 6-node alias");
    assert!(err.to_string().contains("alias"), "unexpected error: {err}");
    assert!(
        load_with_limit(6).is_none(),
        "budget of 6 should accept 6-node alias"
    );
}

#[test]
fn test_alias_limit_with_duplicate_keys_counts_all_entries() {
    let load_with_limit = |s, limit| {
        let mut parser = Parser::new_from_str(s);
        let mut loader = YamlLoader::<Yaml>::default();
        loader.allow_duplicate_keys(true);
        loader.alias_limit(limit);
        parser.load(&mut loader, true).unwrap();
        loader.error().cloned()
    };

    // `&a` counts all entries cumulatively: 1 mapping + (1 + 1) + (1 + 1) = 5 nodes.
    let scalar_dup = "
first: &a
  k: 1
  k: 2
second: *a
";
    let err = load_with_limit(scalar_dup, 4)
        .expect("budget of 4 should reject 5-node alias with duplicate scalar keys");
    assert!(err.to_string().contains("alias"), "unexpected error: {err}");
    assert!(
        load_with_limit(scalar_dup, 5).is_none(),
        "budget of 5 should accept 5-node alias with duplicate scalar keys"
    );

    // `&a` counts all entries cumulatively:
    // 1 mapping + (3-node key `[1, 2]` + 4-node value `[3, 4, 5]`) + (3-node key `[1, 2]` + 1-node value `0`) = 12 nodes.
    let complex_dup = "
first: &a
  ? [1, 2]
  : [3, 4, 5]
  ? [1, 2]
  : 0
second: *a
";
    let err = load_with_limit(complex_dup, 11)
        .expect("budget of 11 should reject 12-node alias with duplicate complex keys");
    assert!(err.to_string().contains("alias"), "unexpected error: {err}");
    assert!(
        load_with_limit(complex_dup, 12).is_none(),
        "budget of 12 should accept 12-node alias with duplicate complex keys"
    );

    // Repeated duplicate-key overwrites inside an anchored mapping still count
    // against the alias budget both during overwrite and when the anchor is aliased:
    // `&base` is 4 nodes; `&a` counts 1 + (1 + 4) + (1 + 4) + (1 + 1) = 13 nodes;
    // total alias budget required is 4 + 4 + 13 = 21 nodes.
    let overwrite_with_aliases = "
base: &base [1, 2, 3]
first: &a
  k: *base
  k: *base
  k: 0
second: *a
";
    let err = load_with_limit(overwrite_with_aliases, 7)
        .expect("budget of 7 should reject repeated alias overwrites inside anchored mapping");
    assert!(err.to_string().contains("alias"), "unexpected error: {err}");
    let err = load_with_limit(overwrite_with_aliases, 20)
        .expect("budget of 20 should reject expanding anchored mapping after duplicate overwrites");
    assert!(err.to_string().contains("alias"), "unexpected error: {err}");
    assert!(
        load_with_limit(overwrite_with_aliases, 21).is_none(),
        "budget of 21 should accept expanding anchored mapping after duplicate overwrites"
    );
}

#[test]
fn test_plain_datatype() {
    let s = "
- 'string'
- \"string\"
- string
- 123
- -321
- 1.23
- -1e4
- ~
- null
- true
- false
- !!str 0
- !!int 100
- !!float 2
- !!null ~
- !!bool true
- !!bool false
- 0xFF
# bad values
- !!int string
- !!float string
- !!bool null
- !!null val
- 0o77
- [ 0xF, 0xF ]
- +12345
- [ true, false ]
";
    let out = Yaml::load_from_str(s).unwrap();
    let doc = &out[0];

    assert_eq!(doc[0].as_str().unwrap(), "string");
    assert_eq!(doc[1].as_str().unwrap(), "string");
    assert_eq!(doc[2].as_str().unwrap(), "string");
    assert_eq!(doc[3].as_integer().unwrap(), 123);
    assert_eq!(doc[4].as_integer().unwrap(), -321);
    assert_eq!(doc[5].as_floating_point().unwrap(), 1.23);
    assert_eq!(doc[6].as_floating_point().unwrap(), -1e4);
    assert!(doc[7].is_null());
    assert!(doc[8].is_null());
    assert_eq!(doc[9].as_bool().unwrap(), true);
    assert_eq!(doc[10].as_bool().unwrap(), false);
    assert_eq!(doc[11].as_str().unwrap(), "0");
    assert_eq!(doc[12].as_integer().unwrap(), 100);
    assert_eq!(doc[13].as_floating_point().unwrap(), 2.0);
    assert!(doc[14].is_null());
    assert_eq!(doc[15].as_bool().unwrap(), true);
    assert_eq!(doc[16].as_bool().unwrap(), false);
    assert_eq!(doc[17].as_integer().unwrap(), 255);
    assert!(doc[18].is_badvalue());
    assert!(doc[19].is_badvalue());
    assert!(doc[20].is_badvalue());
    assert!(doc[21].is_badvalue());
    assert_eq!(doc[22].as_integer().unwrap(), 63);
    assert_eq!(doc[23][0].as_integer().unwrap(), 15);
    assert_eq!(doc[23][1].as_integer().unwrap(), 15);
    assert_eq!(doc[24].as_integer().unwrap(), 12345);
    assert!(doc[25][0].as_bool().unwrap());
    assert!(!doc[25][1].as_bool().unwrap());
}

#[test]
fn test_plain_datatype_with_into_methods() {
    let s = "
- 'string'
- \"string\"
- string
- 123
- -321
- 1.23
- -1e4
- true
- false
- !!str 0
- !!int 100
- !!float 2
- !!bool true
- !!bool false
- 0xFF
- 0o77
- +12345
- -.INF
- .NAN
- !!float .INF
";
    let mut out = Yaml::load_from_str(s).unwrap().into_iter();
    let mut doc = out.next().unwrap().into_iter();

    assert_eq!(doc.next().unwrap().into_string().unwrap(), "string");
    assert_eq!(doc.next().unwrap().into_string().unwrap(), "string");
    assert_eq!(doc.next().unwrap().into_string().unwrap(), "string");
    assert_eq!(doc.next().unwrap().into_integer().unwrap(), 123);
    assert_eq!(doc.next().unwrap().into_integer().unwrap(), -321);
    assert_eq!(doc.next().unwrap().into_floating_point().unwrap(), 1.23);
    assert_eq!(doc.next().unwrap().into_floating_point().unwrap(), -1e4);
    assert_eq!(doc.next().unwrap().into_bool().unwrap(), true);
    assert_eq!(doc.next().unwrap().into_bool().unwrap(), false);
    assert_eq!(doc.next().unwrap().into_string().unwrap(), "0");
    assert_eq!(doc.next().unwrap().into_integer().unwrap(), 100);
    assert_eq!(doc.next().unwrap().into_floating_point().unwrap(), 2.0);
    assert_eq!(doc.next().unwrap().into_bool().unwrap(), true);
    assert_eq!(doc.next().unwrap().into_bool().unwrap(), false);
    assert_eq!(doc.next().unwrap().into_integer().unwrap(), 255);
    assert_eq!(doc.next().unwrap().into_integer().unwrap(), 63);
    assert_eq!(doc.next().unwrap().into_integer().unwrap(), 12345);
    assert_eq!(
        doc.next().unwrap().into_floating_point().unwrap(),
        f64::NEG_INFINITY
    );
    assert!(doc.next().unwrap().into_floating_point().is_some());
    assert_eq!(
        doc.next().unwrap().into_floating_point().unwrap(),
        f64::INFINITY
    );
}

#[test]
fn test_mapping_order() {
    let s = "---
b: ~
a: ~
c: ~
";
    let out = Yaml::load_from_str(s).unwrap();
    let first = out.into_iter().next().unwrap();
    let mut iter = first.into_mapping().unwrap().into_iter();
    assert_eq!(
        iter.next(),
        Some((
            Yaml::Value(Scalar::String("b".into())),
            Yaml::Value(Scalar::Null)
        ))
    );
    assert_eq!(
        iter.next(),
        Some((
            Yaml::Value(Scalar::String("a".into())),
            Yaml::Value(Scalar::Null)
        ))
    );
    assert_eq!(
        iter.next(),
        Some((
            Yaml::Value(Scalar::String("c".into())),
            Yaml::Value(Scalar::Null)
        ))
    );
    assert_eq!(None, iter.next());
}

#[test]
fn test_empty_node_is_null() {
    let out = Yaml::load_from_str("email:\n-\n? \n: v\nempty: ''\n").unwrap();
    let doc = &out[0];
    assert_eq!(doc["email"][0], Yaml::Value(Scalar::Null));
    assert_eq!(
        doc.as_mapping().unwrap().get(&Yaml::Value(Scalar::Null)),
        Some(&Yaml::Value(Scalar::String("v".into())))
    );
    assert_eq!(doc["empty"], Yaml::Value(Scalar::String("".into())));
}

#[test]
fn test_integer_key() {
    let s = "
0:
    important: true
1:
    important: false
";
    let out = Yaml::load_from_str(s).unwrap();
    let first = out.into_iter().next().unwrap();
    assert_eq!(first[0]["important"].as_bool().unwrap(), true);
}

#[test]
fn test_nominal_float_parse() {
    // back test for
    // https://github.com/Ethiraric/yaml-rust2/issues/50

    // Test cases derived from https://doc.rust-lang.org/std/primitive.f64.html#impl-FromStr-for-f64

    // Generates a document like so:
    // ```yaml
    // - +nan
    // - -nan
    // - nan
    // - +NAN
    // ...
    // ```
    // Every single one of these values should be parsed as a string in yaml,
    // but would be parsed as a float according to rust. This test verifies they
    // all end up parsed as strings.
    let raw = &["nan", "NAN", "NaN", "inf", "infinity", "Infinity"]
        .iter()
        .fold(String::new(), |mut output, base| {
            write!(output, "- +{base}\n- -{base}\n- {base}\n").unwrap();
            output
        });

    println!("parsing {raw}");

    let doc = Yaml::load_from_str(raw).expect("could not parse document");
    let doc = doc.into_iter().next().unwrap();

    assert!(doc.is_sequence());

    for it in doc {
        assert!(it.as_str().is_some());
    }
}

#[test]
#[cfg(feature = "encoding")]
fn test_load_from_read() {
    let yaml = "- name: Ogre\n  hp: 10\n- name: Dragon\n  hp: 25\n";
    // `&[u8]` implements `std::io::Read`, so it stands in for any reader here.
    let from_read = Yaml::load_from_read(yaml.as_bytes()).unwrap();
    let from_str = Yaml::load_from_str(yaml).unwrap();
    assert_eq!(from_read, from_str);
}

#[test]
#[cfg(feature = "encoding")]
fn test_load_from_read_invalid_utf8() {
    // 0xFF is never valid UTF-8, so reading it into a string fails before parsing.
    let err = Yaml::load_from_read([0xff].as_slice()).unwrap_err();
    assert!(matches!(err, saphyr::LoadError::IO(_)));
}

#[test]
#[cfg(feature = "encoding")]
fn test_load_from_read_malformed_yaml() {
    let err = Yaml::load_from_read("[unterminated".as_bytes()).unwrap_err();
    assert!(matches!(err, saphyr::LoadError::Scan(_)));
}

#[test]
fn test_mapping_duplicate_keys() {
    // https://github.com/saphyr-rs/saphyr/issues/116
    let s = "
a: 1
b: 2
a: 3
";
    let err = Yaml::load_from_str(s).expect_err("duplicate key must not load");
    assert_eq!(err.info(), "duplicated key in mapping");
    // The error points at the second occurrence of `a`.
    assert_eq!(err.marker().line(), 4);
    assert_eq!(err.marker().col(), 0);
}

#[test]
fn test_mapping_duplicate_keys_nested() {
    let s = "
outer:
  - inner: 1
    inner: 2
";
    assert!(Yaml::load_from_str(s).is_err());
}

#[test]
fn test_mapping_duplicate_keys_flow() {
    assert!(Yaml::load_from_str("{ a: 1, a: 2 }").is_err());
}

#[test]
fn test_mapping_distinct_keys() {
    // The same key used in 2 different mappings is not a duplicate.
    let s = "
- a: 1
  b: 2
- a: 3
  b: 4
";
    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];
    assert_eq!(doc[0]["a"].as_integer(), Some(1));
    assert_eq!(doc[0]["b"].as_integer(), Some(2));
    assert_eq!(doc[1]["a"].as_integer(), Some(3));
    assert_eq!(doc[1]["b"].as_integer(), Some(4));
}

#[test]
fn test_mapping_duplicate_keys_allowed() {
    let s = "
a: 1
b: 2
a: 3
";
    let mut parser = Parser::new_from_str(s);
    let mut loader = YamlLoader::<Yaml>::default();
    loader.allow_duplicate_keys(true);
    parser.load(&mut loader, true).unwrap();
    assert!(loader.error().is_none());

    // The last value associated with the key wins.
    let docs = loader.into_documents();
    assert_eq!(docs[0]["a"].as_integer(), Some(3));
    assert_eq!(docs[0]["b"].as_integer(), Some(2));
}

#[test]
fn test_signs_after_a_prefix_are_not_integers() {
    // The sign of an integer comes first, and only once.
    let docs = Yaml::load_from_str(
        "- +5\n- -5\n- +-5\n- -+5\n- 0x-1\n- 0x+1\n- 0o-1\n- 0o+1\n- 0x1f\n- 0o17\n- + 5\n- +",
    )
    .unwrap();
    let items = docs[0].as_vec().unwrap();
    let ints: Vec<_> = items.iter().map(|i| i.as_integer()).collect();
    assert_eq!(
        ints,
        [
            Some(5),
            Some(-5),
            None,
            None,
            None,
            None,
            None,
            None,
            Some(31),
            Some(15),
            None,
            None
        ]
    );
    for item in &items[2..8] {
        assert!(item.is_string(), "{item:?}");
    }
}
