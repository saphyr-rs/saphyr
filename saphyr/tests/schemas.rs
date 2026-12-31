use std::{borrow::Cow, cell::Cell, fmt::Debug};

use saphyr::{
    AnnotatedNode, AnnotatedNodeOwned, CoreSchema, FailsafeSchema, JsonSchema, LoadableYamlNode,
    MarkedYaml, MarkedYamlOwned, Scalar, ScalarResolution, ScalarStyle, Schema, Tag, Yaml,
    YamlLoader, YamlOwned,
};
use saphyr_parser::{BufferedInput, Parser};

fn load_yaml(input: &str, schema: impl Schema) -> Yaml<'_> {
    let mut docs = Yaml::load_from_str_with_schema(input, schema).unwrap();
    assert_eq!(docs.len(), 1);
    docs.remove(0)
}

fn yaml_sequence_strings(doc: &Yaml<'_>, expected: &[&str]) {
    let items = doc.as_sequence().expect("expected a sequence");
    assert_eq!(items.len(), expected.len());
    for (item, expected) in items.iter().zip(expected) {
        assert_eq!(
            item.as_str(),
            Some(*expected),
            "expected scalar string {expected:?}, got {item:?}"
        );
    }
}

fn lazy_load<'input, Node, S>(input: &'input str, schema: S) -> Vec<Node>
where
    Node: LoadableYamlNode<'input>,
    S: Schema,
{
    let mut loader = YamlLoader::<Node, S>::new(schema);
    loader.early_parse(false);
    let mut parser = Parser::new(BufferedInput::new(input.chars()));
    parser.load(&mut loader, true).expect("lazy load failed");
    loader.into_documents()
}

// ---------------------------------------------------------------------------
// Failsafe schema
// ---------------------------------------------------------------------------

#[test]
fn failsafe_plain_and_quoted_scalars_are_strings() {
    let input = "\
- true
- false
- null
- ~
- 42
- 3.14
- 0x10
- 0o10
- 1e3
-
- ''
- \"true\"
- '42'
- |
  multiline
- >
  folded
- !!str 123
- !!str 'true'
";
    let doc = load_yaml(input, FailsafeSchema);
    yaml_sequence_strings(
        &doc,
        &[
            "true",
            "false",
            "null",
            "~",
            "42",
            "3.14",
            "0x10",
            "0o10",
            "1e3",
            "",
            "",
            "true",
            "42",
            "multiline\n",
            "folded\n",
            "123",
            "true",
        ],
    );
}

#[test]
fn failsafe_rejects_non_failsafe_tags() {
    let input = "\
- !!int 42
- !!bool true
- !!null ~
- !!float 1.5
- !!int '42'
- !!str 42
- !!seq [true]
- !!map {a: 1}
";
    let doc = load_yaml(input, FailsafeSchema);
    let items = doc.as_sequence().unwrap();
    for item in &items[..5] {
        assert!(item.is_badvalue(), "expected BadValue, got {item:?}");
    }
    assert_eq!(items[5], Yaml::Value(Scalar::String("42".into())));

    let seq = items[6].as_sequence().unwrap();
    assert_eq!(seq[0].as_str(), Some("true"));

    let map = items[7].as_mapping().unwrap();
    assert_eq!(map.len(), 1);
    let value = items[7].as_mapping_get("a").unwrap();
    assert_eq!(value.as_str(), Some("1"));
}

#[test]
fn failsafe_custom_tags_and_collections() {
    let input = "\
- !custom 42
- !custom true
- !custom '42'
- !custom [true, null]
- !custom {a: 1}
";
    let doc = load_yaml(input, FailsafeSchema);
    let items = doc.as_sequence().unwrap();

    for (index, expected_inner) in ["42", "true"].into_iter().enumerate() {
        let Yaml::Tagged(tag, node) = &items[index] else {
            panic!("expected Tagged, got {:?}", items[index]);
        };
        assert_eq!(tag.handle, "!");
        assert_eq!(tag.suffix, "custom");
        assert_eq!(node.as_str(), Some(expected_inner));
    }

    let Yaml::Tagged(tag, node) = &items[2] else {
        panic!("expected Tagged");
    };
    assert_eq!(tag.suffix, "custom");
    assert_eq!(node.as_str(), Some("42"));

    let Yaml::Tagged(tag, node) = &items[3] else {
        panic!("expected Tagged sequence");
    };
    assert_eq!(tag.suffix, "custom");
    let seq = node.as_sequence().unwrap();
    assert_eq!(seq[0].as_str(), Some("true"));
    assert_eq!(seq[1].as_str(), Some("null"));

    let Yaml::Tagged(tag, node) = &items[4] else {
        panic!("expected Tagged mapping");
    };
    assert_eq!(tag.suffix, "custom");
    let mapping = node.as_mapping().unwrap();
    assert_eq!(mapping.len(), 1);
    assert_eq!(node.as_mapping_get("a").unwrap().as_str(), Some("1"));
}

