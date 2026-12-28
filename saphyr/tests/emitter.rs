use std::borrow::Cow;

use saphyr::{LoadableYamlNode, ScalarStyle, Yaml, YamlEmitter, YamlLoader};
use saphyr_parser::Parser;

#[allow(clippy::similar_names)]
#[test]
fn test_emit_simple() {
    let s = "
# comment
a0 bb: val
a1:
    b1: 4
    b2: d
a2: 4 # i'm comment
a3: [1, 2, 3]
a4:
    - [a1, a2]
    - 2
";

    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];
    let mut writer = String::new();
    {
        let mut emitter = YamlEmitter::new(&mut writer);
        emitter.dump(doc).unwrap();
    }
    println!("original:\n{s}");
    println!("emitted:\n{writer}");
    let docs_new = match Yaml::load_from_str(&writer) {
        Ok(y) => y,
        Err(e) => panic!("{}", e),
    };
    let doc_new = &docs_new[0];

    assert_eq!(doc, doc_new);
}

#[test]
fn test_emit_complex() {
    let s = r"
catalogue:
  product1: &coffee   { name: Coffee,    price: 2.5  ,  unit: 1l  }
  product2: &cookies  { name: Cookies!,  price: 3.40 ,  unit: 400g}

products:
  *coffee :
    amount: 4
  *cookies :
    amount: 4
  [1,2,3,4]:
    array key
  2.4:
    real key
  true:
    bool key
  {}:
    empty hash key
            ";
    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];
    let mut writer = String::new();
    {
        let mut emitter = YamlEmitter::new(&mut writer);
        emitter.dump(doc).unwrap();
    }
    let docs_new = match Yaml::load_from_str(&writer) {
        Ok(y) => y,
        Err(e) => panic!("{}", e),
    };
    let new_doc = &docs_new[0];
    assert_eq!(doc, new_doc);
}

#[test]
fn test_emit_avoid_quotes() {
    let s = r#"---
a7: 你好
boolean: "true"
boolean2: "false"
date: 2014-12-31
empty_string: ""
empty_string1: " "
empty_string2: "    a"
empty_string3: "    a "
exp: "12e7"
field: ":"
field2: "{"
field3: "\\"
field4: "\n"
field5: "can't avoid quote"
float: "2.6"
int: "4"
nullable: "null"
nullable2: "~"
products:
  "*coffee":
    amount: 4
  "*cookies":
    amount: 4
  ".milk":
    amount: 1
  "2.4": real key
  "[1,2,3,4]": array key
  "true": bool key
  "{}": empty hash key
x: test
y: avoid quoting here
z: string with spaces"#;

    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];
    let mut writer = String::new();
    {
        let mut emitter = YamlEmitter::new(&mut writer);
        emitter.dump(doc).unwrap();
    }

    assert_eq!(s, writer, "actual:\n\n{writer}\n");
}

#[test]
fn emit_quoted_bools() {
    let input = r#"---
string0: yes
string1: no
string2: "true"
string3: "false"
string4: "~"
null0: ~
[true, True, TRUE, false, False, FALSE]: real_bools
[y,Y,yes,Yes,YES,n,N,no,No,NO,on,On,ON,off,Off,OFF]: false_bools
bool0: true
bool1: false"#;
    let expected = r#"---
string0: "yes"
string1: "no"
string2: "true"
string3: "false"
string4: "~"
null0: ~
? - true
  - true
  - true
  - false
  - false
  - false
: real_bools
? - y
  - Y
  - "yes"
  - "Yes"
  - "YES"
  - n
  - N
  - "no"
  - "No"
  - "NO"
  - "on"
  - "On"
  - "ON"
  - "off"
  - "Off"
  - "OFF"
: false_bools
bool0: true
bool1: false"#;

    let docs = Yaml::load_from_str(input).unwrap();
    let doc = &docs[0];
    let mut writer = String::new();
    {
        let mut emitter = YamlEmitter::new(&mut writer);
        emitter.dump(doc).unwrap();
    }

    assert_eq!(
        expected, writer,
        "expected:\n{expected}\nactual:\n{writer}\n",
    );
}

