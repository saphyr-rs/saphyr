use saphyr_parser::{Event, Parser, ScanError};

/// Returns the tags of the scalars in `input`.
fn scalar_tags(input: &str) -> Result<Vec<String>, ScanError> {
    let mut tags = vec![];
    for event in Parser::new_from_str(input) {
        if let (Event::Scalar(_, _, _, Some(tag)), _) = event? {
            tags.push(format!("{}{}", tag.handle, tag.suffix));
        }
    }
    Ok(tags)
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