#[test]
fn failsafe_anchors_and_aliases() {
    let input = "\
- &a true
- *a
- &b [null, 42]
- *b
- &c !custom foo
- *c
";
    let doc = load_yaml(input, FailsafeSchema);
    let items = doc.as_sequence().unwrap();
    assert_eq!(items[0].as_str(), Some("true"));
    assert_eq!(items[1].as_str(), Some("true"));

    let seq = items[2].as_sequence().unwrap();
    assert_eq!(seq[0].as_str(), Some("null"));
    assert_eq!(seq[1].as_str(), Some("42"));
    let aliased_seq = items[3].as_sequence().unwrap();
    assert_eq!(aliased_seq[0].as_str(), Some("null"));
    assert_eq!(aliased_seq[1].as_str(), Some("42"));

    for node in [&items[4], &items[5]] {
        let Yaml::Tagged(tag, inner) = node else {
            panic!("expected Tagged alias, got {node:?}");
        };
        assert_eq!(tag.suffix, "custom");
        assert_eq!(inner.as_str(), Some("foo"));
    }
}

#[test]
fn failsafe_all_node_types_and_loader_entry_points() {
    let input = "[true, null, 42, 'x']";

    macro_rules! check_strings {
        ($load:expr) => {{
            let docs = $load;
            assert_eq!(docs.len(), 1);
            let node = &docs[0];
            let seq = node.data.as_sequence().unwrap();
            assert_eq!(seq.len(), 4);
            assert_eq!(seq[0].data.as_str(), Some("true"));
            assert_eq!(seq[1].data.as_str(), Some("null"));
            assert_eq!(seq[2].data.as_str(), Some("42"));
            assert_eq!(seq[3].data.as_str(), Some("x"));
        }};
    }

    let yaml = Yaml::load_from_str_with_schema(input, FailsafeSchema).unwrap();
    yaml_sequence_strings(&yaml[0], &["true", "null", "42", "x"]);

    let owned = YamlOwned::load_from_str_with_schema(input, FailsafeSchema).unwrap();
    let seq = owned[0].as_sequence().unwrap();
    assert_eq!(seq[0].as_str(), Some("true"));
    assert_eq!(seq[1].as_str(), Some("null"));
    assert_eq!(seq[2].as_str(), Some("42"));
    assert_eq!(seq[3].as_str(), Some("x"));

    check_strings!(MarkedYaml::load_from_str_with_schema(input, FailsafeSchema).unwrap());
    check_strings!(MarkedYamlOwned::load_from_str_with_schema(input, FailsafeSchema).unwrap());

    let iter_docs = Yaml::load_from_iter_with_schema(input.chars(), FailsafeSchema).unwrap();
    yaml_sequence_strings(&iter_docs[0], &["true", "null", "42", "x"]);

    let mut parser = Parser::new(BufferedInput::new(input.chars()));
    let parser_docs = Yaml::load_from_parser_with_schema(&mut parser, FailsafeSchema).unwrap();
    yaml_sequence_strings(&parser_docs[0], &["true", "null", "42", "x"]);

    let rich_input = "[true, null, 42, 'x']";
    let mut parser = Parser::new(BufferedInput::new(rich_input.chars()));
    let rich = MarkedYamlOwned::load_from_parser_with_schema(&mut parser, FailsafeSchema).unwrap();
    assert_eq!(
        rich[0].data.as_sequence().unwrap()[0].data.as_str(),
        Some("true")
    );
}

#[test]
fn failsafe_direct_scalar_resolution() {
    assert_eq!(
        Scalar::parse_from_cow_and_metadata_with_schema(
            "true".into(),
            ScalarStyle::Plain,
            None,
            FailsafeSchema,
        ),
        Some(Scalar::String("true".into()))
    );
    let int_tag = Cow::Owned(Tag {
        handle: "tag:yaml.org,2002:".into(),
        suffix: "int".into(),
    });
    assert_eq!(
        Scalar::parse_from_cow_and_metadata_with_schema(
            "42".into(),
            ScalarStyle::Plain,
            Some(&int_tag),
            FailsafeSchema,
        ),
        None
    );
    assert_eq!(
        Scalar::parse_from_cow_and_metadata_with_schema(
            "42".into(),
            ScalarStyle::SingleQuoted,
            Some(&int_tag),
            FailsafeSchema,
        ),
        None
    );
}

// ---------------------------------------------------------------------------
// JSON schema
// ---------------------------------------------------------------------------

