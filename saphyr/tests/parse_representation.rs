//! Regression tests for `parse_representation` and `parse_representation_recursive`.
//!
//! Previously, both methods called `self.take()` (replacing `*self` with `BadValue`)
//! without restoring non-matching variants, silently destroying `Value`, `Sequence`,
//! `Mapping`, `Tagged`, and `Alias` nodes while returning `true`. In addition,
//! `parse_representation` wrapped non-Core-Schema tagged representations in `Value`
//! instead of `Tagged`, contradicting `YamlLoader::early_parse(true)`.

use std::borrow::Cow;

use saphyr::{
    AnnotatedMapping, AnnotatedMappingOwned, AnnotatedNode, AnnotatedNodeOwned, LoadableYamlNode,
    Mapping, MappingOwned, MarkedYaml, MarkedYamlOwned, Scalar, ScalarOwned, ScalarStyle, Tag,
    Yaml, YamlData, YamlDataOwned, YamlLoader, YamlOwned,
};
use saphyr_parser::{Marker, Parser, Span};

fn core_tag(suffix: &str) -> Tag {
    Tag {
        handle: "tag:yaml.org,2002:".into(),
        suffix: suffix.into(),
    }
}

fn custom_tag(suffix: &str) -> Tag {
    Tag {
        handle: "!".into(),
        suffix: suffix.into(),
    }
}

fn sample_span(index: usize) -> Span {
    Span::new(
        Marker::new(index, 1, index + 1),
        Marker::new(index + 3, 1, index + 4),
    )
}

fn load_lazy<'input, Node: LoadableYamlNode<'input>>(input: &'input str) -> Vec<Node> {
    let mut loader = YamlLoader::<Node>::default();
    loader.early_parse(false);
    Parser::new_from_str(input)
        .load(&mut loader, true)
        .expect("lazy load failed");
    loader.into_documents()
}

#[test]
fn test_parse_representation_preserves_non_representation_variants_yaml() {
    let mut val = Yaml::Value(Scalar::Integer(42));
    assert!(val.parse_representation());
    assert_eq!(val, Yaml::Value(Scalar::Integer(42)));

    let orig_seq = Yaml::Sequence(vec![Yaml::Representation(
        "123".into(),
        ScalarStyle::Plain,
        None,
    )]);
    let mut seq = orig_seq.clone();
    assert!(seq.parse_representation());
    assert_eq!(seq, orig_seq);

    let mut map = Mapping::new();
    map.insert(
        Yaml::Representation("k".into(), ScalarStyle::Plain, None),
        Yaml::Representation("10".into(), ScalarStyle::Plain, None),
    );
    let orig_map = Yaml::Mapping(map);
    let mut map_node = orig_map.clone();
    assert!(map_node.parse_representation());
    assert_eq!(map_node, orig_map);

    let orig_tagged = Yaml::Tagged(
        Cow::Owned(custom_tag("custom")),
        Box::new(Yaml::Value(Scalar::Integer(42))),
    );
    let mut tagged = orig_tagged.clone();
    assert!(tagged.parse_representation());
    assert_eq!(tagged, orig_tagged);

    let orig_tagged_rep = Yaml::Tagged(
        Cow::Owned(custom_tag("custom")),
        Box::new(Yaml::Representation("42".into(), ScalarStyle::Plain, None)),
    );
    let mut tagged_rep = orig_tagged_rep.clone();
    assert!(tagged_rep.parse_representation());
    assert_eq!(tagged_rep, orig_tagged_rep);

    let mut alias = Yaml::Alias(7);
    assert!(alias.parse_representation());
    assert_eq!(alias, Yaml::Alias(7));

    let mut bad = Yaml::BadValue;
    assert!(bad.parse_representation());
    assert_eq!(bad, Yaml::BadValue);
}

