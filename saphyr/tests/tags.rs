use saphyr::{LoadableYamlNode, Yaml};

#[test]
fn f() {
    use saphyr::Tag;
    let parse = |s| Yaml::load_from_str(s).unwrap().into_iter().next().unwrap();

    let custom_tag = &Tag {
        handle: "!".into(),
        suffix: "custom".into(),
    };
    assert!(
        matches!(parse("!custom 3"), Yaml::Tagged(tag, node) if tag.as_ref() == custom_tag && node.is_integer())
    );
    assert!(
        matches!(parse("!custom 'foo'"), Yaml::Tagged(tag, node) if tag.as_ref() == custom_tag && node.is_string())
    );
    assert!(
        matches!(parse("!custom foo"), Yaml::Tagged(tag, node) if tag.as_ref() == custom_tag && node.is_string())
    );
    assert!(
        matches!(parse("!custom ~"), Yaml::Tagged(tag, node) if tag.as_ref() == custom_tag && node.is_null())
    );
    assert!(
        matches!(parse("!custom '3'"), Yaml::Tagged(tag, node) if tag.as_ref() == custom_tag && node.is_string())
    );
}

#[test]
fn on_scalar() {
    let s = "
- !degree 45
- foo
";
    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];

    assert!(doc.is_sequence());
    let items = doc.as_sequence().unwrap();

    let foo = &items[1];
    assert!(foo.as_str().is_some_and(|s| s == "foo"));

    let degrees = &items[0];
    let Yaml::Tagged(tag, degree) = degrees else {
        panic!("Not a Tagged")
    };
    let tag = tag.as_ref();
    assert!(tag.handle == "!");
    assert!(tag.suffix == "degree");
    assert!(degree.as_integer().is_some_and(|x| x == 45));
}

#[test]
fn on_collection() {
    let s = "
- !degrees [45, 30]
- foo
";
    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];

    assert!(doc.is_sequence());
    let items = doc.as_sequence().unwrap();

    let foo = &items[1];
    assert!(foo.as_str().is_some_and(|s| s == "foo"));

    let degrees = &items[0];
    let Yaml::Tagged(tag, degrees) = degrees else {
        panic!("Not a Tagged")
    };
    let tag = tag.as_ref();
    assert!(tag.handle == "!");
    assert!(tag.suffix == "degrees");

    let arr = degrees.as_sequence().unwrap();
    assert!(arr[0].as_integer().is_some_and(|x| x == 45));
    assert!(arr[1].as_integer().is_some_and(|x| x == 30));
}

#[test]
fn on_collection_and_item() {
    let s = "
- !degrees [45, !inner_tag 30, 'untagged_string']
- foo
";
    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];

    assert!(doc.is_sequence());
    let items = doc.as_sequence().unwrap();

    let foo = &items[1];
    assert!(foo.as_str().is_some_and(|s| s == "foo"));

    let collection = &items[0];
    let Yaml::Tagged(tag, degrees) = collection else {
        panic!("Not a Tagged")
    };
    let tag = tag.as_ref();
    assert!(tag.handle == "!");
    assert!(tag.suffix == "degrees");

    let arr = degrees.as_sequence().unwrap();
    assert!(arr[0].as_integer().is_some_and(|x| x == 45));
    assert!(arr[2].as_str().is_some_and(|s| s == "untagged_string"));

    let Yaml::Tagged(ref inner_tag, ref degree) = arr[1] else {
        panic!("Not a tagged")
    };
    assert!(inner_tag.handle == "!");
    assert!(inner_tag.suffix == "inner_tag");
    assert!(degree.as_integer().is_some_and(|x| x == 30));
}

#[test]
fn core_schema_collection_tag() {
    let s = "
- !!seq []
- !!str 12
- !!int 12
";
    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];

    assert!(doc.is_sequence());
    let items = doc.as_sequence().unwrap();
    assert!(items[0].as_sequence().is_some_and(Vec::is_empty));
    assert!(items[1].as_str().is_some_and(|s| s == "12"));
    assert!(items[2].as_integer().is_some_and(|i| i == 12));
}