#[test]
fn json_plain_scalars_follow_json_rules() {
    let input = "\
- null
- true
- false
- 0
- 42
- -42
- 9223372036854775807
- -9223372036854775808
- 0.0
- -0.0
- 3.5
- 1e3
- 1E+3
- 1e-3
- 1.
- -0
";
    let doc = load_yaml(input, JsonSchema);
    let items = doc.as_sequence().unwrap();
    assert_eq!(items[0], Yaml::Value(Scalar::Null));
    assert_eq!(items[1], Yaml::Value(Scalar::Boolean(true)));
    assert_eq!(items[2], Yaml::Value(Scalar::Boolean(false)));
    assert_eq!(items[3], Yaml::Value(Scalar::Integer(0)));
    assert_eq!(items[4], Yaml::Value(Scalar::Integer(42)));
    assert_eq!(items[5], Yaml::Value(Scalar::Integer(-42)));
    assert_eq!(items[6], Yaml::Value(Scalar::Integer(i64::MAX)));
    assert_eq!(items[7], Yaml::Value(Scalar::Integer(i64::MIN)));
    assert_eq!(items[8].as_floating_point(), Some(0.0));
    assert_eq!(items[9].as_floating_point(), Some(0.0));
    assert!(items[9].as_floating_point().unwrap().is_sign_negative());
    assert_eq!(items[10].as_floating_point(), Some(3.5));
    assert_eq!(items[11].as_floating_point(), Some(1000.0));
    assert_eq!(items[12].as_floating_point(), Some(1000.0));
    assert_eq!(items[13].as_floating_point(), Some(0.001));
    assert_eq!(items[14].as_floating_point(), Some(1.0));
    assert_eq!(items[15].as_floating_point(), Some(0.0));
    assert!(items[15].as_floating_point().unwrap().is_sign_negative());
}

#[test]
fn json_rejects_core_schema_and_non_json_scalars() {
    let input = "\
- ~
- Null
- NULL
- True
- TRUE
- False
- FALSE
- +1
- 0x10
- 0o10
- 01
- -01
- .inf
- -.inf
- +.inf
- .INF
- .nan
- .NaN
- .NAN
- .5
- +1.0
- 01.0
- 1_000
- 1e
- 1.2.3
- hello
- yes
- on
";
    let doc = load_yaml(input, JsonSchema);
    let items = doc.as_sequence().unwrap();
    for (index, item) in items.iter().enumerate() {
        assert!(
            item.is_badvalue(),
            "expected BadValue for item {index} ({:?}), got {item:?}",
            items[index]
        );
    }

    let mapping = load_yaml("\"key\":", JsonSchema);
    assert!(mapping.as_mapping_get("key").unwrap().is_badvalue());
}

#[test]
fn json_quoted_and_non_plain_scalars_are_strings() {
    let input = "\
- 'null'
- \"true\"
- '123'
- '1.5'
- ''
- |
  null
- >
  true
";
    let doc = load_yaml(input, JsonSchema);
    yaml_sequence_strings(
        &doc,
        &["null", "true", "123", "1.5", "", "null\n", "true\n"],
    );
}

#[test]
fn json_explicit_tags_follow_json_rules() {
    let input = "\
- !!null null
- !!bool true
- !!bool false
- !!int 0
- !!int -42
- !!float 0
- !!float -0
- !!float 1.5
- !!float 1e3
- !!str null
- !!str 123
- !!str true
- !!str ''
";
    let doc = load_yaml(input, JsonSchema);
    let items = doc.as_sequence().unwrap();
    assert_eq!(items[0], Yaml::Value(Scalar::Null));
    assert_eq!(items[1], Yaml::Value(Scalar::Boolean(true)));
    assert_eq!(items[2], Yaml::Value(Scalar::Boolean(false)));
    assert_eq!(items[3], Yaml::Value(Scalar::Integer(0)));
    assert_eq!(items[4], Yaml::Value(Scalar::Integer(-42)));
    assert_eq!(items[5].as_floating_point(), Some(0.0));
    assert_eq!(items[6].as_floating_point(), Some(0.0));
    assert!(items[6].as_floating_point().unwrap().is_sign_negative());
    assert_eq!(items[7].as_floating_point(), Some(1.5));
    assert_eq!(items[8].as_floating_point(), Some(1000.0));
    assert_eq!(items[9], Yaml::Value(Scalar::String("null".into())));
    assert_eq!(items[10], Yaml::Value(Scalar::String("123".into())));
    assert_eq!(items[11], Yaml::Value(Scalar::String("true".into())));
    assert_eq!(items[12], Yaml::Value(Scalar::String("".into())));

    let rejected = "\
- !!null ~
- !!null Null
- !!null NULL
- !!null ''
- !!bool True
- !!bool TRUE
- !!bool 1
- !!int +1
- !!int 0x10
- !!int 0o10
- !!int 01
- !!int -0
- !!int 1_000
- !!int '0x10'
- !!float .inf
- !!float -.inf
- !!float .nan
- !!float .5
- !!float +1
- !!float 01
";
    let doc = load_yaml(rejected, JsonSchema);
    let items = doc.as_sequence().unwrap();
    for (index, item) in items.iter().enumerate() {
        assert!(
            item.is_badvalue(),
            "expected BadValue for explicit-tag item {index}, got {item:?}"
        );
    }
}