#[test]
fn test_parse_representation_representation_variants_yaml() {
    let mut untagged = Yaml::Representation("123".into(), ScalarStyle::Plain, None);
    assert!(untagged.parse_representation());
    assert_eq!(untagged, Yaml::Value(Scalar::Integer(123)));

    let mut core_str = Yaml::Representation(
        "123".into(),
        ScalarStyle::Plain,
        Some(Cow::Owned(core_tag("str"))),
    );
    assert!(core_str.parse_representation());
    assert_eq!(core_str, Yaml::Value(Scalar::String("123".into())));

    let mut core_invalid = Yaml::Representation(
        "foo".into(),
        ScalarStyle::Plain,
        Some(Cow::Owned(core_tag("int"))),
    );
    assert!(!core_invalid.parse_representation());
    assert_eq!(core_invalid, Yaml::BadValue);

    let mut non_core_plain = Yaml::Representation(
        "42".into(),
        ScalarStyle::Plain,
        Some(Cow::Owned(custom_tag("custom"))),
    );
    assert!(non_core_plain.parse_representation());
    let early_plain = Yaml::load_from_str("!custom 42").unwrap().remove(0);
    assert_eq!(non_core_plain, early_plain);
    assert_eq!(
        non_core_plain,
        Yaml::Tagged(
            Cow::Owned(custom_tag("custom")),
            Box::new(Yaml::Value(Scalar::Integer(42))),
        )
    );

    let mut non_core_quoted = Yaml::Representation(
        "42".into(),
        ScalarStyle::SingleQuoted,
        Some(Cow::Owned(custom_tag("custom"))),
    );
    assert!(non_core_quoted.parse_representation());
    let early_quoted = Yaml::load_from_str("!custom '42'").unwrap().remove(0);
    assert_eq!(non_core_quoted, early_quoted);
}

#[test]
fn test_parse_representation_recursive_yaml() {
    let mut val = Yaml::Value(Scalar::Integer(42));
    assert!(val.parse_representation_recursive());
    assert_eq!(val, Yaml::Value(Scalar::Integer(42)));

    let mut alias = Yaml::Alias(3);
    assert!(alias.parse_representation_recursive());
    assert_eq!(alias, Yaml::Alias(3));

    let mut bad = Yaml::BadValue;
    assert!(bad.parse_representation_recursive());
    assert_eq!(bad, Yaml::BadValue);

    let mut seq = Yaml::Sequence(vec![Yaml::Representation(
        "123".into(),
        ScalarStyle::Plain,
        None,
    )]);
    assert!(seq.parse_representation_recursive());
    assert_eq!(seq, Yaml::Sequence(vec![Yaml::Value(Scalar::Integer(123))]));
    // Idempotent on second call.
    assert!(seq.parse_representation_recursive());
    assert_eq!(seq, Yaml::Sequence(vec![Yaml::Value(Scalar::Integer(123))]));

    // Tagged value survives untouched.
    let mut tagged_val = Yaml::Tagged(
        Cow::Owned(custom_tag("custom")),
        Box::new(Yaml::Value(Scalar::Integer(42))),
    );
    assert!(tagged_val.parse_representation_recursive());
    assert_eq!(
        tagged_val,
        Yaml::Tagged(
            Cow::Owned(custom_tag("custom")),
            Box::new(Yaml::Value(Scalar::Integer(42))),
        )
    );

    // Tagged container recurses into its children.
    let mut tagged_seq = Yaml::Tagged(
        Cow::Owned(custom_tag("degrees")),
        Box::new(Yaml::Sequence(vec![
            Yaml::Representation("45".into(), ScalarStyle::Plain, None),
            Yaml::Representation(
                "30".into(),
                ScalarStyle::Plain,
                Some(Cow::Owned(custom_tag("inner"))),
            ),
        ])),
    );
    assert!(tagged_seq.parse_representation_recursive());
    assert_eq!(
        tagged_seq,
        Yaml::Tagged(
            Cow::Owned(custom_tag("degrees")),
            Box::new(Yaml::Sequence(vec![
                Yaml::Value(Scalar::Integer(45)),
                Yaml::Tagged(
                    Cow::Owned(custom_tag("inner")),
                    Box::new(Yaml::Value(Scalar::Integer(30))),
                ),
            ])),
        )
    );

    // Nested Sequence -> Mapping -> Sequence plus pre-existing Value entries.
    let mut inner_map = Mapping::new();
    inner_map.insert(
        Yaml::Representation("nums".into(), ScalarStyle::Plain, None),
        Yaml::Sequence(vec![
            Yaml::Representation("1".into(), ScalarStyle::Plain, None),
            Yaml::Value(Scalar::Integer(2)),
        ]),
    );
    inner_map.insert(
        Yaml::Value(Scalar::String("existing".into())),
        Yaml::Value(Scalar::Boolean(true)),
    );
    let mut nested = Yaml::Sequence(vec![
        Yaml::Mapping(inner_map),
        Yaml::Representation("false".into(), ScalarStyle::Plain, None),
    ]);
    assert!(nested.parse_representation_recursive());

    let mut expected_map = Mapping::new();
    expected_map.insert(
        Yaml::Value(Scalar::String("nums".into())),
        Yaml::Sequence(vec![
            Yaml::Value(Scalar::Integer(1)),
            Yaml::Value(Scalar::Integer(2)),
        ]),
    );
    expected_map.insert(
        Yaml::Value(Scalar::String("existing".into())),
        Yaml::Value(Scalar::Boolean(true)),
    );
    assert_eq!(
        nested,
        Yaml::Sequence(vec![
            Yaml::Mapping(expected_map),
            Yaml::Value(Scalar::Boolean(false)),
        ])
    );

    // Non-short-circuiting failure in Sequence: later siblings are still parsed.
    let mut partial_fail_seq = Yaml::Sequence(vec![
        Yaml::Representation(
            "not_int".into(),
            ScalarStyle::Plain,
            Some(Cow::Owned(core_tag("int"))),
        ),
        Yaml::Representation("99".into(), ScalarStyle::Plain, None),
    ]);
    assert!(!partial_fail_seq.parse_representation_recursive());
    assert_eq!(
        partial_fail_seq,
        Yaml::Sequence(vec![Yaml::BadValue, Yaml::Value(Scalar::Integer(99))])
    );

    // Non-short-circuiting failure in Mapping: remaining keys/values are still parsed.
    let mut partial_fail_map = Mapping::new();
    partial_fail_map.insert(
        Yaml::Representation(
            "bad_key".into(),
            ScalarStyle::Plain,
            Some(Cow::Owned(core_tag("int"))),
        ),
        Yaml::Representation("10".into(), ScalarStyle::Plain, None),
    );
    partial_fail_map.insert(
        Yaml::Representation("good_key".into(), ScalarStyle::Plain, None),
        Yaml::Representation("20".into(), ScalarStyle::Plain, None),
    );
    let mut partial_fail_map_node = Yaml::Mapping(partial_fail_map);
    assert!(!partial_fail_map_node.parse_representation_recursive());
    let mut expected_partial_map = Mapping::new();
    expected_partial_map.insert(Yaml::BadValue, Yaml::Value(Scalar::Integer(10)));
    expected_partial_map.insert(
        Yaml::Value(Scalar::String("good_key".into())),
        Yaml::Value(Scalar::Integer(20)),
    );
    assert_eq!(partial_fail_map_node, Yaml::Mapping(expected_partial_map));
}

