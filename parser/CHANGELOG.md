# Changelog

## Conventions

- "Version bump" releases increment their version to match the crate workspace and
  contain no functional changes.


## v0.6.0

**Breaking Changes**:

- The parser now ends quoted scalar and flow collection spans at the closing character.
  ([+189](https://github.com/saphyr-rs/saphyr/pull/189))

**Changes**:

- The parser now avoids an extra memory allocation for small string scalars.
  ([+186](https://github.com/saphyr-rs/saphyr/pull/186))

- The parser now rejects unprintable charcters in the stream.
  ([+190](https://github.com/saphyr-rs/saphyr/pull/190))

- The parser now treats core schema tags and their shorthands as equivalents.
  ([+191](https://github.com/saphyr-rs/saphyr/pull/191))

* The parser now includes the closing bracket in the span of flow collections.
  ([+192](https://github.com/saphyr-rs/saphyr/pull/192))

* The parser now accepts an empty explicit key in a flow sequence.
  ([+193](https://github.com/saphyr-rs/saphyr/pull/193))

* The parser now rejects `|` and `>` at the start of a plain flow scalar.
  ([+195](https://github.com/saphyr-rs/saphyr/pull/195))
  ([+198](https://github.com/saphyr-rs/saphyr/pull/198))

* The parser now requires indented continuation lines for quoted scalars in sequences.
  ([+199](https://github.com/saphyr-rs/saphyr/pull/199))


## v0.5.0

**Changes**:

- Mapping key subtrees are now counted in the alias expansion budget. This further
  prevents alias-based anchor attacks when the mapping keys are used as the fan-out.
  ([#167](https://github.com/saphyr-rs/saphyr/issues/167))
  ([+168](https://github.com/saphyr-rs/saphyr/pull/168))

- Loading recurses once per level, so a deeply nested document could exhaust a small
  stack and hang. The maximum block collection depth can now be controlled using a new
  `ParseOptions` struct. The recursion limit defaults to `256`.
  ([+157](https://github.com/saphyr-rs/saphyr/pull/157))

**Fixes**:

- Anchors previously persisted across multiple documents. Anchors are now reset
  across document boundaries when parsing.
  ([+173](https://github.com/saphyr-rs/saphyr/pull/173))

- `%XX` escapes in tags are decoded as UTF-8 bytes. `!a%C3%A9` was read as `!a쎩` instead of
  `!aé`, and escaped three- and four-byte characters such as `%E2%82%AC` (`€`) were rejected.
  ([+177](https://github.com/saphyr-rs/saphyr/pull/177))

- `Parser::peek()` documents that it can be followed by `Parser::load`, but calling
  `peek()` on a fresh parser followed by `load()` would fail on valid YAML.
  ([+178](https://github.com/saphyr-rs/saphyr/pull/178))

- A document marker or comment after a top-level block scalar without content is no
  longer rejected as a wrongly indented line, as in `|2` followed by `...` or `#`.
  ([+184](https://github.com/saphyr-rs/saphyr/pull/184))
  ([+185](https://github.com/saphyr-rs/saphyr/pull/185))


## v0.4.1

**Fixes**:

- An explicit key indicator `?` at the end of the input parses as an empty key with an empty
  value, as it does when a line break follows it.
  ([+160](https://github.com/saphyr-rs/saphyr/pull/160))

- A block scalar with clip chomping (`|` or `>`) whose input ends with a line holding only
  indentation and no line break no longer gains an extra line break. `|\n a\n ` gave `"a\n\n"`.
  ([+161](https://github.com/saphyr-rs/saphyr/pull/161))

- A tab may separate the `:` of a mapping value from a plain scalar, as in `a:\tb` or `a:\t-1`.
  A block sequence or an implicit key after that tab is an error.
  ([+162](https://github.com/saphyr-rs/saphyr/pull/162))

- A plain scalar in a flow collection may end in a `-` before `,`, `]` or `}`, as in `[a -]`.
  Only a `-` that starts the scalar is rejected there.
  ([+163](https://github.com/saphyr-rs/saphyr/pull/163))

- Inside a flow collection, a tab may separate the `?` of an explicit key from the key, as in
  `{?\tkey: value}`. It was rejected with `expected whitespace` or
  `tabs disallowed in this context`.
  ([+164](https://github.com/saphyr-rs/saphyr/pull/164))


## v0.4.0

**Breaking Changes**:

- The span of a block scalar now starts at its `|` or `>` indicator, as libyaml reports it.
  A block scalar with content previously started at its first content character.
  ([+159](https://github.com/saphyr-rs/saphyr/pull/159))

**Changes**:

- The `gen_large_yaml` tool no longer depends on `lipsum`.


## v0.3.4

**Changes**:

- `hashlink` was updated to `v0.12.2`.

- `thiserror` was updated to `v2.0.21`.

**Fixes**:

- A block scalar that is not indented (at the root of a document) now ends at a `---` line,
  as it does at a `...` line. The `---` was part of the scalar.
  ([+155](https://github.com/saphyr-rs/saphyr/pull/155))

- `+-5`, `0x-1`, `0x+1`, `0o-1` and `0o+1` were loaded as integers. They are strings.
  ([+156](https://github.com/saphyr-rs/saphyr/pull/156))


## v0.3.3

- Version bump.


## v0.3.2

- Version bump.


## v0.3.1

**Fixes**:

- The parser now guards against recursive alias expansions ("billion-laughs") that could exhaust memory.
  ([#109](https://github.com/saphyr-rs/saphyr/issues/109))
  ([+120](https://github.com/saphyr-rs/saphyr/pull/120))


- Compat pairs whose value is a flow mapping were incorrectly losing their structure
  upon encountering the first comma inside a mapping. The flow mapping state is now
  tracked per flow level by the parser.
  ([#139](https://github.com/saphyr-rs/saphyr/issues/139))


## v0.3.0

**Changes**:

- An empty block scalar at the end of the input is now `""` instead of `"\n"`.
  ([#143](https://github.com/saphyr-rs/saphyr/issues/143))



## v0.2.2

**Changes**:

- YAML streams that contain raw NUL characters are now rejected.
  ([+135](https://github.com/saphyr-rs/saphyr/pull/135))


## v0.2.1

- Version bump.


## v0.2.0

- Version bump.


## v0.1.2

- Version bump.


## v0.1.1

- Version bump.


## v0.1.0

**Breaking Changes**:

- Empty scalars are now emitted for empty nodes instead of `~`.
  ([+129](https://github.com/saphyr-rs/saphyr/pull/129))


## v0.0.12

**Changes**:

- `thiserror` was updated to `v2.0.20`.

## v0.0.11

**Fixes**:

- Reserved `%` directives such as `%YAML 1.1 1.2` are now recognized and ignored.
  ([+100](https://github.com/saphyr-rs/saphyr/pull/100))

- Comments intercepting muliline text is now correctly handled.
  ([+93](https://github.com/saphyr-rs/saphyr/pull/93))


## v0.0.10

**Changes**:

- `Parser` and `Scanner` now implement `Clone`.
  ([+91](https://github.com/saphyr-rs/saphyr/pull/91))

**Fixes**:

- Indented end-of-document (`---`) markers no longer trigger an unexpected end
  of plain scalar while parsing strings.
  ([#84](https://github.com/saphyr-rs/saphyr/issue/84))
  ([+87](https://github.com/saphyr-rs/saphyr/pull/87))

- Carriage return is now correctly handled as being a valid literal block scalar.
  ([+90](https://github.com/saphyr-rs/saphyr/pull/90))

- YAML test suite case 4H7K (extra closing bracket should fail) was corrected.
  ([+92](https://github.com/saphyr-rs/saphyr/pull/92))


## v0.0.9

**Breaking Changes**:

- The Minimum Supported Rust Version was updated to v1.85.0.

**Development**:

- `thiserror` was updated to `v2.0.18`.

- `quickcheck` was updated to `v1.1`.


## v0.0.8

**Upcoming Breaking Changes**:

- The Minimum Supported Rust Version will be updated to v1.85.0 in the next release.


## v0.0.7

**Changes**:

- Added `no_std` support.


## v0.0.6

**Fixes**:

- Fix emitting of tags with empty handles. `!tag` no longer emits as `!!tag`.


## v0.0.5

**Breaking Changes**:

- Emit `Cow<'input, Tag>` instead of `Tag` to avoid copies.

**Fixes**:

- 8ef76dcc: Fix `Marker`s for `null` and empty values.

- Fix `Span`s for collections to correctly mark the end of the collection.

**Changes**

- Exclude `yaml-test-suite` from the Cargo package.

- Bump `libtest-mimic` to `0.8.1`.


## v0.0.4

**Breaking Changes**:

- Allow events to borrow from the input.

- Rename `TScalarStyle` to `ScalarStyle`.


## v0.0.3

**Breaking Changes**:

- 926fdfb: Events now use spans rather than markers, allowing for tracking both
  the beginning and the end of scalars.

- 6c57b5b: Add a boolean to `DocumentStart` to know whether the start was
  explicit (`---`) or implicit.

**Features**:

- Add an `Input` interface to prepare the ground to future input-specific.
  optimizations (such as returning `Cow`'d strings when possible). This also
  potentially allows for user-defined optimizations.

- Add `Parser::new_from_iter` to load from an iterator. This automatically
  wraps using `BufferedInput`, which implements the new `Input` trait the
  `Parser` needs.

**Fixes**:

- 750c992: Add support for nested implicit flow mappings.

- 11cffc6: Fix error with deeply indented block scalars.

- d3b9641: Fix assertion that could erroneously trigger with multibyte characters.

- 95fe3fe: Fix parse errors when `---` appeared in the middle of plain scalars.

- 3358629: Fix infinite loop with `...` in plain scalars in flow contexts.

- Fix panics on other various erroneous inputs found while fuzzing.

**Internal changes**:

- Run all tests with both `Input` backends

- #15: Add fuzzing


## v0.0.2

This release does not provide much but is needed for the `saphyr` library to
depend on the new features.

**Features**:

- Add `Marker::default()`

- Rework string handling in `ScanError`

**Fixes**:

- Fix parser failing when a comment immediately follows a tag.
  ([yaml-rust2 #21](https://github.com/Ethiraric/yaml-rust2/issues/21#issuecomment-2053513507))

**Internal changes**:

- Various readability improvements and code cleanups