/// Ensure that whole floats such as 100.0 emit as a float (not int).
#[test]
fn test_emit_whole_floats() {
    let input = r#"---
value: 100.0"#;
    let expected = r#"---
value: 100.0"#;
    let docs = Yaml::load_from_str(input).unwrap();
    let doc = &docs[0];
    let mut writer = String::new();
    {
        let mut emitter = YamlEmitter::new(&mut writer);
        emitter.dump(doc).unwrap();
    }
    assert_eq!(
        expected, writer,
        "expected:\n{expected}\nactual:\n{writer}\n",
    );
}

#[test]
fn test_empty_and_nested() {
    test_empty_and_nested_flag(false);
}

#[test]
fn test_empty_and_nested_compact() {
    test_empty_and_nested_flag(true);
}

fn test_empty_and_nested_flag(compact: bool) {
    let s = if compact {
        r"---
a:
  b:
    c: hello
  d: {}
e:
  - f
  - g
  - h: []"
    } else {
        r"---
a:
  b:
    c: hello
  d: {}
e:
  - f
  - g
  -
    h: []"
    };

    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];
    let mut writer = String::new();
    {
        let mut emitter = YamlEmitter::new(&mut writer);
        emitter.compact(compact);
        emitter.dump(doc).unwrap();
    }

    assert_eq!(s, writer);
}

#[test]
fn test_nested_sequences() {
    let s = r"---
a:
  - b
  - - c
    - d
    - - e
      - f";

    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];
    let mut writer = String::new();
    {
        let mut emitter = YamlEmitter::new(&mut writer);
        emitter.dump(doc).unwrap();
    }
    println!("original:\n{s}");
    println!("emitted:\n{writer}");

    assert_eq!(s, writer);
}

#[test]
fn test_deeply_nested_sequences() {
    let s = r"---
a:
  - b
  - - c
    - d
    - - e
      - - f
      - - e";

    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];
    let mut writer = String::new();
    {
        let mut emitter = YamlEmitter::new(&mut writer);
        emitter.dump(doc).unwrap();
    }
    println!("original:\n{s}");
    println!("emitted:\n{writer}");

    assert_eq!(s, writer);
}

#[test]
fn test_nested_mappings() {
    let s = r"---
a:
  b:
    c:
      d:
        e: f";

    let docs = Yaml::load_from_str(s).unwrap();
    let doc = &docs[0];
    let mut writer = String::new();
    {
        let mut emitter = YamlEmitter::new(&mut writer);
        emitter.dump(doc).unwrap();
    }
    println!("original:\n{s}");
    println!("emitted:\n{writer}");

    assert_eq!(s, writer);
}

#[test]
fn test_string_values_default_to_existing_output() {
    let mapping = Yaml::load_from_str("---\nanswer: \"value\"").unwrap();
    let mut mapping_output = String::new();
    YamlEmitter::new(&mut mapping_output)
        .dump(&mapping[0])
        .unwrap();
    println!("quoted mapping value baseline: {mapping_output:?}");
    assert_eq!(mapping_output, "---\nanswer: value");
    assert_eq!(Yaml::load_from_str(&mapping_output).unwrap()[0], mapping[0]);

    let sequence = Yaml::load_from_str("---\n- \"first\"\n- \"second\"").unwrap();
    let mut sequence_output = String::new();
    YamlEmitter::new(&mut sequence_output)
        .dump(&sequence[0])
        .unwrap();
    println!("quoted sequence values baseline: {sequence_output:?}");
    assert_eq!(sequence_output, "---\n- first\n- second");
    assert_eq!(
        Yaml::load_from_str(&sequence_output).unwrap()[0],
        sequence[0]
    );
}

