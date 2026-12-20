use std::string::ToString;

use saphyr::{
    LoadableYamlNode, MarkedYaml, MarkedYamlOwned, SafelyIndex, SafelyIndexMut, Scalar,
    ScalarOwned, Yaml, YamlData, YamlDataOwned, YamlOwned,
};

fn get_yaml_mapping() -> Yaml<'static> {
    let s = "
foo: 1
bar: 2
baz: 3";
    let mut docs = Yaml::load_from_str(s).unwrap();
    docs.remove(0)
}

fn get_marked_yaml_mapping() -> MarkedYaml<'static> {
    let s = "
foo: 1
bar: 2
baz: 3";
    let mut docs = MarkedYaml::load_from_str(s).unwrap();
    docs.remove(0)
}

fn get_yaml_sequence() -> Yaml<'static> {
    let s = "
- foo
- bar
- baz";
    let mut docs = Yaml::load_from_str(s).unwrap();
    docs.remove(0)
}

fn get_marked_yaml_sequence() -> MarkedYaml<'static> {
    let s = "
- foo
- bar
- baz";
    let mut docs = MarkedYaml::load_from_str(s).unwrap();
    docs.remove(0)
}

#[test]
fn yaml_index_str() {
    let doc = get_yaml_mapping();
    assert_eq!(doc["foo"], Yaml::Value(Scalar::Integer(1)));
    assert_eq!(doc["bar"], Yaml::Value(Scalar::Integer(2)));
    assert_eq!(doc["baz"], Yaml::Value(Scalar::Integer(3)));
}

#[test]
#[should_panic(expected = "Key 'oob' not found in YAML mapping")]
fn yaml_index_str_oob() {
    let doc = get_yaml_mapping();
    let _ = doc["oob"];
}

#[test]
fn yaml_index_str_mut() {
    let mut doc = get_yaml_mapping();
    doc["foo"] = Yaml::Value(Scalar::Integer(4));
    assert_eq!(doc["foo"], Yaml::Value(Scalar::Integer(4)));
}

#[test]
#[should_panic(expected = "Key 'oob' not found in YAML mapping")]
fn yaml_index_str_oob_mut() {
    let mut doc = get_yaml_mapping();
    doc["oob"] = Yaml::Value(Scalar::Integer(4));
}

#[test]
fn marked_yaml_index_str() {
    let doc = get_marked_yaml_mapping();
    assert_eq!(doc.data["foo"].data, YamlData::Value(Scalar::Integer(1)));
    assert_eq!(doc.data["bar"].data, YamlData::Value(Scalar::Integer(2)));
    assert_eq!(doc.data["baz"].data, YamlData::Value(Scalar::Integer(3)));
}

#[test]
#[should_panic(expected = "Key 'oob' not found in YamlData mapping")]
fn marked_yaml_index_str_oob() {
    let doc = get_marked_yaml_mapping();
    let _ = doc.data["oob"];
}

#[test]
fn marked_yaml_index_str_mut() {
    let mut doc = get_marked_yaml_mapping();
    doc.data["foo"] = YamlData::Value(Scalar::Integer(4)).into();
    assert_eq!(doc.data["foo"].data, YamlData::Value(Scalar::Integer(4)));
}

#[test]
#[should_panic(expected = "Key 'oob' not found in YamlData mapping")]
fn marked_yaml_index_str_oob_mut() {
    let mut doc = get_marked_yaml_mapping();
    doc.data["oob"].data = YamlData::Value(Scalar::Integer(4));
}

#[test]
fn yaml_index_integer() {
    let doc = get_yaml_sequence();
    assert_eq!(doc[0], Yaml::Value(Scalar::String("foo".into())));
    assert_eq!(doc[1], Yaml::Value(Scalar::String("bar".into())));
    assert_eq!(doc[2], Yaml::Value(Scalar::String("baz".into())));
}

#[test]
#[should_panic(expected = "Index 12 out of bounds in YAML sequence")]
fn yaml_index_integer_oob() {
    let doc = get_yaml_sequence();
    let _ = doc[12];
}

#[test]
fn yaml_index_integer_mut() {
    let mut doc = get_yaml_sequence();
    doc[0] = Yaml::Value(Scalar::Integer(4));
    assert_eq!(doc[0], Yaml::Value(Scalar::Integer(4)));
}

#[test]
#[should_panic(expected = "Index 12 out of bounds in YAML sequence")]
fn yaml_index_integer_oob_mut() {
    let mut doc = get_yaml_sequence();
    doc[12] = Yaml::Value(Scalar::Integer(4));
}

#[test]
fn marked_yaml_index_integer() {
    let doc = get_marked_yaml_sequence();
    assert_eq!(
        doc.data[0].data,
        YamlData::Value(Scalar::String("foo".into()))
    );
    assert_eq!(
        doc.data[1].data,
        YamlData::Value(Scalar::String("bar".into()))
    );
    assert_eq!(
        doc.data[2].data,
        YamlData::Value(Scalar::String("baz".into()))
    );
}