#[test]
fn json_custom_tags_and_collections() {
    let input = "\
- !custom 'hello'
- !custom hello
- !!seq [null, true]
- !!map {\"a\": 1}
";
    let doc = load_yaml(input, JsonSchema);
    let items = doc.as_sequence().unwrap();

    let Yaml::Tagged(tag, node) = &items[0] else {
        panic!("expected Tagged");
    };
    assert_eq!(tag.suffix, "custom");
    assert_eq!(node.as_str(), Some("hello"));
    assert!(items[1].is_badvalue());

    let seq = items[2].as_sequence().unwrap();
    assert_eq!(seq[0], Yaml::Value(Scalar::Null));
    assert_eq!(seq[1], Yaml::Value(Scalar::Boolean(true)));
    let map = items[3].as_mapping().unwrap();
    assert_eq!(map.len(), 1);
    assert_eq!(items[3].as_mapping_get("a").unwrap().as_integer(), Some(1));
}

#[test]
#[allow(clippy::needless_borrows_for_generic_args)]
fn json_all_node_types() {
    let input = "[null, true, 42, 1.5, '42', ~]";
    let expected_bad = 5;

    let yaml = Yaml::load_from_str_with_schema(input, JsonSchema).unwrap();
    let seq = yaml[0].as_sequence().unwrap();
    assert_eq!(seq[0], Yaml::Value(Scalar::Null));
    assert_eq!(seq[1], Yaml::Value(Scalar::Boolean(true)));
    assert_eq!(seq[2], Yaml::Value(Scalar::Integer(42)));
    assert_eq!(seq[3].as_floating_point(), Some(1.5));
    assert_eq!(seq[4].as_str(), Some("42"));
    assert!(seq[expected_bad].is_badvalue());

    let owned = YamlOwned::load_from_str_with_schema(input, JsonSchema).unwrap();
    let seq = owned[0].as_sequence().unwrap();
    assert!(seq[0].is_null());
    assert_eq!(seq[1].as_bool(), Some(true));
    assert_eq!(seq[2].as_integer(), Some(42));
    assert_eq!(seq[3].as_floating_point(), Some(1.5));
    assert_eq!(seq[4].as_str(), Some("42"));
    assert!(seq[5].is_badvalue());

    let marked = MarkedYaml::load_from_str_with_schema(input, JsonSchema).unwrap();
    let seq = marked[0].data.as_sequence().unwrap();
    assert!(seq[0].data.is_null());
    assert_eq!(seq[1].data.as_bool(), Some(true));
    assert_eq!(seq[2].data.as_integer(), Some(42));
    assert_eq!(seq[3].data.as_floating_point(), Some(1.5));
    assert_eq!(seq[4].data.as_str(), Some("42"));
    assert!(seq[5].data.is_badvalue());

    let marked_owned = MarkedYamlOwned::load_from_str_with_schema(input, JsonSchema).unwrap();
    let seq = marked_owned[0].data.as_sequence().unwrap();
    assert!(seq[0].data.is_null());
    assert_eq!(seq[1].data.as_bool(), Some(true));
    assert_eq!(seq[2].data.as_integer(), Some(42));
    assert_eq!(seq[3].data.as_floating_point(), Some(1.5));
    assert_eq!(seq[4].data.as_str(), Some("42"));
    assert!(seq[5].data.is_badvalue());

    // Passing the schema by reference is supported as well.
    let by_ref = Yaml::load_from_str_with_schema(input, &JsonSchema).unwrap();
    assert_eq!(by_ref, yaml);

    let mut parser = Parser::new(BufferedInput::new(input.chars()));
    let from_parser = YamlOwned::load_from_parser_with_schema(&mut parser, &JsonSchema).unwrap();
    assert_eq!(from_parser, owned);
}

// ---------------------------------------------------------------------------
// Core schema
// ---------------------------------------------------------------------------

#[test]
fn core_schema_matches_default_loading() {
    let inputs = [
        "null",
        "~",
        "Null",
        "NULL",
        "",
        "true",
        "True",
        "TRUE",
        "false",
        "False",
        "FALSE",
        "yes",
        "no",
        "on",
        "off",
        "0",
        "01",
        "-0",
        "+1",
        "-1",
        "0x10",
        "0o10",
        "0b10",
        "1_000",
        "3.14",
        ".5",
        "1.",
        ".inf",
        "-.inf",
        "+.inf",
        ".nan",
        "hello",
        "'true'",
        "\"42\"",
        "!!str 42",
        "!!int 42",
        "!!int 0x10",
        "!!int 0x-1",
        "!!bool TRUE",
        "!!bool yes",
        "!!null ~",
        "!!null nope",
        "!!float .inf",
        "!!float nope",
        "!custom 42",
        "!custom ~",
        "!custom '42'",
        "[true, null, 0x10, .inf, !custom 3]",
        "{a: 1, b: [!custom '3', 2.5]}",
    ];

    for input in inputs {
        assert_eq!(
            Yaml::load_from_str_with_schema(input, CoreSchema).unwrap(),
            Yaml::load_from_str(input).unwrap(),
            "Yaml mismatch for {input:?}"
        );
        assert_eq!(
            YamlOwned::load_from_str_with_schema(input, CoreSchema).unwrap(),
            YamlOwned::load_from_str(input).unwrap(),
            "YamlOwned mismatch for {input:?}"
        );
        assert_eq!(
            MarkedYaml::load_from_str_with_schema(input, CoreSchema).unwrap(),
            MarkedYaml::load_from_str(input).unwrap(),
            "MarkedYaml mismatch for {input:?}"
        );
        assert_eq!(
            MarkedYamlOwned::load_from_str_with_schema(input, CoreSchema).unwrap(),
            MarkedYamlOwned::load_from_str(input).unwrap(),
            "MarkedYamlOwned mismatch for {input:?}"
        );
    }
}

#[test]
fn core_schema_matches_scalar_parse_helpers() {
    let inputs = [
        "true", "True", "TRUE", "false", "False", "FALSE", "~", "null", "Null", "NULL", "0", "01",
        "-0", "+1", "0x10", "0o10", "0x-1", ".inf", "-.inf", ".nan", "3.14", ".5", "hello", "",
    ];
    let int_tag = Tag {
        handle: "tag:yaml.org,2002:".into(),
        suffix: "int".into(),
    };
    for input in inputs {
        for tag in [None, Some(&int_tag)] {
            let cow_tag = tag.map(Cow::Borrowed);
            assert_eq!(
                Scalar::parse_from_cow_and_metadata_with_schema(
                    input.into(),
                    ScalarStyle::Plain,
                    cow_tag.as_ref(),
                    CoreSchema,
                ),
                Scalar::parse_from_cow_and_metadata(
                    input.into(),
                    ScalarStyle::Plain,
                    cow_tag.as_ref(),
                ),
                "mismatch for {input:?} with tag {tag:?}"
            );
        }
    }

    let custom = Tag {
        handle: "!".into(),
        suffix: "custom".into(),
    };
    let cow_tag = Cow::Borrowed(&custom);
    assert_eq!(
        Scalar::parse_from_cow_and_metadata_with_schema(
            "12".into(),
            ScalarStyle::Plain,
            Some(&cow_tag),
            CoreSchema,
        ),
        Some(Scalar::Integer(12))
    );
    assert_eq!(
        Scalar::parse_from_cow_and_metadata_with_schema(
            "".into(),
            ScalarStyle::Plain,
            Some(&cow_tag),
            CoreSchema,
        ),
        Some(Scalar::Null)
    );
}

// ---------------------------------------------------------------------------
// Custom schemas
// ---------------------------------------------------------------------------

struct YesNoSchema {
    calls: Cell<usize>,
    allow_maybe: bool,
}

impl YesNoSchema {
    fn new(allow_maybe: bool) -> Self {
        Self {
            calls: Cell::new(0),
            allow_maybe,
        }
    }
}

impl Schema for YesNoSchema {
    fn resolve_scalar<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> Option<Scalar<'input>> {
        self.calls.set(self.calls.get() + 1);
        if style != ScalarStyle::Plain {
            return Some(Scalar::String(value));
        }
        match value.as_ref() {
            "yes" => Some(Scalar::Boolean(true)),
            "no" => Some(Scalar::Boolean(false)),
            "maybe" if self.allow_maybe => Some(Scalar::Null),
            _ => CoreSchema.resolve_scalar(value, style, tag),
        }
    }
}