fn emit_with_options(doc: &Yaml, quoted_value: bool, multiline: bool) -> String {
    let mut output = String::new();
    let mut emitter = YamlEmitter::new(&mut output);
    emitter.quoted_value(quoted_value);
    emitter.multiline(multiline);
    emitter.dump(doc).unwrap();
    output
}

#[test]
fn quoted_value_applies_to_values_but_not_mapping_keys() {
    let source = r#"---
root: "plain value"
items:
  - "first"
  - "second"
nested:
  child: "inner"
? ["complex", {inside: "key value"}]
: "complex value""#;
    let docs = Yaml::load_from_str(source).unwrap();
    let output = emit_with_options(&docs[0], true, false);
    println!("quoted semantic values: {output:?}");

    let reparsed = Yaml::load_from_str(&output).unwrap();
    assert_eq!(reparsed[0], docs[0]);
    assert!(output.contains("root: \"plain value\""));
    assert!(output.contains("\"first\""));
    assert!(output.contains("\"inner\""));
    assert!(output.contains("inside: key value"));
    assert!(output.contains("\"complex value\""));
}

#[test]
fn quoted_value_handles_roots_tags_and_explicit_representations() {
    let root = Yaml::value_from_str("root string");
    assert_eq!(
        emit_with_options(&root, true, false),
        "---\n\"root string\""
    );

    let owned = Yaml::value_from_cow(Cow::Owned(String::from("owned string")));
    assert_eq!(
        emit_with_options(&owned, true, false),
        "---\n\"owned string\""
    );

    let tagged = Yaml::load_from_str("---\n!example tagged string").unwrap();
    let tagged_output = emit_with_options(&tagged[0], true, false);
    println!("quoted tagged string: {tagged_output:?}");
    assert!(tagged_output.contains("\"tagged string\""));
    assert_eq!(Yaml::load_from_str(&tagged_output).unwrap()[0], tagged[0]);

    let representation = Yaml::Representation(
        Cow::Borrowed("explicit style"),
        ScalarStyle::SingleQuoted,
        None,
    );
    assert_eq!(
        emit_with_options(&representation, true, false),
        "---\n'explicit style'"
    );
}

#[test]
fn quoted_value_overrides_multiline_style_and_preserves_other_scalars() {
    let multiline = Yaml::load_from_str("---\ntext: \"first\\nsecond\"").unwrap();
    let output = emit_with_options(&multiline[0], true, true);
    assert_eq!(output, "---\ntext: \"first\\nsecond\"");
    assert_eq!(Yaml::load_from_str(&output).unwrap()[0], multiline[0]);

    let scalars =
        Yaml::load_from_str("---\nboolean: true\nfloat: 2.5\ninteger: 7\nnull: ~").unwrap();
    assert_eq!(
        emit_with_options(&scalars[0], true, false),
        emit_with_options(&scalars[0], false, false)
    );
    let alias = Yaml::Alias(1);
    assert_eq!(
        emit_with_options(&alias, true, false),
        emit_with_options(&alias, false, false)
    );
}

#[test]
fn quoted_value_can_be_toggled_and_reports_its_state() {
    let document = Yaml::value_from_str("plain value");
    let mut output = String::new();
    let default_end;
    let quoted_end;
    {
        let mut emitter = YamlEmitter::new(&mut output);

        assert!(!emitter.is_quoted_value());
        emitter.dump(&document).unwrap();
        default_end = "---\nplain value".len();

        emitter.quoted_value(true);
        assert!(emitter.is_quoted_value());
        emitter.dump(&document).unwrap();
        quoted_end = default_end + "---\n\"plain value\"".len();

        emitter.quoted_value(false);
        assert!(!emitter.is_quoted_value());
        emitter.dump(&document).unwrap();
    }

    assert_eq!(&output[..default_end], "---\nplain value");
    assert_eq!(&output[default_end..quoted_end], "---\n\"plain value\"");
    assert_eq!(&output[quoted_end..], "---\nplain value");
}