#[test]
#[should_panic(expected = "Index 12 out of bounds in YamlData sequence")]
fn marked_yaml_index_integer_oob() {
    let doc = get_marked_yaml_sequence();
    let _ = doc.data[12];
}

#[test]
fn marked_yaml_index_integer_mut() {
    let mut doc = get_marked_yaml_sequence();
    doc.data[0] = YamlData::Value(Scalar::Integer(4)).into();
    assert_eq!(doc.data[0].data, YamlData::Value(Scalar::Integer(4)));
}

#[test]
#[should_panic(expected = "Index 12 out of bounds in YamlData sequence")]
fn marked_yaml_index_integer_oob_mut() {
    let mut doc = get_marked_yaml_sequence();
    doc.data[12].data = YamlData::Value(Scalar::Integer(4));
}

#[test]
#[should_panic(expected = "Attempt to index YAML with 'oob' but it's not a mapping")]
fn yaml_index_str_wrong_variant() {
    let _ = Yaml::Value(Scalar::Integer(3))["oob"];
}

#[test]
#[should_panic(expected = "Attempt to index YAML with 12 but it's not a mapping nor a sequence")]
fn yaml_index_integer_wrong_variant() {
    let _ = Yaml::Value(Scalar::Integer(3))[12];
}

#[test]
#[should_panic(expected = "Attempt to index YamlData with 'oob' but it's not a mapping")]
fn marked_yaml_index_str_wrong_variant() {
    let node: MarkedYaml<'_> = YamlData::Value(Scalar::Integer(3)).into();
    let _ = node.data["oob"];
}

#[test]
#[should_panic(
    expected = "Attempt to index YamlData with 12 but it's not a mapping nor a sequence"
)]
fn marked_yaml_index_integer_wrong_variant() {
    let node: MarkedYaml<'_> = YamlData::Value(Scalar::Integer(3)).into();
    let _ = node.data[12];
}

#[test]
fn safely_indexing_into_available_structures() {
    let node = Yaml::load_from_str(
        r#"
person:
  name: "Jim Halpert"
  workplace:
    - name: "Dunder Mifflin"
      role: "Manager"
  tenure_years: 5
"#,
    )
    .unwrap()
    .first()
    .cloned()
    .unwrap();

    let name = node
        .get("person")
        .get("name")
        .and_then(|name| name.as_str())
        .map(ToString::to_string);

    assert!(name.is_some_and(|n| n == "Jim Halpert"));

    let role = node
        .get("person")
        .get("workplace")
        .get(0)
        .get("role".to_string()) //just for example...
        .and_then(|role| role.as_str())
        .map(ToString::to_string);

    assert!(role.is_some_and(|r| r == "Manager"));
}

#[test]
fn safely_indexing_mut_into_available_structures() {
    let mut node = Yaml::load_from_str(
        r#"
person:
  name: "Jim Halpert"
  workplace:
    - name: "Dunder Mifflin"
      role: "Manager"
  tenure_years: 5
"#,
    )
    .unwrap()
    .first()
    .cloned()
    .unwrap();

    *node.get_mut("person").get_mut("name").unwrap() = Yaml::value_from_str("Dwight Schrute");
    *node
        .get_mut("person")
        .get_mut("workplace")
        .get_mut(0)
        .get_mut("role")
        .unwrap() = Yaml::value_from_str("Assistant");

    let name = node
        .get("person")
        .get("name")
        .and_then(|name| name.as_str())
        .map(ToString::to_string);

    assert!(name.is_some_and(|n| n == "Dwight Schrute"));

    let role = node
        .get("person")
        .get("workplace")
        .get(0)
        .get("role".to_string()) //just for example...
        .and_then(|role| role.as_str())
        .map(ToString::to_string);

    assert!(role.is_some_and(|r| r == "Assistant"));
}

#[test]
fn yaml_safely_index_integer_mapping_keys() {
    let mut doc = Yaml::load_from_str(
        r#"
0: foo
1: bar
"2": baz
nested:
  0: inner
"#,
    )
    .unwrap()
    .remove(0);

    assert_eq!(doc[0], Yaml::Value(Scalar::String("foo".into())));
    assert_eq!(doc.get(0), Some(&Yaml::Value(Scalar::String("foo".into()))));
    assert_eq!(doc.get(1), Some(&Yaml::Value(Scalar::String("bar".into()))));
    assert_eq!(doc.get(2), None);
    assert_eq!(
        doc.get("2"),
        Some(&Yaml::Value(Scalar::String("baz".into())))
    );
    assert_eq!(doc.get(99), None);
    assert_eq!(doc.get(usize::MAX), None);
    assert_eq!(
        doc.get("nested").get(0),
        Some(&Yaml::Value(Scalar::String("inner".into())))
    );

    *doc.get_mut(0).unwrap() = Yaml::Value(Scalar::String("updated".into()));
    assert_eq!(doc[0], Yaml::Value(Scalar::String("updated".into())));
    assert_eq!(doc.get_mut(99), None);
    assert_eq!(doc.get_mut(usize::MAX), None);

    let mut scalar = Yaml::Value(Scalar::Integer(3));
    assert_eq!(scalar.get(0), None);
    assert_eq!(scalar.get_mut(0), None);
}

