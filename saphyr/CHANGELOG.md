# Changelog


## v0.6.0

**Changes**:

- Update to [saphyr-parser v0.6.0](https://crates.io/crates/saphyr-parser/0.6.0).

- The emitter now escapes non-printable and non-LF line-break characters.
  ([+187](https://github.com/saphyr-rs/saphyr/pull/187))

- The emitter now quotes plain representations that span multiple lines.
  ([+188](https://github.com/saphyr-rs/saphyr/pull/188))

- `thiserror` was updated to `v2.0.30`.

- `hashlink` was updated to `v0.12.3`.


## v0.5.0

**Changes**:

- Update to [saphyr-parser v0.5.0](https://crates.io/crates/saphyr-parser/0.5.0).

- Keys longer than 1024 in length are now written in explicit form, per
  [YAML 1.2.2 §8.2.2 "Block Mappings"](https://yaml.org/spec/1.2.2/#822-block-mappings).
  ([+169](https://github.com/saphyr-rs/saphyr/pull/169))

- `hashbrown` was updated to `v0.17.2`.

- Tagged keys are written in explicit form when the tag, the space after it and the
  key together are longer than 1024 characters.
  ([+174](https://github.com/saphyr-rs/saphyr/pull/174))
  ([+181](https://github.com/saphyr-rs/saphyr/pull/181))

- Integer keys are now supported when using `get(..)` to access mapping values.
  ([+182](https://github.com/saphyr-rs/saphyr/pull/182))

- The nesting depth produced by alias expansion is now capped to prevent stack memory
  exhaustion caused by chained anchors.

**Fixes**:

- `parse_representation()` now preserves nodes and non-core tags.
  ([+170](https://github.com/saphyr-rs/saphyr/pull/170))

- Mapping keys that resolve to `BadValue` (e.g. a scalar whose tag cannot be
  parsed) no longer shift the mapping's keys and values: the `BadValue` key is
  stored as a key like any other, and no value is dropped.

- Representation scalars are now emitted with escaping and block support.
  ([+172](https://github.com/saphyr-rs/saphyr/pull/172))

- Unicode line breaks and non-printables are now rejected in single-quoted and
  literal block strings.
  ([+172](https://github.com/saphyr-rs/saphyr/pull/172))

- The emitter writes tags in a form the parser reads back. The non-specific tag `!` was
  written as `!!`, which does not parse; verbatim tags and tags whose handle was declared with
  `%TAG` were written without `!<...>`, `%`-escaped characters were written unescaped, and
  core schema tags of nodes loaded without early parsing were written as
  `tag:yaml.org,2002:!str`.
  ([+175](https://github.com/saphyr-rs/saphyr/pull/175))

- Tagged mappings and sequences used as mapping keys are written in explicit form (`? key`),
  like untagged ones. They were written as implicit keys, which either failed to parse or read
  back as a different document.
  ([+176](https://github.com/saphyr-rs/saphyr/pull/176))

- All YAML 1.2.2 Core Schema forms for `!!int`, `!!bool`, and `!!null` are now accepted.
  ([+179](https://github.com/saphyr-rs/saphyr/pull/179))

- Long tagged keys are now written in explicit form when their length exceeds the
  1024 character limit as specified by the YAML spec.
  ([+174](https://github.com/saphyr-rs/saphyr/pull/174))

- `Tagged` is now consistently handled in `LoadableYamlNode` and `value_from_cow_and_metadata`.
  ([+183](https://github.com/saphyr-rs/saphyr/pull/183))


## v0.4.1

**Fixes**:

- Update to [saphyr-parser v0.4.1](https://crates.io/crates/saphyr-parser/0.4.1).
  See the [saphyr-parser changelog](../parser/CHANGELOG.md) for more details.


## v0.4.0

**Breaking Changes**:

- The span of a block scalar node now starts at its `|` or `>` indicator, as libyaml reports it.
  A block scalar with content previously started at its first content character.
  ([+159](https://github.com/saphyr-rs/saphyr/pull/159))

**Changes**:

- `encoding_rs` is no longer pinned to a non-major upper version bound.


## v0.3.4

**Fixes**:

- Invalid trailing content is now reported before the document end.
  ([+154](https://github.com/saphyr-rs/saphyr/pull/154))

- A block scalar that is not indented (at the root of a document) now ends at a `---` line,
  as it does at a `...` line. The `---` was part of the scalar.
  ([+155](https://github.com/saphyr-rs/saphyr/pull/155))

- `+-5`, `0x-1`, `0x+1`, `0o-1` and `0o+1` were loaded as integers. They are strings.
  ([+156](https://github.com/saphyr-rs/saphyr/pull/156))


## v0.3.3

**Changes**:

- Literal multiline string blocks are now emitted correctly when the string
  contains trailing slashes, carriage returns, BOMs, and document markers.
  ([+147](https://github.com/saphyr-rs/saphyr/pull/147))


## v0.3.2

**Changes**:

- Strings that contain BOMs are now emitted as quoted scalars.
  ([+145](https://github.com/saphyr-rs/saphyr/pull/145))


## v0.3.1

**Changes**:

- Update to [saphyr-parser v0.3.1](https://crates.io/crates/saphyr-parser/0.3.0).

- The parser now guards against recursive alias expansions ("billion-laughs") that could exhaust memory.
  ([#109](https://github.com/saphyr-rs/saphyr/issues/109))
  ([+120](https://github.com/saphyr-rs/saphyr/pull/120))

- Compat pairs whose value is a flow mapping were incorrectly losing their structure
  upon encountering the first comma inside a mapping. The flow mapping state is now
  tracked per flow level by the parser.
  ([#139](https://github.com/saphyr-rs/saphyr/issues/139))


## v0.3.0

**Breaking Changes**:

- `multiline_strings` was renamed to `multiline` in the APIs.

**Changes**:

- An emitter-wide ``quoted_value`` option forces all strings values to be quoted.
  ([#142](https://github.com/saphyr-rs/saphyr/pull/142))

- DEL and C0 control characters now cause strings to be quoted when emitting YAML.
  ([#138](https://github.com/saphyr-rs/saphyr/pull/138))

- BOM is now properly supported.
  ([#137](https://github.com/saphyr-rs/saphyr/pull/137))

- Canonical YAML spellings are now emitted for infinity and NaN.
  ([#140](https://github.com/saphyr-rs/saphyr/pull/140))

- Update to [saphyr-parser v0.3.0](https://crates.io/crates/saphyr-parser/0.3.0).


## v0.2.2

**Changes**:

- Multi-line literal block strings with leading whitespace are now properly emitted.
  ([#132](https://github.com/saphyr-rs/saphyr/pull/132))
  ([#121](https://github.com/saphyr-rs/saphyr/issues/121))

- YAML streams that contain raw NUL characters are now rejected.
  ([+135](https://github.com/saphyr-rs/saphyr/pull/135))

- Update to [saphyr-parser v0.2.2](https://crates.io/crates/saphyr-parser/0.2.2).


## v0.2.1

**Changes**:

- Patch to integrate the multi-line YAML literal block string key fix from `v0.1.2`.


## v0.2.0

**Breaking Changes**:

- Duplicate keys in a mapping are no longer allowed
  ([#116](https://github.com/saphyr-rs/saphyr/issues/116))

  Instead of silently keeping one of the values sharing the same key in a
  mapping, the loader now returns a `ScanError` pointing at the duplicate key.
  Keys being unique is part of the YAML specification, but is not tested by the
  `yaml-test-suite` (the parser needs to emit events for both key-values).
  Additionally, there is no standard way of defining which value should be
  chosen in case of a duplicate. This mirrors the behavior `yaml-rust2` adopted
  in its v0.9.0.

  Users who relied on the previous "last one wins" behavior can restore it by
  driving a `YamlLoader` themselves and calling
  `YamlLoader::allow_duplicate_keys(true)` on it.


## v0.1.2

**Changes**:

- Multi-line string keys were incorrectly written using YAML literal block syntax
  when multi-line strings were enabled. The emitter was updated to never use the
  YAML literal block syntax for string keys.
  ([#134](https://github.com/saphyr-rs/saphyr/pull/134))


## v0.1.1

**Changes**:

- Empty scalars were incorrectly being interpreted as empty strings instead of `null`.
  ([+136](https://github.com/saphyr-rs/saphyr/pull/136))

- Strings starting with `Oo` and `+.` are now quoted so that they roundtrip.
  ([+131](https://github.com/saphyr-rs/saphyr/pull/131))


## v0.1.0

**Breaking Changes**:

- Update to [saphyr-parser v0.1.0](https://crates.io/crates/saphyr-parser/0.1.0)
  which now emits empty scalars for empty nodes instead of `~`.
  ([+129](https://github.com/saphyr-rs/saphyr/pull/129))

**Changes**:

- `encoding_rs` was pinned to versions prior to `v0.8.40` to maintain the current MSRV.
  ([yaml-rust2#82](https://github.com/Ethiraric/yaml-rust2/issues/82))

- `Yaml::load_from_read(std::io::Read)` was added for reading Yaml documents from a `std::io::Read` stream.
  ([+127](https://github.com/saphyr-rs/saphyr/pull/127))


## v0.0.12

**Fixes**:

- Short inputs can no longer lead to an infinite loop.
  ([+126](https://github.com/saphyr-rs/saphyr/pull/126))

- Whole floats such as `100.0` were being emitted as integers by `YamlEmitter`.
  Whole floats now include a `.0` suffix when emitted to correct this behavior.
  ([+97](https://github.com/saphyr-rs/saphyr/pull/97))

**Changes**:

- `thiserror` was updated to `v2.0.20`.

- `hashlink` was updated to `v0.12.1`.

- Update to [saphyr-parser v0.0.12](https://crates.io/crates/saphyr-parser/0.0.12).


## v0.0.11

**Changes**:

- Update to [saphyr-parser v0.0.11](https://crates.io/crates/saphyr-parser/0.0.11).


## v0.0.10

**Changes**:

- Update to [saphyr-parser v0.0.10](https://crates.io/crates/saphyr-parser/0.0.10).


## v0.0.9

**Breaking Changes**:

- The Minimum Supported Rust Version was updated to v1.85.0.

**Development**:

- `thiserror` was updated to `v2.0.18`.


## v0.0.8

**Upcoming Breaking Changes**:

- The Minimum Supported Rust Version will be updated to v1.85.0 in the next release.

**Development**:

- `ordered-float` was updated to `v5.3.0`.


## v0.0.7

**Changes**:

- Added `no_std` support.

**Breaking Changes**:

- `LoadError` is now a `non_exhaustive` enum.
  This allows adding variants with features without violating the additive nature of
  Cargo features. Consider using a wildcard `_` pattern to exhaustively match on
  `LoadError`.

- `LoadError::Io` is now gated behind the `encoding` feature.
  Previously, `LoadError::Io` was incompatible with `no_std` due to its reliance on
  `std::io::Error`. This error variant would only occur with the `encoding` feature
  enabled; now this is codified.


## v0.0.6

**Fixes**:

- #51: Fix indent when emitting tagged collections.


## v0.0.5

**Breaking Changes**:

- 234c69c9..374d8920: Use `Cow`s for `Tag`s

- Perform parsing of scalars with unknown tags according to the core schema.
  Previously, `!foo 42` would yield a `Scalar::String("42")` because the tag
  wasn't known. It will now yield a `Scalar::Integer(42)`. `!!str 42` will
  still yield a `Scalar::String`.

- Parsing a scalar with an unknown Core Schema tag (e.g.: `!!unknown`) now
  results in a `BadValue` rather than a `String`.

- Expose custom YAML tags as a variant of `Yaml`/`YamlData` objects. The
  biggest pain point for existing users is probably the inclusion of
  `Yaml::Tagged`, which will break existing `match`es on `Yaml`. Details about
  how `saphyr` handles YAML tags can be found on the library documentation.

- Add `into_tagged` as a `LoadableYamlNode` requirement.

**Features**:

- c0e8b8cc and f4ab7330: Add `From` implementations to convert between owned
  and borrowed versions of `Yaml` and `Scalar`.

- `parse_core_schema_fp` for parsing floating point values according to the
  YAML core schema.

- Support for custom tags.

**Fixes**:

- 3bbe4232: No longer parse any capitalization of `inf`, or `infinity` as `f64::INFINITY`

- e88eeae3: Parse `.NaN` as float instead of `NaN`.

- Lower `Cargo.toml`'s `rust-version` to `1.65.0`, as stated in the
  documentation.


## v0.0.4

**Breaking Changes**:

- Allow `Yaml` to borrow from the input.

- All indexing traits now panic if the key is not found or the YAML variant is
  incorrect. This helps in making the behavior of `[]` more consistent across
  all operations.

- Use `Mapping` instead of `Hash` to refer to YAML mappings.

- Use `Sequence` instead of `Array` to refer to YAML sequences.
  Methods to access sequences using `vec` instead of `array` still exist.
  Another method using `sequence` has been added.

- `as_f64` -> `as_floating_point`, `as_i64` -> `as_integer`

- Reworked `Yaml` and `YamlData`
  - They now have a `Value` and a `Representation` variants for scalars.
    `Representation` holds the raw characters from the input (pre-parsing)
    while `Value` holds the parsed value. In `foo: 3`, `Representation` would
    hold `"foo"` and `"3"` (both as strings) while `Value` would hold `"foo"`
    and `3`.
  - The idea behind this is to allow lazy-parsing of scalar nodes and to give
    more control about key duplication detection in mappings (e.g.: is `{ 0xB:
    ~, 11: ~ }` considered a duplicate because `0xB == 11`?).

- Rename `from_str` to `value_from_str` to better highlight it:
  - Doesn't load a YAML document
  - Doesn't always load into a YAML string

- `load_from_*` functions now belong to the `LoadableYamlNode` trait to avoid
  implementing them in each YAML node type. It is now required to import
  `LoadableYamlNode` to use these functions (LSPs should have a fixit for it).

**Features**:

- Add the following convenience methods to the YAML objects:
    - `contains_mapping_key`
    - `as_mapping_get`
    - `as_mapping_get_mut`

- Add many more conversion methods (`as_*`, `as_*_mut`, `into_*`, ...).

- [`ordered-float`](https://docs.rs/ordered-float/latest/ordered_float/struct.OrderedFloat.html)
  is now used to store floating point values in scalars. This allows using floating
  point values in mappings, with the caveats listed in the crate description (#18).
  The `OrderedFloat`s are kept within the `Scalar` object and conversion
  methods do not expose them.

- Add `YamlDataOwned`, an owned version of `YamlData` for when lifetimes are
  not required.

- Add `MarkedYamlOwned`, an owned version of `MarkedYaml` for when lifetimes
  are not required.

- Add `YamlOwned`, an owned version of `Yaml` which corresponds to what `Yaml`
  was prior to this version.


## v0.0.3

Skipping version `v0.0.2` to align this crate's version with that of `saphyr-parser`.

**Breaking Changes**:

- Move `load_from_*` methods out of the `YamlLoader`. Now, `YamlLoader` gained
  a generic parameter. Moving those functions out of it spares having to
  manually specify the generic in `YamlLoader::<Yaml>::load_from_str`.
  Manipulating the `YamlLoader` directly was not common.

- Make `LoadError` `Clone` by storing an `Arc<std::io::Error>` instead of the
  error directly.

**Features**:

- ([#19](https://github.com/Ethiraric/yaml-rust2/pull/19)) `Yaml` now
  implements `IndexMut<usize>` and `IndexMut<&'a str>`. These functions may not
  return a mutable reference to a `BAD_VALUE`. Instead, `index_mut()` will
  panic if either:

* The index is out of range, as per `IndexMut`'s requirements

* The inner `Yaml` variant doesn't match `Yaml::Array` for `usize` or
  `Yaml::Hash` for `&'a str`

- Use cargo features

This allows for more fine-grained control over MSRV and to completely remove
debug code from the library when it is consumed.

The `encoding` feature, governing the `YamlDecoder`, has been enabled by
default. Users of `@davvid`'s fork of `yaml-rust` or of `yaml-rust2` might
already use this. Users of the original `yaml-rust` crate may freely disable
this feature (`cargo <...> --no-default-features`) and lower MSRV to 1.65.0.

- Load with metadata

The `YamlLoader` now supports adding metadata alongside the nodes. For now,
the only one supported is the `Marker`, pointing to the position in the input
stream of the start of the node.

This feature is extensible and should allow (later) to add comments.

**Fixes**:

- 1fc4692: Fix trailing newlines when emitting multiline strings.


# Older `yaml-rust2` changelogs

## v0.8.0

**Breaking Changes**:

- The `encoding` library has been replaced with `encoding_rs`. If you use the
  `trap` of `YamlDecoder`, this change will make your code not compile.
  An additional enum `YamlDecoderTrap` has been added to abstract the
  underlying library and avoid breaking changes in the future. This
  additionally lifts the `encoding` dependency on _your_ project if you were
  using that feature.

* The signature of the function for `YamlDecoderTrap::Call` has changed:

* The `encoding::types::DecoderTrap` has been replaced with `YamlDecoderTrap`.
  ```rust
  // Before, with `encoding::types::DecoderTrap::Call`
  fn(_: &mut encoding::RawDecoder, _: &[u8], _: &mut encoding::StringWriter) -> bool;
  // Now, with `YamlDecoderTrap::Call`
  fn(_: u8, _: u8, _: &[u8], _: &mut String) -> ControlFlow<Cow<'static str>>;
  ```
  Please refer to the `YamlDecoderTrapFn` documentation for more details.

**Features**:

- Tags can now be retained across documents by calling `keep_tags(true)` on a
  `Parser` before loading documents.
  ([#10](https://github.com/Ethiraric/yaml-rust2/issues/10)
  ([+12](https://github.com/Ethiraric/yaml-rust2/pull/12))

- `YamlLoader` structs now have a `documents()` method that returns the parsed
  documents associated with a loader.

- `Parser::new_from_str(&str)` and `YamlLoader::load_from_parser(&Parser)` were added.

**Development**:

- Linguist attributes were added for the `tests/*.rs.inc` files to prevent github from
  classifying them as C++ files.


## v0.7.0

**Features**:

- Multi-line strings are now
  [emitted using block scalars](https://github.com/chyh1990/yaml-rust/pull/136).

- Error messages now contain a byte offset to aid debugging.
  ([#176](https://github.com/chyh1990/yaml-rust/pull/176))

- Yaml now has `or` and `borrowed_or` methods.
  ([#179](https://github.com/chyh1990/yaml-rust/pull/179))

- `Yaml::load_from_bytes()` is now available.
  ([#156](https://github.com/chyh1990/yaml-rust/pull/156))

- The parser and scanner now return Err() instead of calling panic.

**Development**:

- The documentation was updated to include a security note mentioning that
  yaml-rust is safe because it does not interpret types.
  ([#195](https://github.com/chyh1990/yaml-rust/pull/195))

- Updated to quickcheck 1.0.
([#188](https://github.com/chyh1990/yaml-rust/pull/188))

- `hashlink` is [now used](https://github.com/chyh1990/yaml-rust/pull/157)
instead of `linked_hash_map`.


## v0.6.0

**Development**:

- `is_xxx` functions were moved into the private `char_traits` module.

- Benchmarking tools were added.

- Performance was improved.


## v0.5.0

**Changes**:

- The parser now supports tag directives.
  ([#35](https://github.com/chyh1990/yaml-rust/issues/35)

- The `info` field has been exposed via a new `Yaml::info()` API method.
  ([#190](https://github.com/chyh1990/yaml-rust/pull/190))