#[test]
fn test_emit_non_finite_floats() {
    for (value, expected) in [
        (f64::INFINITY, ".inf"),
        (f64::NEG_INFINITY, "-.inf"),
        (f64::NAN, ".nan"),
        (f64::from_bits(0xfff8_0000_0000_0001), ".nan"),
    ] {
        let yaml = Yaml::Value(saphyr::Scalar::FloatingPoint(value.into()));
        let mut output = String::new();
        YamlEmitter::new(&mut output).dump(&yaml).unwrap();
        assert_eq!(output, format!("---\n{expected}"));
        assert_eq!(Yaml::load_from_str(&output).unwrap()[0], yaml);
    }
}

#[test]
fn test_emit_nested_non_finite_floats() {
    let input = "values: [.inf, -.inf, .nan, 0.0, -0.0, 1.5, 100.0]\n.inf: infinity\n.nan: nan";
    let docs = Yaml::load_from_str(input).unwrap();
    let mut output = String::new();
    YamlEmitter::new(&mut output).dump(&docs[0]).unwrap();
    assert_eq!(Yaml::load_from_str(&output).unwrap(), docs);
}

#[test]
fn test_emit_long_keys_round_trip() {
    for len in [1023, 1024, 1025] {
        let key = "x".repeat(len);
        let mut map = saphyr::Mapping::new();
        map.insert(
            Yaml::Value(saphyr::Scalar::String(Cow::Owned(key))),
            Yaml::Value(saphyr::Scalar::Integer(1)),
        );
        let yaml = Yaml::Mapping(map);

        let mut output = String::new();
        YamlEmitter::new(&mut output).dump(&yaml).unwrap();

        let explicit_key = output.lines().any(|line| line.starts_with("? "));
        assert_eq!(
            explicit_key,
            len > 1024,
            "key of {len} characters, emitted: {output:?}"
        );
        assert_eq!(
            Yaml::load_from_str(&output).unwrap()[0],
            yaml,
            "key of {len} characters, emitted: {output:?}"
        );
    }
}

#[test]
fn test_emit_long_key_parsed_from_explicit_form() {
    let key = "x".repeat(1025);
    let input = format!("? {key}\n: 1\n");
    let docs = Yaml::load_from_str(&input).unwrap();

    let mut output = String::new();
    YamlEmitter::new(&mut output).dump(&docs[0]).unwrap();

    assert_eq!(Yaml::load_from_str(&output).unwrap()[0], docs[0]);
}

#[test]
fn test_emit_long_key_in_nested_mapping() {
    let key = "x".repeat(1025);
    let mut inner = saphyr::Mapping::new();
    inner.insert(
        Yaml::Value(saphyr::Scalar::String(Cow::Owned(key))),
        Yaml::Value(saphyr::Scalar::Integer(1)),
    );
    let mut outer = saphyr::Mapping::new();
    outer.insert(
        Yaml::Value(saphyr::Scalar::String(Cow::Borrowed("outer"))),
        Yaml::Mapping(inner),
    );
    let yaml = Yaml::Mapping(outer);

    let mut output = String::new();
    YamlEmitter::new(&mut output).dump(&yaml).unwrap();

    assert_eq!(
        Yaml::load_from_str(&output).unwrap()[0],
        yaml,
        "emitted: {output:?}"
    );
}

#[test]
fn test_emit_long_tagged_keys_round_trip() {
    // The tag and the space after it count towards the 1024-character limit of implicit keys.
    // `!t ` takes 3 characters, so a 1021-character string still fits.
    for len in [1020, 1021, 1022, 1100] {
        let input = format!("? !t {}\n: 1\n", "x".repeat(len));
        let docs = Yaml::load_from_str(&input).unwrap();

        let mut output = String::new();
        YamlEmitter::new(&mut output).dump(&docs[0]).unwrap();

        let explicit_key = output.lines().any(|line| line.starts_with("? "));
        assert_eq!(
            explicit_key,
            len > 1021,
            "key of {len} characters, emitted: {output:?}"
        );
        assert_eq!(
            Yaml::load_from_str(&output).unwrap()[0],
            docs[0],
            "key of {len} characters, emitted: {output:?}"
        );
    }
}

