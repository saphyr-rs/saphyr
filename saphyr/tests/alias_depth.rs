use saphyr::{LoadableYamlNode, MarkedYaml, MarkedYamlOwned, Yaml, YamlEmitter, YamlLoader};
use saphyr_parser::Parser;

/// Build a chain of `links` anchors. Each anchor is a flow sequence nested `nesting` levels deep
/// that holds an alias of the previous anchor at its innermost level, so every link adds
/// `nesting` levels to the loaded tree while the input and the alias budget stay small.
fn alias_depth_chain(links: usize, nesting: usize) -> String {
    let mut s = String::new();
    for i in 0..links {
        s.push_str(&format!("- &a{i} "));
        s.push_str(&"[".repeat(nesting));
        if i > 0 {
            s.push_str(&format!("*a{}", i - 1));
        }
        s.push_str(&"]".repeat(nesting));
        s.push('\n');
    }
    s
}

/// Like [`alias_depth_chain`], but every flow sequence carries the local tag `!t`, so each
/// level is loaded as a `Tagged` node around a sequence.
fn tagged_alias_depth_chain(links: usize, nesting: usize) -> String {
    let mut s = String::new();
    for i in 0..links {
        s.push_str(&format!("- &a{i} "));
        s.push_str(&"!t [".repeat(nesting));
        if i > 0 {
            s.push_str(&format!("*a{}", i - 1));
        }
        s.push_str(&"]".repeat(nesting));
        s.push('\n');
    }
    s
}

fn max_depth(yaml: &Yaml) -> usize {
    let mut stack = vec![(yaml, 1)];
    let mut max = 0;
    while let Some((node, depth)) = stack.pop() {
        max = max.max(depth);
        if let Yaml::Tagged(_, inner) = node {
            stack.push((inner, depth + 1));
        }
        if let Some(seq) = node.as_sequence() {
            stack.extend(seq.iter().map(|child| (child, depth + 1)));
        }
        if let Some(map) = node.as_mapping() {
            for (k, v) in map {
                stack.push((k, depth + 1));
                stack.push((v, depth + 1));
            }
        }
    }
    max
}

#[test]
fn test_alias_depth_chain_is_rejected() {
    // 28 links of 250 levels would load as a tree over 7000 levels deep from about 14 KB of
    // input, without reaching the alias node budget. Cloning or dropping it overflowed the
    // stack and aborted the process.
    let s = alias_depth_chain(28, 250);
    let err = Yaml::load_from_str(&s).expect_err("deep alias chain should be rejected");
    assert!(
        err.to_string().contains("nesting depth"),
        "unexpected error: {err}"
    );
}

#[test]
fn test_alias_depth_limit() {
    // `&x` is 3 levels high (sequence, sequence, scalar) and `*x` is aliased inside the root
    // mapping, so the alias places a node at depth 4.
    let s = "a: &x [[1]]\nb: *x\n";
    let load_with_limit = |limit| {
        let mut parser = Parser::new_from_str(s);
        let mut loader = YamlLoader::<Yaml>::default();
        loader.alias_depth_limit(limit);
        parser.load(&mut loader, true).unwrap();
        loader.error().cloned()
    };

    let err = load_with_limit(3).expect("a depth limit of 3 should reject a depth-4 alias");
    assert!(
        err.to_string().contains("nesting depth"),
        "unexpected error: {err}"
    );
    assert!(
        load_with_limit(4).is_none(),
        "a depth limit of 4 should accept a depth-4 alias"
    );
}

#[test]
fn test_alias_depth_at_default_limit() {
    // Aliases may still deepen the tree up to the default limit of 512 levels. `*a1` is
    // 2 * 255 = 510 levels high; the root sequence and the flow sequence around the alias add
    // 2 more.
    let s = format!("{}- [*a1]\n", alias_depth_chain(2, 255));
    let docs = Yaml::load_from_str(&s).unwrap();
    assert_eq!(max_depth(&docs[0]), 512);
    // A tree at the limit can be cloned, compared and emitted on a default 2 MiB test thread.
    assert_eq!(docs[0].clone(), docs[0]);
    let mut out = String::new();
    YamlEmitter::new(&mut out).dump(&docs[0]).unwrap();

    let s = format!("{}- [[*a1]]\n", alias_depth_chain(2, 255));
    let Err(err) = Yaml::load_from_str(&s) else {
        panic!("one level more should be rejected");
    };
    assert!(
        err.to_string().contains("nesting depth"),
        "unexpected error: {err}"
    );
}