#[test]
fn test_parse_representation_owned() {
    // Non-Representation variants survive parse_representation.
    let mut val = YamlOwned::Value(ScalarOwned::Integer(42));
    assert!(val.parse_representation());
    assert_eq!(val, YamlOwned::Value(ScalarOwned::Integer(42)));

    let orig_seq = YamlOwned::Sequence(vec![YamlOwned::Representation(
        "123".into(),
        ScalarStyle::Plain,
        None,
    )]);
    let mut seq = orig_seq.clone();
    assert!(seq.parse_representation());
    assert_eq!(seq, orig_seq);

    let mut map = MappingOwned::new();
    map.insert(
        YamlOwned::Representation("k".into(), ScalarStyle::Plain, None),
        YamlOwned::Representation("10".into(), ScalarStyle::Plain, None),
    );
    let orig_map = YamlOwned::Mapping(map);
    let mut map_node = orig_map.clone();
    assert!(map_node.parse_representation());
    assert_eq!(map_node, orig_map);

    let orig_tagged = YamlOwned::Tagged(
        custom_tag("custom"),
        Box::new(YamlOwned::Value(ScalarOwned::Integer(42))),
    );
    let mut tagged = orig_tagged.clone();
    assert!(tagged.parse_representation());
    assert_eq!(tagged, orig_tagged);

    let mut alias = YamlOwned::Alias(2);
    assert!(alias.parse_representation());
    assert_eq!(alias, YamlOwned::Alias(2));

    // Representation with Core valid, Core invalid, and non-Core tags.
    let mut core_str =
        YamlOwned::Representation("123".into(), ScalarStyle::Plain, Some(core_tag("str")));
    assert!(core_str.parse_representation());
    assert_eq!(
        core_str,
        YamlOwned::Value(ScalarOwned::String("123".into()))
    );

    let mut core_invalid =
        YamlOwned::Representation("foo".into(), ScalarStyle::Plain, Some(core_tag("int")));
    assert!(!core_invalid.parse_representation());
    assert_eq!(core_invalid, YamlOwned::BadValue);

    let mut non_core =
        YamlOwned::Representation("42".into(), ScalarStyle::Plain, Some(custom_tag("custom")));
    assert!(non_core.parse_representation());
    let early = YamlOwned::load_from_str("!custom 42").unwrap().remove(0);
    assert_eq!(non_core, early);

    let mut non_core_quoted = YamlOwned::Representation(
        "42".into(),
        ScalarStyle::SingleQuoted,
        Some(custom_tag("custom")),
    );
    assert!(non_core_quoted.parse_representation());
    let early_quoted = YamlOwned::load_from_str("!custom '42'").unwrap().remove(0);
    assert_eq!(non_core_quoted, early_quoted);

    // Recursive on Sequence, Tagged container, Value, Alias.
    assert!(seq.parse_representation_recursive());
    assert_eq!(
        seq,
        YamlOwned::Sequence(vec![YamlOwned::Value(ScalarOwned::Integer(123))])
    );

    let mut tagged_seq = YamlOwned::Tagged(
        custom_tag("degrees"),
        Box::new(YamlOwned::Sequence(vec![YamlOwned::Representation(
            "45".into(),
            ScalarStyle::Plain,
            None,
        )])),
    );
    assert!(tagged_seq.parse_representation_recursive());
    assert_eq!(
        tagged_seq,
        YamlOwned::Tagged(
            custom_tag("degrees"),
            Box::new(YamlOwned::Sequence(vec![YamlOwned::Value(
                ScalarOwned::Integer(45)
            )])),
        )
    );

    assert!(val.parse_representation_recursive());
    assert_eq!(val, YamlOwned::Value(ScalarOwned::Integer(42)));
    assert!(alias.parse_representation_recursive());
    assert_eq!(alias, YamlOwned::Alias(2));
}