#[test]
fn custom_stateful_schema_parses_yes_no() {
    let schema = YesNoSchema::new(true);
    let input = "[yes, no, maybe, 42, 'yes', !custom yes]";
    let doc = load_yaml(input, &schema);
    let items = doc.as_sequence().unwrap();
    assert_eq!(items[0], Yaml::Value(Scalar::Boolean(true)));
    assert_eq!(items[1], Yaml::Value(Scalar::Boolean(false)));
    assert_eq!(items[2], Yaml::Value(Scalar::Null));
    assert_eq!(items[3], Yaml::Value(Scalar::Integer(42)));
    assert_eq!(items[4], Yaml::Value(Scalar::String("yes".into())));
    let Yaml::Tagged(tag, inner) = &items[5] else {
        panic!("expected Tagged");
    };
    assert_eq!(tag.suffix, "custom");
    assert_eq!(inner.as_ref(), &Yaml::Value(Scalar::Boolean(true)));
    assert_eq!(schema.calls.get(), 6);

    let strict = YesNoSchema::new(false);
    let doc = load_yaml("- maybe\n", &strict);
    assert_eq!(
        doc.as_sequence().unwrap()[0],
        Yaml::Value(Scalar::String("maybe".into()))
    );
    assert_eq!(strict.calls.get(), 1);
}