#[test]
fn test_emit_long_tagged_non_string_keys_round_trip() {
    // Tagged keys of other scalar types are short, but a long tag can still push them past the
    // limit. Ensure that `!`, the tag, a space and the value all fit within the 1024 characters
    // as mandated by the YAML spec.
    for value in [
        "0",
        "1",
        "-1",
        "-9223372036854775808",
        "0.0",
        "-0.0",
        "1.5",
        "2.0",
        "-2.0",
        "-.inf",
        ".nan",
        "~",
        "true",
        "false",
    ] {
        for width in [1024, 1025] {
            let tag = "t".repeat(width - 2 - value.len());
            let input = format!("? !{tag} {value}\n: 1\n");
            let docs = Yaml::load_from_str(&input).unwrap();

            let mut output = String::new();
            YamlEmitter::new(&mut output).dump(&docs[0]).unwrap();

            assert_eq!(
                output.lines().any(|line| line.starts_with("? ")),
                width > 1024,
                "key {value:?} of width {width}, emitted: {output:?}"
            );
            assert_eq!(
                Yaml::load_from_str(&output).unwrap()[0],
                docs[0],
                "key {value:?} of width {width}, emitted: {output:?}"
            );
        }
    }
}

#[test]
fn test_emit_key_that_grows_when_quoted() {
    // Control characters are written as six-byte escapes, so this key is 200 bytes long but
    // 1200 bytes wide once emitted. It has to go out in explicit form even though the string
    // itself is shorter than the limit.
    let key = "\u{1}".repeat(200);
    let mut map = saphyr::Mapping::new();
    map.insert(
        Yaml::Value(saphyr::Scalar::String(Cow::Owned(key))),
        Yaml::Value(saphyr::Scalar::Integer(1)),
    );
    let yaml = Yaml::Mapping(map);

    let mut output = String::new();
    YamlEmitter::new(&mut output).dump(&yaml).unwrap();

    assert!(
        output.lines().any(|line| line.starts_with("? ")),
        "emitted: {output:?}"
    );
}

fn load_lazy(input: &str) -> Vec<Yaml<'_>> {
    let mut loader = YamlLoader::<Yaml>::default();
    loader.early_parse(false);
    Parser::new_from_str(input)
        .load(&mut loader, true)
        .expect("lazy load failed");
    loader.into_documents()
}

fn assert_lazy_roundtrip_value(input: &str) -> String {
    let lazy_docs = load_lazy(input);
    let eager_docs = Yaml::load_from_str(input).expect("eager load failed");
    assert_eq!(lazy_docs.len(), 1);
    assert_eq!(eager_docs.len(), 1);

    let mut emitted = String::new();
    YamlEmitter::new(&mut emitted)
        .dump(&lazy_docs[0])
        .expect("dump failed");

    let reparsed = Yaml::load_from_str(&emitted).unwrap_or_else(|err| {
        panic!("re-parse failed for input {input:?}, emitted {emitted:?}: {err}")
    });
    assert_eq!(
        reparsed, eager_docs,
        "value mismatch for input {input:?}, emitted {emitted:?}"
    );
    emitted
}