#[test]
fn test_parse_representation_marked() {
    let mut val = MarkedYaml {
        span: sample_span(1),
        data: YamlData::Value(Scalar::Integer(42)),
    };
    assert!(val.data.parse_representation());
    assert_eq!(val.data, YamlData::Value(Scalar::Integer(42)));
    assert_eq!(val.span, sample_span(1));

    let mut alias = MarkedYaml {
        span: sample_span(2),
        data: YamlData::Alias(5),
    };
    assert!(alias.data.parse_representation());
    assert_eq!(alias.data, YamlData::Alias(5));
    assert!(alias.parse_representation_recursive());
    assert_eq!(alias.data, YamlData::Alias(5));

    let mut non_core = MarkedYaml {
        span: sample_span(3),
        data: YamlData::Representation(
            "42".into(),
            ScalarStyle::Plain,
            Some(Cow::Owned(custom_tag("custom"))),
        ),
    };
    assert!(non_core.data.parse_representation());
    let early = MarkedYaml::load_from_str("!custom 42").unwrap().remove(0);
    assert_eq!(non_core, early);
    assert_eq!(non_core.span, sample_span(3));

    let mut map = AnnotatedMapping::new();
    map.insert(
        MarkedYaml {
            span: sample_span(10),
            data: YamlData::Representation("k".into(), ScalarStyle::Plain, None),
        },
        MarkedYaml {
            span: sample_span(14),
            data: YamlData::Sequence(vec![
                MarkedYaml {
                    span: sample_span(18),
                    data: YamlData::Representation("123".into(), ScalarStyle::Plain, None),
                },
                MarkedYaml {
                    span: sample_span(22),
                    data: YamlData::Value(Scalar::Boolean(true)),
                },
            ]),
        },
    );
    let mut doc = MarkedYaml {
        span: sample_span(0),
        data: YamlData::Tagged(
            Cow::Owned(custom_tag("wrap")),
            Box::new(MarkedYaml {
                span: sample_span(5),
                data: YamlData::Mapping(map),
            }),
        ),
    };

    // Non-recursive leaves Tagged intact.
    let snapshot = doc.clone();
    assert!(doc.data.parse_representation());
    assert_eq!(doc, snapshot);

    // Recursive converts descendants and preserves spans.
    assert!(doc.parse_representation_recursive());
    assert_eq!(doc.span, sample_span(0));
    let inner = doc.data.get_tagged_node().expect("expected Tagged");
    assert_eq!(inner.span, sample_span(5));
    let seq = inner.data.as_mapping_get("k").expect("expected key 'k'");
    assert_eq!(seq.span, sample_span(14));
    let items = seq.data.as_sequence().expect("expected Sequence");
    assert_eq!(items[0].data, YamlData::Value(Scalar::Integer(123)));
    assert_eq!(items[0].span, sample_span(18));
    assert_eq!(items[1].data, YamlData::Value(Scalar::Boolean(true)));
    assert_eq!(items[1].span, sample_span(22));
}