struct WrapperSchema {
    inner: JsonSchema,
    extra_null: &'static str,
}

impl Schema for WrapperSchema {
    fn resolve_scalar<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> Option<Scalar<'input>> {
        if tag.is_none() && style == ScalarStyle::Plain && value == self.extra_null {
            return Some(Scalar::Null);
        }
        self.inner.resolve_scalar(value, style, tag)
    }

    fn handles_tag(&self, tag: &Tag) -> bool {
        self.inner.handles_tag(tag)
    }
}

#[test]
fn custom_schema_can_wrap_and_delegate_to_builtin() {
    let schema = WrapperSchema {
        inner: JsonSchema,
        extra_null: "nil",
    };
    let doc = load_yaml("[nil, null, true, ~, hello]", schema);
    let items = doc.as_sequence().unwrap();
    assert_eq!(items[0], Yaml::Value(Scalar::Null));
    assert_eq!(items[1], Yaml::Value(Scalar::Null));
    assert_eq!(items[2], Yaml::Value(Scalar::Boolean(true)));
    assert!(items[3].is_badvalue());
    assert!(items[4].is_badvalue());
}

struct TagHandlingSchema;

impl Schema for TagHandlingSchema {
    fn resolve_scalar<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> Option<Scalar<'input>> {
        if let Some(tag) = tag {
            if tag.handle == "!" && tag.suffix == "upper" {
                let upper = value.to_ascii_uppercase();
                return Some(Scalar::String(upper.into()));
            }
        }
        CoreSchema.resolve_scalar(value, style, tag)
    }

    fn handles_tag(&self, tag: &Tag) -> bool {
        CoreSchema.handles_tag(tag) || (tag.handle == "!" && tag.suffix == "upper")
    }
}

#[test]
fn custom_schema_can_handle_custom_tags() {
    let input = "[!upper foo, !other 42, !!int 7]";
    let doc = load_yaml(input, TagHandlingSchema);
    let items = doc.as_sequence().unwrap();

    assert_eq!(items[0], Yaml::Value(Scalar::String("FOO".into())));
    let Yaml::Tagged(tag, inner) = &items[1] else {
        panic!("expected Tagged");
    };
    assert_eq!(tag.suffix, "other");
    assert_eq!(inner.as_ref(), &Yaml::Value(Scalar::Integer(42)));
    assert_eq!(items[2], Yaml::Value(Scalar::Integer(7)));
}

struct TagPreservingSchema;

impl Schema for TagPreservingSchema {
    fn resolve_scalar<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> Option<Scalar<'input>> {
        CoreSchema.resolve_scalar(value, style, tag)
    }

    fn resolve_scalar_with_tag<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> ScalarResolution<'input> {
        if let Some(tag) = tag {
            if tag.handle == "!" && tag.suffix == "double" {
                return match CoreSchema.resolve_scalar(value, style, None) {
                    Some(Scalar::Integer(integer)) => {
                        ScalarResolution::Tagged(Scalar::Integer(integer * 2))
                    }
                    Some(scalar) => ScalarResolution::Tagged(scalar),
                    None => ScalarResolution::Unresolved,
                };
            }
        }
        CoreSchema.resolve_scalar_with_tag(value, style, tag)
    }
}