#[test]
fn core_schema_int_tags() {
    let s = "
- !!int 0xFF
- !!int 0x0
- !!int 0o77
- !!int +42
- !!int -42
- !!int 0x-1
- !!int 0x+1
- !!int 0o-1
- !!int 0o8
- !!int -0x10
- !!int +-1
- !!int 0x
";
    let docs = Yaml::load_from_str(s).unwrap();
    let items = docs[0].as_sequence().unwrap();

    assert_eq!(items[0].as_integer(), Some(255));
    assert_eq!(items[1].as_integer(), Some(0));
    assert_eq!(items[2].as_integer(), Some(63));
    assert_eq!(items[3].as_integer(), Some(42));
    assert_eq!(items[4].as_integer(), Some(-42));
    for item in &items[5..] {
        assert!(item.is_badvalue(), "expected BadValue, got {item:?}");
    }
}

#[test]
fn core_schema_bool_tags() {
    let s = "
- !!bool true
- !!bool True
- !!bool TRUE
- !!bool false
- !!bool False
- !!bool FALSE
- !!bool yes
- !!bool tRuE
- !!bool 1
";
    let docs = Yaml::load_from_str(s).unwrap();
    let items = docs[0].as_sequence().unwrap();

    assert_eq!(items[0].as_bool(), Some(true));
    assert_eq!(items[1].as_bool(), Some(true));
    assert_eq!(items[2].as_bool(), Some(true));
    assert_eq!(items[3].as_bool(), Some(false));
    assert_eq!(items[4].as_bool(), Some(false));
    assert_eq!(items[5].as_bool(), Some(false));
    for item in &items[6..] {
        assert!(item.is_badvalue(), "expected BadValue, got {item:?}");
    }
}

#[test]
fn core_schema_null_tags() {
    let s = "
- !!null ~
- !!null null
- !!null Null
- !!null NULL
- !!null
- !!null nUlL
- !!null val
";
    let docs = Yaml::load_from_str(s).unwrap();
    let items = docs[0].as_sequence().unwrap();

    for item in &items[..5] {
        assert!(item.is_null(), "expected Null, got {item:?}");
    }
    for item in &items[5..] {
        assert!(item.is_badvalue(), "expected BadValue, got {item:?}");
    }

    let map_docs = Yaml::load_from_str("a: !!null\nb: !!null Null\n").unwrap();
    assert!(map_docs[0]["a"].is_null());
    assert!(map_docs[0]["b"].is_null());
}