#[test]
fn yaml_owned_safely_index_integer_mapping_keys() {
    let mut doc = YamlOwned::load_from_str(
        r#"
0: foo
1: bar
"2": baz
"#,
    )
    .unwrap()
    .remove(0);

    assert_eq!(doc[0], YamlOwned::Value(ScalarOwned::String("foo".into())));
    assert_eq!(
        doc.get(0),
        Some(&YamlOwned::Value(ScalarOwned::String("foo".into())))
    );
    assert_eq!(doc.get(2), None);
    assert_eq!(
        doc.get("2"),
        Some(&YamlOwned::Value(ScalarOwned::String("baz".into())))
    );
    assert_eq!(doc.get(99), None);
    assert_eq!(doc.get(usize::MAX), None);

    *doc.get_mut(0).unwrap() = YamlOwned::Value(ScalarOwned::String("updated".into()));
    assert_eq!(
        doc[0],
        YamlOwned::Value(ScalarOwned::String("updated".into()))
    );
    assert_eq!(doc.get_mut(usize::MAX), None);
}

#[test]
fn marked_yaml_safely_index_integer_mapping_keys() {
    let mut doc = MarkedYaml::load_from_str(
        r#"
0: foo
1: bar
"2": baz
"#,
    )
    .unwrap()
    .remove(0);

    assert_eq!(
        doc.data[0].data,
        YamlData::Value(Scalar::String("foo".into()))
    );
    assert_eq!(
        doc.get(0).map(|n| &n.data),
        Some(&YamlData::Value(Scalar::String("foo".into())))
    );
    assert_eq!(
        doc.data.get(0).map(|n| &n.data),
        Some(&YamlData::Value(Scalar::String("foo".into())))
    );
    assert_eq!(doc.get(2), None);
    assert_eq!(doc.data.get(2), None);
    assert_eq!(
        doc.get("2").map(|n| &n.data),
        Some(&YamlData::Value(Scalar::String("baz".into())))
    );
    assert_eq!(doc.get(usize::MAX), None);
    assert_eq!(doc.data.get(usize::MAX), None);

    doc.get_mut(0).unwrap().data = YamlData::Value(Scalar::String("updated".into()));
    assert_eq!(
        doc.data[0].data,
        YamlData::Value(Scalar::String("updated".into()))
    );
    doc.data.get_mut(1).unwrap().data = YamlData::Value(Scalar::String("updated2".into()));
    assert_eq!(
        doc.get(1).map(|n| &n.data),
        Some(&YamlData::Value(Scalar::String("updated2".into())))
    );
    assert_eq!(doc.get_mut(usize::MAX), None);
}

#[test]
fn marked_yaml_owned_safely_index_integer_mapping_keys() {
    let mut doc = MarkedYamlOwned::load_from_str(
        r#"
0: foo
1: bar
"2": baz
"#,
    )
    .unwrap()
    .remove(0);

    assert_eq!(
        doc.data[0].data,
        YamlDataOwned::Value(ScalarOwned::String("foo".into()))
    );
    assert_eq!(
        doc.get(0).map(|n| &n.data),
        Some(&YamlDataOwned::Value(ScalarOwned::String("foo".into())))
    );
    assert_eq!(
        doc.data.get(0).map(|n| &n.data),
        Some(&YamlDataOwned::Value(ScalarOwned::String("foo".into())))
    );
    assert_eq!(doc.get(2), None);
    assert_eq!(doc.data.get(2), None);
    assert_eq!(doc.get(usize::MAX), None);

    doc.get_mut(0).unwrap().data = YamlDataOwned::Value(ScalarOwned::String("updated".into()));
    assert_eq!(
        doc.data[0].data,
        YamlDataOwned::Value(ScalarOwned::String("updated".into()))
    );
    doc.data.get_mut(1).unwrap().data =
        YamlDataOwned::Value(ScalarOwned::String("updated2".into()));
    assert_eq!(
        doc.get(1).map(|n| &n.data),
        Some(&YamlDataOwned::Value(ScalarOwned::String(
            "updated2".into()
        )))
    );
    assert_eq!(doc.get_mut(usize::MAX), None);
}