#[test]
fn custom_schema_can_customize_tag_preservation() {
    let input = "[!double 21, !other 3, 5]";
    let doc = load_yaml(input, TagPreservingSchema);
    let items = doc.as_sequence().unwrap();

    let Yaml::Tagged(tag, inner) = &items[0] else {
        panic!("expected Tagged");
    };
    assert_eq!(tag.suffix, "double");
    assert_eq!(inner.as_ref(), &Yaml::Value(Scalar::Integer(42)));

    let Yaml::Tagged(tag, inner) = &items[1] else {
        panic!("expected Tagged");
    };
    assert_eq!(tag.suffix, "other");
    assert_eq!(inner.as_ref(), &Yaml::Value(Scalar::Integer(3)));
    assert_eq!(items[2], Yaml::Value(Scalar::Integer(5)));
}

// ---------------------------------------------------------------------------
// Representation mode (early_parse(false))
// ---------------------------------------------------------------------------

#[test]
fn early_parse_false_with_json_schema() {
    let input = "[null, true, 42, 1.5, 'true', !custom \"hi\"]";
    let expected = Yaml::load_from_str_with_schema(input, JsonSchema).unwrap();

    let mut docs = lazy_load::<Yaml, JsonSchema>(input, JsonSchema);
    assert_eq!(docs.len(), 1);
    let items = docs[0].as_sequence().unwrap();
    assert!(items.iter().all(Yaml::is_representation));
    assert_eq!(
        items[5].get_tag().unwrap(),
        &Tag {
            handle: "!".into(),
            suffix: "custom".into(),
        }
    );

    assert!(docs[0].parse_representation_recursive_with_schema(JsonSchema));
    assert_eq!(docs, expected);
}

#[test]
fn early_parse_false_with_unresolved_json_scalar() {
    let mut docs = lazy_load::<Yaml, JsonSchema>("[null, ~, true]", JsonSchema);
    assert!(!docs[0].parse_representation_recursive_with_schema(JsonSchema));
    let items = docs[0].as_sequence().unwrap();
    assert_eq!(items[0], Yaml::Value(Scalar::Null));
    assert!(items[1].is_badvalue());
    assert_eq!(items[2], Yaml::Value(Scalar::Boolean(true)));
}

#[test]
fn early_parse_false_with_schema_all_node_types() {
    let input = "[null, true, 42, 1.5, 'true', !custom \"hi\"]";
    let expected_yaml = Yaml::load_from_str_with_schema(input, JsonSchema).unwrap();
    let expected_owned = YamlOwned::load_from_str_with_schema(input, JsonSchema).unwrap();
    let expected_marked = MarkedYaml::load_from_str_with_schema(input, JsonSchema).unwrap();
    let expected_marked_owned =
        MarkedYamlOwned::load_from_str_with_schema(input, JsonSchema).unwrap();

    let mut yaml = lazy_load::<Yaml, JsonSchema>(input, JsonSchema);
    assert!(yaml[0].parse_representation_recursive_with_schema(JsonSchema));
    assert_eq!(yaml, expected_yaml);

    let mut owned = lazy_load::<YamlOwned, JsonSchema>(input, JsonSchema);
    assert!(owned[0].parse_representation_recursive_with_schema(JsonSchema));
    assert_eq!(owned, expected_owned);

    let mut marked = lazy_load::<MarkedYaml, JsonSchema>(input, JsonSchema);
    assert!(marked[0].parse_representation_recursive_with_schema(JsonSchema));
    assert_eq!(marked, expected_marked);

    let mut marked_owned = lazy_load::<MarkedYamlOwned, JsonSchema>(input, JsonSchema);
    assert!(marked_owned[0].parse_representation_recursive_with_schema(JsonSchema));
    assert_eq!(marked_owned, expected_marked_owned);
}

#[test]
fn early_parse_false_does_not_resolve_scalars_until_parsed() {
    let schema = YesNoSchema::new(true);
    let mut docs = lazy_load::<Yaml, &YesNoSchema>("[yes, no, 42]", &schema);
    assert_eq!(schema.calls.get(), 0);
    assert!(docs[0].parse_representation_recursive_with_schema(&schema));
    assert_eq!(schema.calls.get(), 3);
    let items = docs[0].as_sequence().unwrap();
    assert_eq!(items[0], Yaml::Value(Scalar::Boolean(true)));
    assert_eq!(items[1], Yaml::Value(Scalar::Boolean(false)));
    assert_eq!(items[2], Yaml::Value(Scalar::Integer(42)));
}