fn assert_loadable_tagged_collections<'a, N: LoadableYamlNode<'a> + std::fmt::Debug>(
    label: &str,
    empty_seq: N,
    empty_map: N,
    scalar: N,
    item: N,
    key: N,
) {
    let inner_tag: std::borrow::Cow<'a, saphyr::Tag> = std::borrow::Cow::Owned(saphyr::Tag {
        handle: "!".into(),
        suffix: "inner".into(),
    });
    let outer_tag: std::borrow::Cow<'a, saphyr::Tag> = std::borrow::Cow::Owned(saphyr::Tag {
        handle: "!".into(),
        suffix: "outer".into(),
    });

    for (depth, mut seq, mut map, tagged_scalar) in [
        (
            "single-tagged",
            empty_seq.clone().into_tagged(inner_tag.clone()),
            empty_map.clone().into_tagged(inner_tag.clone()),
            scalar.clone().into_tagged(inner_tag.clone()),
        ),
        (
            "double-tagged",
            empty_seq
                .into_tagged(inner_tag.clone())
                .into_tagged(outer_tag.clone()),
            empty_map
                .into_tagged(inner_tag.clone())
                .into_tagged(outer_tag.clone()),
            scalar.into_tagged(inner_tag).into_tagged(outer_tag),
        ),
    ] {
        assert!(
            LoadableYamlNode::is_sequence(&seq),
            "{label} {depth} seq: expected is_sequence() == true"
        );
        assert!(
            !LoadableYamlNode::is_mapping(&seq),
            "{label} {depth} seq: expected is_mapping() == false"
        );
        seq.sequence_mut().push(item.clone());
        assert_eq!(seq.sequence_mut().len(), 1, "{label} {depth} seq mutation");

        assert!(
            LoadableYamlNode::is_mapping(&map),
            "{label} {depth} map: expected is_mapping() == true"
        );
        assert!(
            !LoadableYamlNode::is_sequence(&map),
            "{label} {depth} map: expected is_sequence() == false"
        );
        map.mapping_mut().insert(key.clone().into(), item.clone());
        assert_eq!(map.mapping_mut().len(), 1, "{label} {depth} map mutation");

        assert!(
            !LoadableYamlNode::is_sequence(&tagged_scalar),
            "{label} {depth} scalar: expected is_sequence() == false"
        );
        assert!(
            !LoadableYamlNode::is_mapping(&tagged_scalar),
            "{label} {depth} scalar: expected is_mapping() == false"
        );

        let mut seq_panic = tagged_scalar.clone();
        let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = seq_panic.sequence_mut();
        }))
        .expect_err("expected sequence_mut on tagged scalar to panic");
        let msg = err
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| err.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("");
        assert_eq!(
            msg, "Called sequence_mut on a non-array",
            "{label} {depth} sequence_mut panic message"
        );

        let mut map_panic = tagged_scalar;
        let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = map_panic.mapping_mut();
        }))
        .expect_err("expected mapping_mut on tagged scalar to panic");
        let msg = err
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| err.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("");
        assert_eq!(
            msg, "Called mapping_mut on a non-hash",
            "{label} {depth} mapping_mut panic message"
        );
    }
}

#[test]
fn loadable_node_tagged_collections() {
    use saphyr::{
        MarkedYaml, MarkedYamlOwned, Scalar, ScalarOwned, YamlData, YamlDataOwned, YamlOwned,
    };

    assert_loadable_tagged_collections(
        "Yaml",
        Yaml::Sequence(vec![]),
        Yaml::Mapping(Default::default()),
        Yaml::Value(Scalar::Integer(1)),
        Yaml::Value(Scalar::Integer(2)),
        Yaml::Value(Scalar::String("k".into())),
    );
    assert_loadable_tagged_collections(
        "YamlOwned",
        YamlOwned::Sequence(vec![]),
        YamlOwned::Mapping(Default::default()),
        YamlOwned::Value(ScalarOwned::Integer(1)),
        YamlOwned::Value(ScalarOwned::Integer(2)),
        YamlOwned::Value(ScalarOwned::String("k".into())),
    );
    assert_loadable_tagged_collections(
        "MarkedYaml",
        MarkedYaml::from(YamlData::Sequence(vec![])),
        MarkedYaml::from(YamlData::Mapping(Default::default())),
        MarkedYaml::from(YamlData::Value(Scalar::Integer(1))),
        MarkedYaml::from(YamlData::Value(Scalar::Integer(2))),
        MarkedYaml::from(YamlData::Value(Scalar::String("k".into()))),
    );
    assert_loadable_tagged_collections(
        "MarkedYamlOwned",
        MarkedYamlOwned::from(YamlDataOwned::Sequence(vec![])),
        MarkedYamlOwned::from(YamlDataOwned::Mapping(Default::default())),
        MarkedYamlOwned::from(YamlDataOwned::Value(ScalarOwned::Integer(1))),
        MarkedYamlOwned::from(YamlDataOwned::Value(ScalarOwned::Integer(2))),
        MarkedYamlOwned::from(YamlDataOwned::Value(ScalarOwned::String("k".into()))),
    );

    // Inherent methods must remain strict (do not unwrap Tagged).
    let tag: std::borrow::Cow<'_, saphyr::Tag> = std::borrow::Cow::Owned(saphyr::Tag {
        handle: "!".into(),
        suffix: "custom".into(),
    });
    assert!(
        !Yaml::Sequence(vec![])
            .into_tagged(tag.clone())
            .is_sequence()
    );
    assert!(
        !Yaml::Mapping(Default::default())
            .into_tagged(tag.clone())
            .is_mapping()
    );
    assert!(
        !YamlOwned::Sequence(vec![])
            .into_tagged(tag.clone())
            .is_sequence()
    );
    assert!(
        !YamlOwned::Mapping(Default::default())
            .into_tagged(tag.clone())
            .is_mapping()
    );
    assert!(
        !MarkedYaml::from(YamlData::Sequence(vec![]))
            .into_tagged(tag.clone())
            .data
            .is_sequence()
    );
    assert!(
        !MarkedYamlOwned::from(YamlDataOwned::Mapping(Default::default()))
            .into_tagged(tag)
            .data
            .is_mapping()
    );
}