#[test]
fn test_emit_representation_all_scalar_styles() {
    let plain = assert_lazy_roundtrip_value("hello world");
    assert_eq!(plain, "---\nhello world");

    let single = assert_lazy_roundtrip_value("'it''s a test'");
    assert_eq!(single, "---\n'it''s a test'");

    let double = assert_lazy_roundtrip_value(r#""a\"b\\c""#);
    assert_eq!(double, "---\n\"a\\\"b\\\\c\"");

    let literal = assert_lazy_roundtrip_value("|\n  line1\n  line2\n");
    assert_eq!(literal, "---\n|\nline1\nline2\n");

    let folded = assert_lazy_roundtrip_value(">\n  line1\n  line2\n\n  line3\n");
    assert_eq!(folded, "---\n|\nline1 line2\nline3\n");
}

#[test]
fn test_emit_representation_quoted_edge_cases() {
    for input in [
        "''",
        "''''",
        "''''''",
        "'a\"b\\c'",
        "'tab\there'",
        "'line1\n\nline2'",
        r#""""#,
        r#""only \"quotes\" and \\backslashes\\""#,
        r#""controls:\n\t\r\0\x07\x7f""#,
    ] {
        assert_lazy_roundtrip_value(input);
    }

    // Programmatically constructed SingleQuoted with control characters falls back to double-quoted
    // escapes so the value still round-trips.
    for value in ["a\nb", "a\r\nb", "a\0b", "a\x07b", "a\x7fb"] {
        let rep = Yaml::Representation(Cow::Borrowed(value), ScalarStyle::SingleQuoted, None);
        let mut emitted = String::new();
        YamlEmitter::new(&mut emitted).dump(&rep).unwrap();
        let reparsed = Yaml::load_from_str(&emitted).unwrap();
        assert_eq!(
            reparsed[0],
            Yaml::Value(saphyr::Scalar::String(Cow::Borrowed(value))),
            "value {value:?}, emitted {emitted:?}"
        );
    }
}

#[test]
fn test_emit_representation_block_scalar_edge_cases() {
    for input in [
        // Literal chomping modes
        "|-\n  line1\n  line2",
        "|\n  line1\n  line2\n",
        "|+\n  line1\n  line2\n\n",
        "|-\n  single line",
        // Leading whitespace and document markers
        "|2\n   indented\n  normal\n",
        "|\n  ---\n  ...\n",
        // Empty and newline-only block scalars
        "|\n",
        "|-\n",
        "|+\n\n",
        "|+\n\n\n",
        // Whitespace-only content lines
        "|2-\n   ",
        "|2\n   \n",
        "|2+\n   \n\n",
        // Folded chomping modes and multi-line paragraphs
        ">-\n  line1\n  line2",
        ">\n  line1\n  line2\n",
        ">+\n  line1\n  line2\n\n",
        ">\n  para1 line1\n  para1 line2\n\n  para2\n\n    more indented\n  back\n",
        ">\n",
        ">+\n\n",
    ] {
        assert_lazy_roundtrip_value(input);
    }

    // Programmatically constructed Literal/Folded with non-block characters falls back to
    // double-quoted escapes so the value still round-trips.
    for style in [ScalarStyle::Literal, ScalarStyle::Folded] {
        for value in ["a\r\nb", "a\0b", "a\x07b", "a\u{feff}b"] {
            let rep = Yaml::Representation(Cow::Borrowed(value), style, None);
            let mut emitted = String::new();
            YamlEmitter::new(&mut emitted).dump(&rep).unwrap();
            let reparsed = Yaml::load_from_str(&emitted).unwrap();
            assert_eq!(
                reparsed[0],
                Yaml::Value(saphyr::Scalar::String(Cow::Borrowed(value))),
                "style {style:?}, value {value:?}, emitted {emitted:?}"
            );
        }
    }
}

#[test]
fn test_emit_representation_multiline_plain() {
    // The value of a plain scalar holds a line break for every empty line. Written verbatim, the
    // line break would be folded into a space or the text after it would be a node of its own.
    for input in [
        "one\n\ntwo\n",
        "a: one\n\n  two\n\n\n  three\nb: 1\n",
        "- one\n\n  - two\n- 'three'\n",
        "a:\n  b: !custom one\n\n    two\n",
        "? one\n\n  two\n: 1\n",
    ] {
        assert_lazy_roundtrip_value(input);
    }

    // With indentation, these are not document markers.
    for input in [" --- a\n", " ... a\n", " --- a: 1\n"] {
        assert_lazy_roundtrip_value(input);
    }

    // Single-line plain scalars stay plain.
    let input = "---\na: one two\nb: 1.50\nc: -- d\ne: 0x1F";
    assert_eq!(assert_lazy_roundtrip_value(input), input);

    // The escaped form exceeds the 1024-char implicit key limit.
    let output = assert_lazy_roundtrip_value(&format!("? a{}  b\n: 1\n", "\n".repeat(600)));
    assert!(output.contains("\n? \""), "emitted: {output:?}");
}

#[test]
fn test_emit_representation_nested_and_tagged() {
    let input = r#"---
plain: hello world
number: 42
single: 'it''s a test'
double: "a\"b\\c"
literal_clip: |
  line1
  line2
literal_strip: |-
  no trailing newline
literal_keep: |+
  two trailing newlines

folded: >
  folded
  paragraph

  second paragraph
tagged_single: !custom 'a''b'
tagged_double: !custom "a\"b\\c"
tagged_literal: !custom |
  tagged
  block
seq:
  - 'o''clock'
  - "quote\"slash\\"
  - |
    seq literal
  - >
    seq
    folded
  - |+
    trailing

  - after keep
  - |+
    end keep

"#;
    assert_lazy_roundtrip_value(input);
}

#[test]
fn test_emit_representation_mapping_keys() {
    let input = r#"---
? |
  key1
  key2
: literal_key_val
? >
  folded
  key
: folded_key_val
'single''key': single_val
"double\"key\\here": double_val
"#;
    assert_lazy_roundtrip_value(input);

    // A Representation key whose escaped form exceeds the 1024-char implicit key limit must be
    // emitted in explicit form.
    for (style, key) in [
        (ScalarStyle::DoubleQuoted, "\u{1}".repeat(200)),
        (ScalarStyle::SingleQuoted, "'".repeat(600)),
        (ScalarStyle::Literal, "a\n".repeat(400)),
    ] {
        let mut map = saphyr::Mapping::new();
        map.insert(
            Yaml::Representation(Cow::Owned(key.clone()), style, None),
            Yaml::Representation(Cow::Borrowed("1"), ScalarStyle::Plain, None),
        );
        let yaml = Yaml::Mapping(map);

        let mut output = String::new();
        YamlEmitter::new(&mut output).dump(&yaml).unwrap();
        assert!(
            output.lines().any(|line| line.starts_with("? ")),
            "style {style:?}, emitted: {output:?}"
        );
        let reparsed = Yaml::load_from_str(&output).unwrap();
        let mut expected_map = saphyr::Mapping::new();
        expected_map.insert(
            Yaml::Value(saphyr::Scalar::String(Cow::Owned(key))),
            Yaml::Value(saphyr::Scalar::Integer(1)),
        );
        assert_eq!(reparsed[0], Yaml::Mapping(expected_map));
    }
}

#[test]
fn test_emit_representation_single_quoted_unicode_breaks_and_non_printable() {
    // Unicode line breaks (U+0085 NEL, U+2028 LS, U+2029 PS) and non-printable characters
    // outside YAML 1.2's c-printable set must not be emitted raw inside single quotes.
    for value in [
        "a\u{0085}b",
        "a\u{2028}b",
        "a\u{2029}b",
        "a\u{0080}b",
        "a\u{009f}b",
        "a\u{fffe}b",
        "a\u{ffff}b",
    ] {
        let rep = Yaml::Representation(Cow::Borrowed(value), ScalarStyle::SingleQuoted, None);
        let mut emitted = String::new();
        YamlEmitter::new(&mut emitted).dump(&rep).unwrap();

        let reparsed = Yaml::load_from_str(&emitted).unwrap();
        assert_eq!(
            reparsed[0],
            Yaml::Value(saphyr::Scalar::String(Cow::Borrowed(value))),
            "value {value:?}, emitted {emitted:?}"
        );

        let body = emitted
            .strip_prefix("---\n")
            .expect("missing document start marker");
        assert!(
            !body.starts_with('\''),
            "expected fallback from single-quoted for {value:?}, got {emitted:?}"
        );
        assert!(
            body.starts_with('"') && body.ends_with('"'),
            "expected double-quoted fallback for {value:?}, got {emitted:?}"
        );
    }

    // Printable non-ASCII characters (including NBSP, BOM, CJK, emoji) may still be single-quoted.
    for value in ["héllo 'world' 日本語 😀", "a\u{00a0}b", "a\u{feff}b"] {
        let rep = Yaml::Representation(Cow::Borrowed(value), ScalarStyle::SingleQuoted, None);
        let mut emitted = String::new();
        YamlEmitter::new(&mut emitted).dump(&rep).unwrap();

        let body = emitted
            .strip_prefix("---\n")
            .expect("missing document start marker");
        assert!(
            body.starts_with('\'') && body.ends_with('\''),
            "expected single-quoted for printable {value:?}, got {emitted:?}"
        );
        let reparsed = Yaml::load_from_str(&emitted).unwrap();
        assert_eq!(
            reparsed[0],
            Yaml::Value(saphyr::Scalar::String(Cow::Borrowed(value))),
            "value {value:?}, emitted {emitted:?}"
        );
    }
}

#[test]
fn test_emit_representation_block_scalar_unicode_breaks() {
    // Unicode line breaks (U+0085 NEL, U+2028 LS, U+2029 PS) inside literal block scalars are not
    // portable across YAML parsers that treat them as line breaks (which normalize them or fail on
    // unindented continuation text). Both Literal and Folded representations must fall back to
    // double-quoted output.
    for style in [ScalarStyle::Literal, ScalarStyle::Folded] {
        for value in [
            "a\u{0085}b",
            "a\u{2028}b",
            "a\u{2029}b",
            "line1\na\u{0085}b\n",
            "line1\na\u{2028}b\n",
            "line1\na\u{2029}b\n",
        ] {
            let rep = Yaml::Representation(Cow::Borrowed(value), style, None);
            let mut emitted = String::new();
            YamlEmitter::new(&mut emitted).dump(&rep).unwrap();

            let reparsed = Yaml::load_from_str(&emitted).unwrap();
            assert_eq!(
                reparsed[0],
                Yaml::Value(saphyr::Scalar::String(Cow::Borrowed(value))),
                "style {style:?}, value {value:?}, emitted {emitted:?}"
            );

            let body = emitted
                .strip_prefix("---\n")
                .expect("missing document start marker");
            assert!(
                !body.starts_with('|'),
                "expected fallback from literal block for {style:?} {value:?}, got {emitted:?}"
            );
            assert!(
                body.starts_with('"') && body.ends_with('"'),
                "expected double-quoted fallback for {style:?} {value:?}, got {emitted:?}"
            );

            // Also verify when nested as a mapping value.
            let mut map = saphyr::Mapping::new();
            map.insert(
                Yaml::Representation(Cow::Borrowed("k"), ScalarStyle::Plain, None),
                rep,
            );
            let yaml = Yaml::Mapping(map);
            let mut map_emitted = String::new();
            YamlEmitter::new(&mut map_emitted).dump(&yaml).unwrap();

            let map_reparsed = Yaml::load_from_str(&map_emitted).unwrap();
            assert_eq!(
                map_reparsed[0]["k"],
                Yaml::Value(saphyr::Scalar::String(Cow::Borrowed(value))),
                "mapping style {style:?}, value {value:?}, emitted {map_emitted:?}"
            );
            assert!(
                !map_emitted.contains("k: |"),
                "expected fallback from literal block in mapping for {style:?} {value:?}, got {map_emitted:?}"
            );
        }
    }
}
