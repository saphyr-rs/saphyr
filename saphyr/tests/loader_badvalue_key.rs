//! Regression tests for the loader's key/value desync when a mapping key
//! resolves to `BadValue`.
//!
//! The loader used to use `BadValue` itself as the "no key parsed yet"
//! sentinel in its key stack. A key that legitimately resolves to `BadValue`
//! (e.g. a scalar whose tag cannot be parsed) was therefore mistaken for the
//! sentinel: the following value was taken as the next key, shifting keys and
//! values by one and dropping the last value.

use saphyr::{
    AnnotatedMapping, AnnotatedMappingOwned, LoadableYamlNode, Mapping, MappingOwned, MarkedYaml,
    MarkedYamlOwned, Scalar, ScalarOwned, Yaml, YamlData, YamlDataOwned, YamlOwned,
};

/// A mapping with a single `BadValue` key mapping to `"bar"`.
fn expected_yaml_mapping() -> Yaml<'static> {
    let mut mapping = Mapping::new();
    mapping.insert(Yaml::BadValue, Yaml::Value(Scalar::String("bar".into())));
    Yaml::Mapping(mapping)
}

/// A mapping with a `BadValue` key and a `"a"` key.
fn expected_yaml_mapping_two_entries() -> Yaml<'static> {
    let mut mapping = Mapping::new();
    mapping.insert(Yaml::BadValue, Yaml::Value(Scalar::String("bar".into())));
    mapping.insert(
        Yaml::Value(Scalar::String("a".into())),
        Yaml::Value(Scalar::String("b".into())),
    );
    Yaml::Mapping(mapping)
}

#[test]
fn test_badvalue_key_does_not_shift_values() {
    let docs = Yaml::load_from_str("{ !!int foo: bar }").unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0], expected_yaml_mapping());
}

#[test]
fn test_badvalue_key_does_not_shift_values_with_following_entry() {
    let docs = Yaml::load_from_str("{ !!int foo: bar, a: b }").unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0], expected_yaml_mapping_two_entries());
}

#[test]
fn test_badvalue_key_does_not_shift_values_owned() {
    let docs = YamlOwned::load_from_str("{ !!int foo: bar }").unwrap();
    assert_eq!(docs.len(), 1);

    let mut expected = MappingOwned::new();
    expected.insert(
        YamlOwned::BadValue,
        YamlOwned::Value(ScalarOwned::String("bar".into())),
    );
    assert_eq!(docs[0], YamlOwned::Mapping(expected));
}

#[test]
fn test_badvalue_key_does_not_shift_values_marked() {
    let docs = MarkedYaml::load_from_str("{ !!int foo: bar }").unwrap();
    assert_eq!(docs.len(), 1);

    let mut expected = AnnotatedMapping::new();
    expected.insert(
        MarkedYaml {
            span: saphyr_parser::Span::default(),
            data: YamlData::BadValue,
        },
        MarkedYaml {
            span: saphyr_parser::Span::default(),
            data: YamlData::Value(Scalar::String("bar".into())),
        },
    );
    assert_eq!(
        docs[0].data,
        YamlData::Mapping(expected),
        "got: {:?}",
        docs[0].data
    );
}

#[test]
fn test_badvalue_key_does_not_shift_values_marked_owned() {
    let docs = MarkedYamlOwned::load_from_str("{ !!int foo: bar }").unwrap();
    assert_eq!(docs.len(), 1);

    let mut expected = AnnotatedMappingOwned::new();
    expected.insert(
        MarkedYamlOwned {
            span: saphyr_parser::Span::default(),
            data: YamlDataOwned::BadValue,
        },
        MarkedYamlOwned {
            span: saphyr_parser::Span::default(),
            data: YamlDataOwned::Value(ScalarOwned::String("bar".into())),
        },
    );
    assert_eq!(
        docs[0].data,
        YamlDataOwned::Mapping(expected),
        "got: {:?}",
        docs[0].data
    );
}
