pub mod testing;

use testing::scalar_tags;

use saphyr_parser::{Parser, ScanError};

// ZYU8: Directive variants
// In YAML 1.2, a directive name is any non‑space, non‑line‑break sequence of characters
// Saphyr expects only alphabetic characters in a directive name, dot . triggers the error.
#[test]
fn yaml_zyu8_directive_variant_yaml11_null_document() {
    let yaml = "%YAML1.1\n---\n";
    let mut got_err: Option<ScanError> = None;

    for item in Parser::new_from_str(yaml) {
        match item {
            Ok((_event, _span)) => continue,
            Err(e) => {
                got_err = Some(e);
                break;
            }
        }
    }
    assert!(got_err.is_none(), "Error: {}", got_err.unwrap().info());
}

#[test]
fn yaml_reserved_directive_stars() {
    let yaml = "%***\n---\n";
    let mut got_err: Option<ScanError> = None;

    for item in Parser::new_from_str(yaml) {
        if let Err(e) = item {
            got_err = Some(e);
            break;
        }
    }
    assert!(got_err.is_none(), "Error: {}", got_err.unwrap().info());
}

#[test]
fn yaml_bad_yaml_directive() {
    let yaml = "%YAML 1.1 1.2\n---\n";
    let mut got_err: Option<ScanError> = None;

    for item in Parser::new_from_str(yaml) {
        if let Err(e) = item {
            got_err = Some(e);
            break;
        }
    }
    // This should fail because "YAML" is a defined directive and it has too many parameters.
    assert!(got_err.is_some());
    assert!(
        got_err
            .unwrap()
            .info()
            .contains("did not find expected comment or line break")
    );
}

#[test]
fn yaml_reserved_directive_with_params() {
    let yaml = "%FOO bar baz\n---\n";
    let mut got_err: Option<ScanError> = None;

    for item in Parser::new_from_str(yaml) {
        if let Err(e) = item {
            got_err = Some(e);
            break;
        }
    }
    assert!(got_err.is_none(), "Error: {}", got_err.unwrap().info());
}

#[test]
fn yaml_reserved_directive_at_end_of_input() {
    // Scanning a directive from an iterator used to loop forever at the end of the input.
    let yaml = "%FOO";
    let got_err = Parser::new_from_iter(yaml.chars()).find_map(Result::err);
    assert_eq!(
        got_err.unwrap().info(),
        "did not find expected <document start>"
    );
}

#[test]
fn multiple_tag_directives() {
    let yaml =
        "%TAG !s! tag:yaml.org,2002:\n%TAG !e! tag:example.com,2000:\n---\n- !s!str a\n- !e!b c";
    assert_eq!(
        scalar_tags(yaml).unwrap(),
        ["tag:yaml.org,2002:str", "tag:example.com,2000:b"]
    );
}

#[test]
fn duplicate_tag_directive() {
    let yaml = "%TAG !e! tag:a,2000:\n%TAG !e! tag:b,2000:\n---\n!e!x y";
    let error = scalar_tags(yaml).unwrap_err();
    assert!(error.info().contains("at most once per handle"), "{error}");
}

#[test]
fn tag_uri_escapes_decode_utf8() {
    // Each `%XX` escape in a tag is one byte of the UTF-8 encoding of a character.
    assert_eq!(scalar_tags("!a%41 b").unwrap(), ["!aA"]);
    assert_eq!(scalar_tags("!a%C3%A9 b").unwrap(), ["!aé"]);
    assert_eq!(
        scalar_tags("!<tag:x,2000:%E2%82%AC> b").unwrap(),
        ["tag:x,2000:€"]
    );
    assert_eq!(scalar_tags("!a%F0%9F%98%80 b").unwrap(), ["!a😀"]);
    assert_eq!(
        scalar_tags("%TAG !e! tag:x,2000:\n--- !e!%C3%A9%C3%A9 b").unwrap(),
        ["tag:x,2000:éé"]
    );
}

#[test]
fn tag_uri_escapes_reject_invalid_utf8() {
    for yaml in [
        "!a%C3%41 b",       // invalid continuation byte
        "!a%80 b",          // lone continuation byte
        "!a%C0%AF b",       // overlong encoding of '/'
        "!a%ED%A0%80 b",    // surrogate
        "!a%F4%90%80%80 b", // above U+10FFFF
    ] {
        let error = scalar_tags(yaml).unwrap_err();
        assert!(error.info().contains("UTF-8"), "{yaml:?}: {error}");
    }
    // A sequence cut short by a character that is not an escape.
    let error = scalar_tags("!a%C3 b").unwrap_err();
    assert!(error.info().contains("invalid escape"), "{error}");
}