#[test]
fn test_parse_representation_marked_owned() {
    let mut val = MarkedYamlOwned {
        span: sample_span(1),
        data: YamlDataOwned::Value(ScalarOwned::Integer(42)),
    };
    assert!(val.data.parse_representation());
    assert_eq!(val.data, YamlDataOwned::Value(ScalarOwned::Integer(42)));
    assert_eq!(val.span, sample_span(1));

    let mut non_core = MarkedYamlOwned {
        span: sample_span(3),
        data: YamlDataOwned::Representation(
            "42".into(),
            ScalarStyle::Plain,
            Some(custom_tag("custom")),
        ),
    };
    assert!(non_core.data.parse_representation());
    let early = MarkedYamlOwned::load_from_str("!custom 42")
        .unwrap()
        .remove(0);
    assert_eq!(non_core, early);
    assert_eq!(non_core.span, sample_span(3));

    let mut map = AnnotatedMappingOwned::new();
    map.insert(
        MarkedYamlOwned {
            span: sample_span(10),
            data: YamlDataOwned::Representation("k".into(), ScalarStyle::Plain, None),
        },
        MarkedYamlOwned {
            span: sample_span(14),
            data: YamlDataOwned::Sequence(vec![
                MarkedYamlOwned {
                    span: sample_span(18),
                    data: YamlDataOwned::Representation("123".into(), ScalarStyle::Plain, None),
                },
                MarkedYamlOwned {
                    span: sample_span(22),
                    data: YamlDataOwned::Value(ScalarOwned::Boolean(true)),
                },
            ]),
        },
    );
    let mut doc = MarkedYamlOwned {
        span: sample_span(0),
        data: YamlDataOwned::Tagged(
            custom_tag("wrap"),
            Box::new(MarkedYamlOwned {
                span: sample_span(5),
                data: YamlDataOwned::Mapping(map),
            }),
        ),
    };

    let snapshot = doc.clone();
    assert!(doc.data.parse_representation());
    assert_eq!(doc, snapshot);

    assert!(doc.parse_representation_recursive());
    assert_eq!(doc.span, sample_span(0));
    let inner = doc.data.get_tagged_node().expect("expected Tagged");
    assert_eq!(inner.span, sample_span(5));
    let seq = inner.data.as_mapping_get("k").expect("expected key 'k'");
    assert_eq!(seq.span, sample_span(14));
    let items = seq.data.as_sequence().expect("expected Sequence");
    assert_eq!(
        items[0].data,
        YamlDataOwned::Value(ScalarOwned::Integer(123))
    );
    assert_eq!(items[0].span, sample_span(18));
    assert_eq!(
        items[1].data,
        YamlDataOwned::Value(ScalarOwned::Boolean(true))
    );
    assert_eq!(items[1].span, sample_span(22));
}

#[test]
fn test_early_parse_false_then_recursive_matches_early_parse_true() {
    let input = "\
- 123
- !!str 456
- !custom 42
- !custom '42'
- !degrees [45, !inner 30, 'plain']
- !cfg
  a: 1
  b: !flag true
  nested:
    - ~
    - 3.5
";

    let expected_yaml = Yaml::load_from_str(input).unwrap();
    let mut lazy_yaml = load_lazy::<Yaml>(input);
    for doc in &mut lazy_yaml {
        assert!(doc.parse_representation_recursive());
    }
    assert_eq!(lazy_yaml, expected_yaml);

    let expected_owned = YamlOwned::load_from_str(input).unwrap();
    let mut lazy_owned = load_lazy::<YamlOwned>(input);
    for doc in &mut lazy_owned {
        assert!(doc.parse_representation_recursive());
    }
    assert_eq!(lazy_owned, expected_owned);

    let expected_marked = MarkedYaml::load_from_str(input).unwrap();
    let mut lazy_marked = load_lazy::<MarkedYaml>(input);
    for doc in &mut lazy_marked {
        assert!(doc.parse_representation_recursive());
    }
    assert_eq!(lazy_marked, expected_marked);

    let expected_marked_owned = MarkedYamlOwned::load_from_str(input).unwrap();
    let mut lazy_marked_owned = load_lazy::<MarkedYamlOwned>(input);
    for doc in &mut lazy_marked_owned {
        assert!(doc.parse_representation_recursive());
    }
    assert_eq!(lazy_marked_owned, expected_marked_owned);
}
