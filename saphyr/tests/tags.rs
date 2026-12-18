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