/// Like [`alias_depth_chain`], but with flow mappings. With `as_key`, each alias and inner
/// mapping is a mapping key instead of a value.
fn mapping_alias_depth_chain(links: usize, nesting: usize, as_key: bool) -> String {
    let (open, close) = if as_key {
        ("{? ", " : v}")
    } else {
        ("{k: ", "}")
    };
    let mut s = String::new();
    for i in 0..links {
        s.push_str(&format!("- &a{i} "));
        s.push_str(&open.repeat(nesting));
        if i > 0 {
            s.push_str(&format!("*a{}", i - 1));
        } else {
            s.push('x');
        }
        s.push_str(&close.repeat(nesting));
        s.push('\n');
    }
    s
}

#[test]
fn test_mapping_alias_depth_at_default_limit() {
    // Mapping frames are larger than sequence frames when the tree is cloned, dropped or
    // compared. `*a1` is 2 * 255 + 1 = 511 levels high and the root sequence adds 1.
    for as_key in [false, true] {
        let s = format!("{}- *a1\n", mapping_alias_depth_chain(2, 255, as_key));

        let docs = Yaml::load_from_str(&s).unwrap();
        assert_eq!(max_depth(&docs[0]), 512);
        assert_eq!(docs[0].clone(), docs[0]);
        let mut out = String::new();
        YamlEmitter::new(&mut out).dump(&docs[0]).unwrap();

        let docs = MarkedYaml::load_from_str(&s).unwrap();
        assert_eq!(docs[0].clone(), docs[0]);
        let docs = MarkedYamlOwned::load_from_str(&s).unwrap();
        assert_eq!(docs[0].clone(), docs[0]);

        let s = format!("{}- [*a1]\n", mapping_alias_depth_chain(2, 255, as_key));
        assert!(Yaml::load_from_str(&s).is_err());
        assert!(MarkedYaml::load_from_str(&s).is_err());
        assert!(MarkedYamlOwned::load_from_str(&s).is_err());
    }
}

#[test]
fn test_alias_depth_counts_tags() {
    // A tagged collection is loaded as a `Tagged` node around the collection, so every
    // `!t [` adds two levels. 2 links of 255 tagged levels would be over 1000 levels deep.
    let s = tagged_alias_depth_chain(2, 255);
    let Err(err) = Yaml::load_from_str(&s) else {
        panic!("deep tagged alias chain should be rejected");
    };
    assert!(
        err.to_string().contains("nesting depth"),
        "unexpected error: {err}"
    );

    // `*a1` is 2 * 2 * 125 = 500 levels high; the root sequence and the tagged flow
    // sequence around the alias add 3 more.
    let s = format!("{}- !t [*a1]\n", tagged_alias_depth_chain(2, 125));
    let docs = Yaml::load_from_str(&s).unwrap();
    assert_eq!(max_depth(&docs[0]), 503);
    let mut out = String::new();
    YamlEmitter::new(&mut out).dump(&docs[0]).unwrap();
    let load_with_limit = |limit| {
        let mut parser = Parser::new_from_str(&s);
        let mut loader = YamlLoader::<Yaml>::default();
        loader.alias_depth_limit(limit);
        parser.load(&mut loader, true).unwrap();
        loader.error().cloned()
    };
    assert!(load_with_limit(503).is_none());
    assert!(load_with_limit(502).is_some());

    // Tagged scalars count their wrapper too.
    let s = "a: &x [!t 1]\nb: *x\n";
    let mut parser = Parser::new_from_str(s);
    let mut loader = YamlLoader::<Yaml>::default();
    loader.alias_depth_limit(3);
    parser.load(&mut loader, true).unwrap();
    assert!(loader.error().is_some(), "a tagged scalar adds a level");
}