#[test]
fn value_from_cow_and_metadata_tag_consistency() {
    use saphyr::{MarkedYaml, MarkedYamlOwned, Scalar, ScalarOwned, Tag, YamlData, YamlDataOwned};
    use saphyr_parser::{ScalarStyle, Span};
    use std::borrow::Cow;

    let custom: Cow<'_, Tag> = Cow::Owned(Tag {
        handle: "!".into(),
        suffix: "custom".into(),
    });
    let core_str: Cow<'_, Tag> = Cow::Owned(Tag {
        handle: "tag:yaml.org,2002:".into(),
        suffix: "str".into(),
    });
    let core_int: Cow<'_, Tag> = Cow::Owned(Tag {
        handle: "tag:yaml.org,2002:".into(),
        suffix: "int".into(),
    });

    // Non-Core-Schema tag preserves Tagged wrapper across all variants.
    for (input, style, expected_int, expected_str, expected_null) in [
        ("3", ScalarStyle::Plain, Some(3i64), None, false),
        ("3", ScalarStyle::SingleQuoted, None, Some("3"), false),
        ("~", ScalarStyle::Plain, None, None, true),
    ] {
        let y = Yaml::value_from_cow_and_metadata(input.into(), style, Some(&custom));
        let Yaml::Tagged(yt, yn) = y else {
            panic!("Yaml expected Tagged, got {y:?}");
        };
        assert_eq!(yt.as_ref(), custom.as_ref());
        assert_eq!(yn.as_integer(), expected_int);
        assert_eq!(yn.as_str(), expected_str);
        assert_eq!(yn.is_null(), expected_null);

        let yd: YamlData<'_, MarkedYaml<'_>> =
            YamlData::value_from_cow_and_metadata(input.into(), style, Some(&custom));
        let YamlData::Tagged(ydt, ydn) = yd else {
            panic!("YamlData expected Tagged, got {yd:?}");
        };
        assert_eq!(ydt.as_ref(), custom.as_ref());
        assert_eq!(ydn.data.as_integer(), expected_int);
        assert_eq!(ydn.data.as_str(), expected_str);
        assert_eq!(ydn.data.is_null(), expected_null);

        let my = MarkedYaml::value_from_cow_and_metadata(input.into(), style, Some(&custom));
        assert_eq!(my.span, Span::default());
        let YamlData::Tagged(myt, myn) = my.data else {
            panic!("MarkedYaml expected Tagged, got {:?}", my.data);
        };
        assert_eq!(myt.as_ref(), custom.as_ref());
        assert_eq!(myn.span, Span::default());
        assert_eq!(myn.data.as_integer(), expected_int);
        assert_eq!(myn.data.as_str(), expected_str);
        assert_eq!(myn.data.is_null(), expected_null);

        let myo = MarkedYamlOwned::value_from_cow_and_metadata(input.into(), style, Some(&custom));
        assert_eq!(myo.span, Span::default());
        let YamlDataOwned::Tagged(myot, myon) = myo.data else {
            panic!("MarkedYamlOwned expected Tagged, got {:?}", myo.data);
        };
        assert_eq!(&myot, custom.as_ref());
        assert_eq!(myon.span, Span::default());
        assert_eq!(myon.data.as_integer(), expected_int);
        assert_eq!(myon.data.as_str(), expected_str);
        assert_eq!(myon.data.is_null(), expected_null);
    }

    // Core Schema tags and untagged values return Value (or BadValue when unparseable).
    assert_eq!(
        MarkedYaml::value_from_cow_and_metadata("3".into(), ScalarStyle::Plain, Some(&core_str))
            .data,
        YamlData::Value(Scalar::String("3".into()))
    );
    assert_eq!(
        MarkedYamlOwned::value_from_cow_and_metadata(
            "3".into(),
            ScalarStyle::Plain,
            Some(&core_str)
        )
        .data,
        YamlDataOwned::Value(ScalarOwned::String("3".into()))
    );
    assert_eq!(
        MarkedYaml::value_from_cow_and_metadata("3".into(), ScalarStyle::Plain, Some(&core_int))
            .data,
        YamlData::Value(Scalar::Integer(3))
    );
    assert_eq!(
        MarkedYamlOwned::value_from_cow_and_metadata(
            "3".into(),
            ScalarStyle::Plain,
            Some(&core_int)
        )
        .data,
        YamlDataOwned::Value(ScalarOwned::Integer(3))
    );
    assert!(
        MarkedYaml::value_from_cow_and_metadata("foo".into(), ScalarStyle::Plain, Some(&core_int))
            .data
            .is_badvalue()
    );
    assert!(
        MarkedYamlOwned::value_from_cow_and_metadata(
            "foo".into(),
            ScalarStyle::Plain,
            Some(&core_int)
        )
        .data
        .is_badvalue()
    );
    assert_eq!(
        MarkedYaml::value_from_cow_and_metadata("3".into(), ScalarStyle::Plain, None).data,
        YamlData::Value(Scalar::Integer(3))
    );
    assert_eq!(
        MarkedYamlOwned::value_from_cow_and_metadata("3".into(), ScalarStyle::Plain, None).data,
        YamlDataOwned::Value(ScalarOwned::Integer(3))
    );

    // Matches load_from_str("!custom 3") output.
    let loaded_y = Yaml::load_from_str("!custom 3").unwrap().pop().unwrap();
    let loaded_my = MarkedYaml::load_from_str("!custom 3")
        .unwrap()
        .pop()
        .unwrap();
    let loaded_myo = MarkedYamlOwned::load_from_str("!custom 3")
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(
        loaded_y,
        Yaml::value_from_cow_and_metadata("3".into(), ScalarStyle::Plain, Some(&custom))
    );
    assert_eq!(
        loaded_my,
        MarkedYaml::value_from_cow_and_metadata("3".into(), ScalarStyle::Plain, Some(&custom))
    );
    assert_eq!(
        loaded_myo,
        MarkedYamlOwned::value_from_cow_and_metadata("3".into(), ScalarStyle::Plain, Some(&custom))
    );
}

#[test]
fn verbatim_core_schema_tag_resolves_like_shorthand() {
    for (verbatim, shorthand) in [
        ("!<tag:yaml.org,2002:str> 12", "!!str 12"),
        ("!<tag:yaml.org,2002:float> 1", "!!float 1"),
        ("!<tag:yaml.org,2002:int> abc", "!!int abc"),
        ("!<tag:yaml.org,2002:seq> [a]", "!!seq [a]"),
    ] {
        assert_eq!(
            Yaml::load_from_str(verbatim).unwrap(),
            Yaml::load_from_str(shorthand).unwrap(),
            "{verbatim}"
        );
    }
}