#[test]
fn loader_generic_schema_and_defaults() {
    let explicit: YamlLoader<'_, Yaml, JsonSchema> = YamlLoader::new(JsonSchema);
    assert_eq!(explicit.schema(), &JsonSchema);

    let mut loader = YamlLoader::<Yaml, JsonSchema>::with_schema(JsonSchema);
    let mut parser = Parser::new(BufferedInput::new("~".chars()));
    parser.load(&mut loader, true).unwrap();
    let docs = loader.into_documents();
    assert_eq!(docs, vec![Yaml::BadValue]);

    let mut loader: YamlLoader<'_, Yaml, JsonSchema> = YamlLoader::with_schema(JsonSchema);
    let mut parser = Parser::new(BufferedInput::new("null".chars()));
    parser.load(&mut loader, true).unwrap();
    assert_eq!(loader.into_documents(), vec![Yaml::Value(Scalar::Null)]);

    let mut loader = YamlLoader::<Yaml, JsonSchema>::new(JsonSchema);
    let mut parser = Parser::new(BufferedInput::new("true".chars()));
    parser.load(&mut loader, true).unwrap();
    assert_eq!(
        loader.into_documents(),
        vec![Yaml::Value(Scalar::Boolean(true))]
    );

    let default_core = YamlLoader::<Yaml>::default();
    assert_eq!(default_core.schema(), &CoreSchema);

    let mut loader = YamlLoader::<Yaml, JsonSchema>::default();
    let mut parser = Parser::new(BufferedInput::new("null".chars()));
    parser.load(&mut loader, true).unwrap();
    assert_eq!(loader.into_documents(), vec![Yaml::Value(Scalar::Null)]);

    let mut loader = YamlLoader::<Yaml, JsonSchema>::default();
    loader.set_schema(JsonSchema);
    assert_eq!(loader.schema(), &JsonSchema);
    let _ = loader.schema_mut();
}

fn _assert_debug<T: Debug>() {}

#[test]
#[allow(clippy::default_constructed_unit_structs)]
fn schema_types_are_constructible_and_debug() {
    _assert_debug::<CoreSchema>();
    _assert_debug::<JsonSchema>();
    _assert_debug::<FailsafeSchema>();
    _assert_debug::<ScalarResolution<'static>>();
    assert_eq!(CoreSchema::new(), CoreSchema);
    assert_eq!(JsonSchema::new(), JsonSchema);
    assert_eq!(FailsafeSchema::new(), FailsafeSchema);
    assert_eq!(CoreSchema::default(), CoreSchema);

    // The trait methods are usable directly on concrete schema values.
    assert_eq!(
        CoreSchema.resolve_scalar("42".into(), ScalarStyle::Plain, None),
        Some(Scalar::Integer(42))
    );
    assert!(Schema::handles_tag(
        &JsonSchema,
        &Tag {
            handle: "tag:yaml.org,2002:".into(),
            suffix: "int".into(),
        }
    ));
}

#[test]
fn annotated_nodes_keep_spans_in_schema_mode() {
    let marked = MarkedYaml::load_from_str_with_schema("\"key\": null\n", JsonSchema).unwrap();
    let value = marked[0].data.as_mapping_get("key").unwrap();
    assert!(value.data.is_null());
    assert_ne!(value.span, saphyr_parser::Span::default());

    let marked_owned =
        MarkedYamlOwned::load_from_str_with_schema("[true]", FailsafeSchema).unwrap();
    let first = &marked_owned[0].data.as_sequence().unwrap()[0];
    assert_eq!(first.data.as_str(), Some("true"));
    assert_ne!(first.span, saphyr_parser::Span::default());
}

#[test]
fn annotated_node_representation_helpers_are_available() {
    let mut marked = MarkedYaml::load_from_str_with_schema("yes", FailsafeSchema).unwrap();
    assert!(marked[0].parse_representation_with_schema(FailsafeSchema));
    assert_eq!(marked[0].data.as_str(), Some("yes"));
    assert!(marked[0].parse_representation_recursive_with_schema(FailsafeSchema));

    let mut marked_owned =
        MarkedYamlOwned::load_from_str_with_schema("yes", FailsafeSchema).unwrap();
    assert!(marked_owned[0].parse_representation_with_schema(FailsafeSchema));
    assert_eq!(marked_owned[0].data.as_str(), Some("yes"));
    assert!(marked_owned[0].parse_representation_recursive_with_schema(FailsafeSchema));

    // Exercise the AnnotatedNode trait default implementations too.
    let mut default_representation = Yaml::load_from_str_with_schema("42", CoreSchema)
        .unwrap()
        .remove(0);
    default_representation.parse_representation_recursive();
    let marked = MarkedYaml::load_from_str("42").unwrap().remove(0);
    let mut marked_for_trait = marked.clone();
    assert!(AnnotatedNode::parse_representation_recursive(
        &mut marked_for_trait
    ));
    let owned = MarkedYamlOwned::load_from_str("42").unwrap().remove(0);
    let mut owned_for_trait = owned.clone();
    assert!(AnnotatedNodeOwned::parse_representation_recursive(
        &mut owned_for_trait
    ));
}
