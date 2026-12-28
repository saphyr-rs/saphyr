//! YAML serialization helpers.

use alloc::format;
use core::fmt;

use ordered_float::FloatCore;
use thiserror::Error;

use crate::{
    Scalar, char_traits,
    yaml::{Mapping, Yaml},
};

/// An error when emitting YAML.
#[derive(Copy, Clone, Debug, Error)]
pub enum EmitError {
    /// A formatting error.
    #[error("{0}")]
    FmtError(#[from] fmt::Error),
}

/// The YAML serializer.
///
/// ```
/// # use saphyr::{LoadableYamlNode, Yaml, YamlEmitter};
/// let input_string = "a: b\nc: d";
/// let yaml = Yaml::load_from_str(input_string).unwrap();
///
/// let mut output = String::new();
/// YamlEmitter::new(&mut output).dump(&yaml[0]).unwrap();
///
/// assert_eq!(output, r#"---
/// a: b
/// c: d"#);
/// ```
#[allow(clippy::module_name_repetitions)]
pub struct YamlEmitter<'a> {
    writer: &'a mut dyn fmt::Write,
    best_indent: usize,
    compact: bool,
    level: isize,
    multiline: bool,
    quoted_value: bool,
    /// Set when a literal block has just written the line break after its last line, which the
    /// next node must not write again.
    final_line_break: Option<Chomping>,
}

/// The chomping of a literal block that ends with a line break.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Chomping {
    /// Only the final line break is part of the value.
    Clip,
    /// All the trailing line breaks are part of the value, and so would be text after them.
    Keep,
}

/// A convenience alias for emitter functions that may fail without returning a value.
pub type EmitResult = Result<(), EmitError>;

// from serialize::json
fn escape_str(writer: &mut dyn fmt::Write, string: &str) -> Result<(), fmt::Error> {
    writer.write_str("\"")?;

    for char in string.chars() {
        match char {
            '"' => writer.write_str("\\\"")?,
            '\\' => writer.write_str("\\\\")?,
            '\x08' => writer.write_str("\\b")?,
            '\t' => writer.write_str("\\t")?,
            '\n' => writer.write_str("\\n")?,
            '\x0c' => writer.write_str("\\f")?,
            '\r' => writer.write_str("\\r")?,
            // Non-LF line breaks (YAML 1.2.2, 5.4) would be folded if written raw.
            '\u{0085}' => writer.write_str("\\N")?,
            '\u{2028}' => writer.write_str("\\L")?,
            '\u{2029}' => writer.write_str("\\P")?,
            // Remaining control characters and non-`c-printable` characters
            // (C1 controls, U+FFFE, U+FFFF) cannot appear raw (YAML 1.2.2, 5.1).
            char if matches!(char, '\x00'..='\x1f' | '\x7f')
                || !char_traits::is_printable(char) =>
            {
                write!(writer, "\\u{:04x}", char as u32)?;
            }
            char => writer.write_char(char)?,
        }
    }

    writer.write_str("\"")?;
    Ok(())
}

/// Write `v` as a single-line YAML single-quoted scalar, doubling embedded single quotes.
fn escape_single_quoted(writer: &mut dyn fmt::Write, string: &str) -> Result<(), fmt::Error> {
    writer.write_str("'")?;
    let mut start = 0;
    for (i, _) in string.match_indices('\'') {
        if start < i {
            writer.write_str(&string[start..i])?;
        }
        writer.write_str("''")?;
        start = i + 1;
    }
    if start < string.len() {
        writer.write_str(&string[start..])?;
    }
    writer.write_str("'")?;
    Ok(())
}

/// Whether `string` can be written verbatim on a single line inside YAML single quotes.
///
/// Line breaks (`\n`, `\r`, U+0085, U+2028, U+2029) may be folded by YAML parsers, and
/// non-printable characters cannot be escaped in single-quoted scalars.
fn can_emit_single_quoted(string: &str) -> bool {
    char_traits::is_valid_single_quoted_scalar(string)
}

/// Whether `s` can be written faithfully by [`YamlEmitter::emit_literal_block`].
///
/// Strings made solely of newlines (or empty) have no content line, and non-printable characters,
/// BOMs, or non-LF line breaks cannot portably round-trip through a literal block scalar.
fn can_emit_literal_block(string: &str) -> bool {
    !string.trim_start_matches('\n').is_empty()
        && char_traits::is_valid_literal_block_scalar(string)
}

/// Whether the value of a plain scalar can be written verbatim on a single line.
///
/// A line break in the value comes from an empty line in the input, so it would not be read back as
/// a line break. A document marker is only text if it is indented, which the root node is not.
fn can_emit_plain(string: &str) -> bool {
    !string.contains('\n') && !has_document_marker_line(string)
}

impl<'a> YamlEmitter<'a> {
    /// Create a new emitter serializing into `writer`.
    pub fn new(writer: &'a mut dyn fmt::Write) -> Self {
        YamlEmitter {
            writer,
            best_indent: 2,
            compact: true,
            level: -1,
            multiline: false,
            quoted_value: false,
            final_line_break: None,
        }
    }

    /// Set 'compact inline notation' on or off, as described for block
    /// [sequences](http://www.yaml.org/spec/1.2/spec.html#id2797382)
    /// and
    /// [mappings](http://www.yaml.org/spec/1.2/spec.html#id2798057).
    ///
    /// In this form, blocks cannot have any properties (such as anchors
    /// or tags), which should be OK, because this emitter doesn't
    /// (currently) emit those anyways.
    ///
    /// TODO(ethiraric, 2024/04/02): We can support those now.
    pub fn compact(&mut self, compact: bool) {
        self.compact = compact;
    }

    /// Determine if this emitter is using 'compact inline notation'.
    #[must_use]
    pub fn is_compact(&self) -> bool {
        self.compact
    }

    /// Render strings containing multiple lines in [literal style].
    ///
    /// # Examples
    ///
    /// ```rust
    /// use saphyr::{LoadableYamlNode, Yaml, YamlEmitter};
    ///
    /// let input = r#"{foo: "bar!\nbar!", baz: 42}"#;
    /// let parsed = Yaml::load_from_str(input).unwrap();
    /// eprintln!("{:?}", parsed);
    ///
    /// let mut output = String::new();
    /// let mut emitter = YamlEmitter::new(&mut output);
    /// emitter.multiline(true);
    /// emitter.dump(&parsed[0]).unwrap();
    /// assert_eq!(output.as_str(), "\
    /// ---
    /// foo: |-
    ///   bar!
    ///   bar!
    /// baz: 42");
    /// ```
    ///
    /// [literal style]: https://yaml.org/spec/1.2/spec.html#id2795688
    pub fn multiline(&mut self, multiline: bool) {
        self.multiline = multiline;
    }

    /// Determine if this emitter will emit multiline strings when appropriate.
    #[must_use]
    pub fn is_multiline(&self) -> bool {
        self.multiline
    }

    /// Quote semantic string values with double quotes.
    ///
    /// This option applies to root strings, sequence items, tagged strings, and mapping values.
    /// It does not apply to mapping keys or explicit [`Yaml::Representation`] nodes. It takes
    /// precedence over [`Self::multiline`].
    pub fn quoted_value(&mut self, quoted_value: bool) {
        self.quoted_value = quoted_value;
    }

    /// Determine if this emitter quotes semantic string values.
    #[must_use]
    pub fn is_quoted_value(&self) -> bool {
        self.quoted_value
    }

    /// Dump Yaml to an output stream.
    /// # Errors
    /// Returns `EmitError` when an error occurs.
    pub fn dump(&mut self, doc: &Yaml) -> EmitResult {
        // write DocumentStart
        writeln!(self.writer, "---")?;
        self.level = -1;
        self.final_line_break = None;
        self.emit_node(doc)?;
        if self.final_line_break == Some(Chomping::Keep) {
            // Text after the block would be part of it, so end the document.
            self.writer.write_str("...")?;
        }
        Ok(())
    }

    /// Start a new line, unless a literal block has just written its final line break.
    fn write_line_break(&mut self) -> EmitResult {
        if self.final_line_break.take().is_none() {
            writeln!(self.writer)?;
        }
        Ok(())
    }

    fn write_indent(&mut self) -> EmitResult {
        if self.level <= 0 {
            return Ok(());
        }
        for _ in 0..self.level {
            for _ in 0..self.best_indent {
                write!(self.writer, " ")?;
            }
        }
        Ok(())
    }

    fn emit_node(&mut self, node: &Yaml) -> EmitResult {
        self.emit_node_with_options(node, true, self.quoted_value)
    }

    fn emit_node_with_options(
        &mut self,
        node: &Yaml,
        allow_block: bool,
        quoted_value: bool,
    ) -> EmitResult {
        match *node {
            Yaml::Sequence(ref v) => self.emit_sequence(v, quoted_value),
            Yaml::Mapping(ref h) => self.emit_mapping(h, quoted_value),
            Yaml::Value(Scalar::String(ref v)) => {
                if quoted_value {
                    escape_str(self.writer, v)?;
                } else if allow_block && self.should_emit_string_as_block(v) {
                    self.emit_literal_block(v)?;
                } else if need_quotes(v) {
                    escape_str(self.writer, v)?;
                } else {
                    write!(self.writer, "{v}")?;
                }
                Ok(())
            }
            Yaml::Value(Scalar::Boolean(v)) => {
                if v {
                    self.writer.write_str("true")?;
                } else {
                    self.writer.write_str("false")?;
                }
                Ok(())
            }
            Yaml::Value(Scalar::Integer(v)) => Ok(write!(self.writer, "{v}")?),
            Yaml::Value(Scalar::FloatingPoint(ref v)) if v.is_nan() => {
                Ok(write!(self.writer, ".nan")?)
            }
            Yaml::Value(Scalar::FloatingPoint(ref v)) if v.is_infinite() => Ok(write!(
                self.writer,
                "{}.inf",
                if v.is_sign_negative() { "-" } else { "" }
            )?),
            Yaml::Value(Scalar::FloatingPoint(ref v)) => Ok(write!(
                self.writer,
                "{v}{}",
                if v.fract() == 0.0 { ".0" } else { "" }
            )?),
            Yaml::Value(Scalar::Null) | Yaml::BadValue => Ok(write!(self.writer, "~")?),
            Yaml::Representation(ref v, style, ref tag) => {
                if let Some(tag) = tag {
                    write!(self.writer, "{} ", WrittenTag(tag))?;
                }
                match style {
                    saphyr_parser::ScalarStyle::Plain => {
                        if can_emit_plain(v) {
                            write!(self.writer, "{v}")?;
                        } else {
                            escape_str(self.writer, v)?;
                        }
                    }
                    saphyr_parser::ScalarStyle::SingleQuoted => {
                        if can_emit_single_quoted(v) {
                            escape_single_quoted(self.writer, v)?;
                        } else {
                            escape_str(self.writer, v)?;
                        }
                    }
                    saphyr_parser::ScalarStyle::DoubleQuoted => escape_str(self.writer, v)?,
                    saphyr_parser::ScalarStyle::Literal | saphyr_parser::ScalarStyle::Folded => {
                        if allow_block && can_emit_literal_block(v) {
                            self.emit_literal_block(v)?;
                        } else {
                            escape_str(self.writer, v)?;
                        }
                    }
                }
                Ok(())
            }
            Yaml::Tagged(ref tag, ref node) => {
                write!(self.writer, "{} ", WrittenTag(tag))?;
                // We need to insert a newline after the tag in the following cases:
                //   - We have a non-empty sequence or mapping. `emit_sequence` and `emit_mapping`
                //     do not add that extra newline at the beginning.
                //       foo: !tag {} // OK
                //       ---
                //       foo: !tag [] // OK
                //       ---
                //       foo: !tag bar: baz // KO
                //       ---
                //       foo: !tag // OK
                //         bar: baz
                //       ---
                //       foo: !tag - a // OK
                //       ---
                //       foo: !tag - a // KO
                //         - b
                //       ---
                //       foo: !tag // OK
                //         - a
                //         - b
                if node.is_non_empty_collection() {
                    self.level += 1;
                    writeln!(self.writer)?;
                    self.write_indent()?;
                    self.level -= 1;
                }
                self.emit_node_with_options(node.as_ref(), allow_block, quoted_value)
            }
            // XXX(chenyh) Alias
            Yaml::Alias(_) => Ok(()),
        }
    }

    fn emit_literal_block(&mut self, string: &str) -> EmitResult {
        let needs_indent_indicator = string.trim_start_matches('\n').starts_with([' ', '\t']);
        let trailing_line_breaks = string.len() - string.trim_end_matches('\n').len();
        // Clip chomping keeps one final line break, keep chomping keeps all of them.
        let keep = trailing_line_breaks > 1;
        let header = if keep {
            "|+"
        } else if trailing_line_breaks == 1 {
            "|"
        } else {
            "|-"
        };
        if needs_indent_indicator {
            self.writer
                .write_str(&format!("|{}{}", self.best_indent, &header[1..]))?;
        } else {
            self.writer.write_str(header)?;
        }

        let previous_level = self.level;
        self.level += 1;
        if self.level == 0 && (needs_indent_indicator || has_document_marker_line(string)) {
            // At root, write_indent() emits none; |2 needs two spaces to preserve
            // leading scalar whitespace, and a line starting with `---` or `...` would end
            // the document.
            self.level = 1;
        }
        // lines() will omit the last line if it is empty.
        for line in string.lines() {
            writeln!(self.writer)?;
            self.write_indent()?;
            // It's literal text, so don't escape special chars.
            self.writer.write_str(line)?;
        }
        if trailing_line_breaks > 0 {
            // The final line break is part of the value. Write it here, since no node follows
            // the block at the end of the document.
            writeln!(self.writer)?;
            self.final_line_break = Some(if keep { Chomping::Keep } else { Chomping::Clip });
        }
        self.level = previous_level;
        Ok(())
    }

    fn emit_sequence(&mut self, value: &[Yaml], quoted_value: bool) -> EmitResult {
        if value.is_empty() {
            write!(self.writer, "[]")?;
        } else {
            self.level += 1;
            for (cnt, x) in value.iter().enumerate() {
                if cnt > 0 {
                    self.write_line_break()?;
                    self.write_indent()?;
                }
                write!(self.writer, "-")?;
                self.emit_val(true, x, quoted_value)?;
            }
            self.level -= 1;
        }
        Ok(())
    }

    fn emit_mapping(&mut self, mapping: &Mapping, quoted_value: bool) -> EmitResult {
        if mapping.is_empty() {
            self.writer.write_str("{}")?;
        } else {
            self.level += 1;
            for (cnt, (k, v)) in mapping.iter().enumerate() {
                let complex_key = is_collection(k) || is_long_key(k);
                if cnt > 0 {
                    self.write_line_break()?;
                    self.write_indent()?;
                }
                if complex_key {
                    write!(self.writer, "?")?;
                    self.emit_val(true, k, false)?;
                    self.write_line_break()?;
                    self.write_indent()?;
                    write!(self.writer, ":")?;
                    self.emit_val(true, v, quoted_value)?;
                } else {
                    // A literal block cannot be used as an implicit key, so multiline keys are
                    // always written as quoted strings.
                    self.emit_node_with_options(k, false, false)?;
                    write!(self.writer, ":")?;
                    self.emit_val(false, v, quoted_value)?;
                }
            }
            self.level -= 1;
        }
        Ok(())
    }

    /// Emit a yaml as a hash or array value: i.e., which should appear
    /// following a ":" or "-", either after a space, or on a new line.
    /// If `inline` is true, then the preceding characters are distinct
    /// and short enough to respect the compact flag.
    fn emit_val(&mut self, inline: bool, val: &Yaml, quoted_value: bool) -> EmitResult {
        match *val {
            Yaml::Sequence(ref v) => {
                if (inline && self.compact) || v.is_empty() {
                    write!(self.writer, " ")?;
                } else {
                    writeln!(self.writer)?;
                    self.level += 1;
                    self.write_indent()?;
                    self.level -= 1;
                }
                self.emit_sequence(v, quoted_value)
            }
            Yaml::Mapping(ref h) => {
                if (inline && self.compact) || h.is_empty() {
                    write!(self.writer, " ")?;
                } else {
                    writeln!(self.writer)?;
                    self.level += 1;
                    self.write_indent()?;
                    self.level -= 1;
                }
                self.emit_mapping(h, quoted_value)
            }
            _ => {
                write!(self.writer, " ")?;
                self.emit_node_with_options(val, true, quoted_value)
            }
        }
    }

    /// Check whether the string should be emitted as a literal block.
    ///
    /// This takes into account the [`multiline`] option and whether the string contains
    /// newlines. A string made only of newlines has no line of text, so it is quoted.
    ///
    /// [`multiline`]: Self::multiline.
    #[must_use]
    fn should_emit_string_as_block(&self, string: &str) -> bool {
        self.multiline && string.contains('\n') && can_emit_literal_block(string)
    }
}

/// Check whether a line of the string would be a document marker (`---` or `...` followed by a
/// space, a tab or the end of the line) if it were written without indentation.
fn has_document_marker_line(string: &str) -> bool {
    let is_marker = |start: usize| {
        let line = &string.as_bytes()[start..];
        (line.starts_with(b"---") || line.starts_with(b"..."))
            && matches!(line.get(3), None | Some(b' ' | b'\t' | b'\n'))
    };
    // Most strings contain neither "\n---" nor "\n...", which `contains` finds out quickly.
    is_marker(0)
        || ["\n---", "\n..."].into_iter().any(|marker| {
            string.contains(marker) && string.match_indices(marker).any(|(i, _)| is_marker(i + 1))
        })
}

/// Whether `node` is a mapping or a sequence, tagged or not.
///
/// Such keys are written in explicit form (`? key`): the emitter writes them in block style, which
/// cannot be used for an implicit key.
fn is_collection(node: &Yaml) -> bool {
    match node {
        Yaml::Mapping(_) | Yaml::Sequence(_) => true,
        Yaml::Tagged(_, node) => is_collection(node),
        _ => false,
    }
}

/// Keys longer than this cannot be written as implicit keys.
///
/// [YAML 1.2.2 §8.2.2 "Block Mappings"](https://yaml.org/spec/1.2.2/#822-block-mappings): when
/// the `?` indicator is omitted, the parser has to see past the implicit key to find the `:` that
/// ends it, so such keys are limited to a single line and "must not span more than 1024 Unicode
/// characters". Longer keys are written in explicit form instead.
const MAX_IMPLICIT_KEY_LEN: usize = 1024;

/// Whether `key` is too long to be written as an implicit key.
///
/// This function takes tag length into account when calculating the key length.
/// Mapping and sequence keys are handled separately by the caller.
fn is_long_key(key: &Yaml) -> bool {
    match key {
        Yaml::Value(Scalar::String(s)) => written_len(s) > MAX_IMPLICIT_KEY_LEN,
        Yaml::Tagged(tag, node) => {
            let node_width = match node.as_ref() {
                Yaml::Value(Scalar::String(string)) => written_len(string),
                Yaml::Value(Scalar::Integer(value)) => i64_len(*value),
                Yaml::Value(Scalar::FloatingPoint(value)) => f64_len(value.into_inner()),
                Yaml::Value(Scalar::Boolean(true)) => 4,
                Yaml::Value(Scalar::Boolean(false)) => 5,
                Yaml::Value(Scalar::Null) | Yaml::BadValue => 1, // ~
                _ => 0, // Tagged collection keys are not handled here.
            };
            tag_len(tag) + 1 + node_width > MAX_IMPLICIT_KEY_LEN
        }
        Yaml::Representation(s, style, tag) => {
            let tag_width = tag.as_ref().map_or(0, |tag| tag_len(tag) + 1);
            let scalar_width = match *style {
                saphyr_parser::ScalarStyle::Plain if can_emit_plain(s) => s.len(),
                saphyr_parser::ScalarStyle::SingleQuoted if can_emit_single_quoted(s) => {
                    if s.len() > MAX_IMPLICIT_KEY_LEN {
                        s.len()
                    } else {
                        2 + s.len() + s.bytes().filter(|&b| b == b'\'').count()
                    }
                }
                saphyr_parser::ScalarStyle::Plain
                | saphyr_parser::ScalarStyle::SingleQuoted
                | saphyr_parser::ScalarStyle::DoubleQuoted
                | saphyr_parser::ScalarStyle::Literal
                | saphyr_parser::ScalarStyle::Folded => escaped_str_len(s),
            };
            scalar_width + tag_width > MAX_IMPLICIT_KEY_LEN
        }
        _ => false,
    }
}

/// Length of `tag` once written by [`WrittenTag`].
fn tag_len(tag: &saphyr_parser::Tag) -> usize {
    format!("{}", WrittenTag(tag)).len()
}

/// The YAML core schema prefix, written with the secondary tag handle `!!`.
const CORE_SCHEMA_PREFIX: &str = "tag:yaml.org,2002:";

/// Writes a tag in a form that the parser reads back as the same tag.
///
/// The parser does not keep the handle the tag was written with. It resolves `!!` and the handles
/// declared with `%TAG` to their prefix (`!!str` is stored as `tag:yaml.org,2002:` + `str`), keeps
/// only the primary handle `!` as is, stores verbatim tags (`!<tag:example.com,2000:x>`) and the
/// non-specific tag `!` with an empty handle, and decodes `%XX` escapes in the suffix. The
/// [`fmt::Display`] implementation of [`Tag`](saphyr_parser::Tag) writes `handle!suffix`, which
/// is only valid YAML for the primary handle.
struct WrittenTag<'a>(&'a saphyr_parser::Tag);

impl fmt::Display for WrittenTag<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let saphyr_parser::Tag { handle, suffix } = self.0;
        if handle.is_empty() && suffix == "!" {
            // The non-specific tag `!`.
            f.write_str("!")
        } else if handle == "!" {
            f.write_str("!")?;
            write_uri_escaped(f, suffix, true)
        } else if (handle == CORE_SCHEMA_PREFIX || handle == "!!") && !suffix.is_empty() {
            // `!!` alone is not a tag, so an empty suffix goes out as a verbatim tag.
            f.write_str("!!")?;
            write_uri_escaped(f, suffix, true)
        } else if handle == "!!" {
            f.write_str("!<")?;
            write_uri_escaped(f, CORE_SCHEMA_PREFIX, false)?;
            f.write_str(">")
        } else {
            f.write_str("!<")?;
            write_uri_escaped(f, handle, false)?;
            write_uri_escaped(f, suffix, false)?;
            f.write_str(">")
        }
    }
}

/// Write `s` as the characters of a tag, escaping the others as `%XX` UTF-8 bytes.
///
/// A verbatim tag may hold any URI character ([YAML 1.2.2 §6.9.1 "Node
/// Tags"](https://yaml.org/spec/1.2.2/#691-node-tags)). The suffix of a tag shorthand may not hold
/// `!` or the flow indicators `,[]{}` either. `%` is always escaped: the parser decodes escapes.
fn write_uri_escaped(f: &mut fmt::Formatter<'_>, string: &str, shorthand: bool) -> fmt::Result {
    for char in string.chars() {
        let allowed = match char {
            '0'..='9'
            | 'a'..='z'
            | 'A'..='Z'
            | '-'
            | '#'
            | ';'
            | '/'
            | '?'
            | ':'
            | '@'
            | '&'
            | '='
            | '+'
            | '$'
            | '_'
            | '.'
            | '~'
            | '*'
            | '\''
            | '('
            | ')' => true,
            '!' | ',' | '[' | ']' => !shorthand,
            _ => false,
        };
        if allowed {
            fmt::Write::write_char(f, char)?;
        } else {
            let mut buf = [0u8; 4];
            for byte in char.encode_utf8(&mut buf).bytes() {
                write!(f, "%{byte:02X}")?;
            }
        }
    }
    Ok(())
}

/// Length of an i64 `value` when written to a string.
#[inline]
fn i64_len(value: i64) -> usize {
    let digits = value.unsigned_abs().checked_ilog10().unwrap_or(0) as usize + 1;
    digits + usize::from(value < 0) // "-" sign
}

/// Length of an f64 `value` when written to a string.
#[inline]
fn f64_len(value: f64) -> usize {
    if value.is_nan() {
        4 // .nan
    } else if value.is_infinite() {
        if value.is_sign_negative() {
            5 // -.inf
        } else {
            4 // .inf
        }
    } else if value.fract() == 0.0 {
        // TODO: rework this to eliminate any chance of truncation.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let abs_value = value.abs() as u64;
        let digits = abs_value.checked_ilog10().unwrap_or(0) as usize + 1;
        digits + 2 + usize::from(value.is_sign_negative()) // trailing ".0" and "-" sign
    } else {
        // TODO: calculate the float's length without allocating a string.
        format!("{value}").len()
    }
}

/// Length of `string` once written as a scalar.
///
/// A string that can stay plain is written verbatim. Otherwise it is written
/// double-quoted and escaped, which is never shorter, so the escaped length is the one
/// that decides.
fn written_len(string: &str) -> usize {
    if string.len() > MAX_IMPLICIT_KEY_LEN || !need_quotes(string) {
        return string.len();
    }
    escaped_str_len(string)
}

/// Length of `string` once written by [`escape_str`], short-circuiting if `string`
/// already exceeds [`MAX_IMPLICIT_KEY_LEN`].
fn escaped_str_len(string: &str) -> usize {
    if string.len() > MAX_IMPLICIT_KEY_LEN {
        return string.len();
    }
    2 + string.chars().map(escaped_len).sum::<usize>()
}

/// Length of one character of a double-quoted scalar once escaped, mirroring [`escape_str`].
fn escaped_len(char: char) -> usize {
    match char {
        '"' | '\\' | '\x08' | '\t' | '\n' | '\x0c' | '\r' | '\u{0085}' | '\u{2028}'
        | '\u{2029}' => 2,
        char if matches!(char, '\x00'..='\x1f' | '\x7f') || !char_traits::is_printable(char) => 6,
        char => char.len_utf8(),
    }
}

/// Check if the string requires quoting.
/// Strings starting with any of the following characters must be quoted.
/// :, &, *, ?, |, -, <, >, =, !, %, @
/// Strings containing any of the following characters must be quoted.
/// {, }, \[, t \], ,, #, `
///
/// If the string contains any of the following control characters, it must be escaped with double quotes:
/// \0, \x01, \x02, \x03, \x04, \x05, \x06, \a, \b, \t, \n, \v, \f, \r, \x0e, \x0f, \x10, \x11, \x12, \x13, \x14, \x15, \x16, \x17, \x18, \x19, \x1a, \e, \x1c, \x1d, \x1e, \x1f, \N, \_, \L, \P
///
/// Finally, there are other cases when the strings must be quoted, no matter if you're using single or double quotes:
/// * When the string is true or false (otherwise, it would be treated as a boolean value);
/// * When the string is null or ~ (otherwise, it would be considered as a null value);
/// * When the string looks like a number, such as integers (e.g. 2, 14, etc.), floats (e.g. 2.6, 14.9) and exponential numbers (e.g. 12e7, etc.) (otherwise, it would be treated as a numeric value);
/// * When the string looks like a date (e.g. 2014-12-31) (otherwise it would be automatically converted into a Unix timestamp).
#[allow(clippy::doc_markdown)]
fn need_quotes(string: &str) -> bool {
    fn need_quotes_spaces(string: &str) -> bool {
        string.starts_with(' ') || string.ends_with(' ')
    }

    string.is_empty()
        || need_quotes_spaces(string)
        // Non-`c-printable` characters cannot appear raw, and non-LF line
        // breaks would be folded in a plain scalar (YAML 1.2.2, 5.1/5.4).
        || string
            .chars()
            .any(|char| !char_traits::is_printable(char) || char_traits::is_yaml_line_break(char))
        || string.starts_with(|character: char| {
            matches!(
                character,
                '&' | '*' | '?' | '|' | '-' | '<' | '>' | '=' | '!' | '%' | '@'
            )
        })
        || string.contains(|character: char| {
            matches!(
                character,
                '\0'..='\x1f'
                    | ':'
                    | '{'
                    | '}'
                    | '['
                    | ']'
                    | ','
                    | '#'
                    | '`'
                    | '\"'
                    | '\''
                    | '\\'
                    | '\x7f'
                    | '\u{feff}'
            )
        })
        || [
            // http://yaml.org/type/bool.html
            // Note: 'y', 'Y', 'n', 'N', is not quoted deliberately, as in libyaml. PyYAML also parse
            // them as string, not booleans, although it is violating the YAML 1.1 specification.
            // See https://github.com/dtolnay/serde-yaml/pull/83#discussion_r152628088.
            "yes", "Yes", "YES", "no", "No", "NO", "True", "TRUE", "true", "False", "FALSE",
            "false", "on", "On", "ON", "off", "Off", "OFF",
            // http://yaml.org/type/null.html
            "null", "Null", "NULL", "~",
        ]
        .contains(&string)
        || string.starts_with('.')
        || string.starts_with("+.")
        || string.starts_with("0x")
        || string.starts_with("0o")
        || string.parse::<i64>().is_ok()
        || string.parse::<f64>().is_ok()
}

#[cfg(test)]
mod test {
    use alloc::{string::String, vec::Vec};
    use core::fmt;

    use crate::{LoadableYamlNode, Yaml, YamlEmitter};

    #[test]
    fn test_literal_block_header_single_write() {
        #[derive(Default)]
        struct RecordingWriter {
            writes: Vec<String>,
        }

        impl fmt::Write for RecordingWriter {
            fn write_str(&mut self, string: &str) -> fmt::Result {
                self.writes.push(string.into());
                Ok(())
            }
        }

        for (value, header) in [
            ("first\nsecond\n", "|"),
            ("first\nsecond", "|-"),
            (" first\nsecond\n", "|2"),
            (" first\nsecond", "|2-"),
            ("\n first\nsecond", "|2-"),
            ("\tfirst\nsecond\n", "|2"),
            ("first\n\n", "|+"),
            ("\n first\n\n", "|2+"),
        ] {
            let mut writer = RecordingWriter::default();
            YamlEmitter::new(&mut writer)
                .emit_literal_block(value)
                .unwrap();
            assert_eq!(writer.writes[0], header);
            assert_eq!(writer.writes[1], "\n");
        }
    }

    #[test]
    fn test_control_characters_are_quoted() {
        // Plain scalars cannot hold these characters (YAML 1.2, c-printable),
        // so they must be emitted as escapes inside double quotes.
        for (input, expected) in [
            ("a\x07b", "\"a\\u0007b\""),
            ("a\x08b", "\"a\\bb\""),
            ("a\x0bb", "\"a\\u000bb\""),
            ("a\x0cb", "\"a\\fb\""),
            ("a\x1bb", "\"a\\u001bb\""),
            ("a\x7fb", "\"a\\u007fb\""),
            // BOMs inside documents may only appear within quoted scalars (YAML 1.2.2, 5.2)
            ("a\u{feff}b", "\"a\u{feff}b\""),
            // Non-LF line breaks are folded by other parsers in plain scalars
            // (YAML 1.2.2, 5.4), so they must be escaped in double quotes.
            ("a\u{0085}b", "\"a\\Nb\""),
            ("a\u{2028}b", "\"a\\Lb\""),
            ("a\u{2029}b", "\"a\\Pb\""),
            // C1 controls and noncharacters are not `c-printable`
            // (YAML 1.2.2, 5.1) and are rejected raw by other parsers.
            ("a\u{0080}b", "\"a\\u0080b\""),
            ("a\u{009f}b", "\"a\\u009fb\""),
            ("a\u{fffe}b", "\"a\\ufffeb\""),
            ("a\u{ffff}b", "\"a\\uffffb\""),
        ] {
            let yaml = Yaml::Value(crate::Scalar::String(input.into()));
            let mut output = String::new();
            YamlEmitter::new(&mut output).dump(&yaml).unwrap();
            assert_eq!(output, alloc::format!("---\n{expected}"), "input {input:?}");
            assert_eq!(
                Yaml::load_from_str(&output).unwrap()[0],
                yaml,
                "input {input:?}"
            );
        }
    }

    #[test]
    fn test_multiline() {
        let input = r#"{foo: "bar!\nbar!", baz: 42}"#;
        let parsed = Yaml::load_from_str(input).unwrap();
        let mut output = String::new();
        let mut emitter = YamlEmitter::new(&mut output);
        emitter.multiline(true);
        emitter.dump(&parsed[0]).unwrap();
    }

    #[test]
    fn test_numeric_key_len() {
        for value in [0, 1, 9, 10, i64::MAX, -1, -9, -10, i64::MIN] {
            assert_eq!(
                super::i64_len(value),
                alloc::format!("{value}").len(),
                "i64_len({value})"
            );
        }

        for (value, expected) in [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (1.0, "1.0"),
            (-1.0, "-1.0"),
            (9.0, "9.0"),
            (10.0, "10.0"),
            (-10.0, "-10.0"),
            (1.5, "1.5"),
            (-1.5, "-1.5"),
            (f64::NAN, ".nan"),
            (f64::INFINITY, ".inf"),
            (f64::NEG_INFINITY, "-.inf"),
        ] {
            assert_eq!(super::f64_len(value), expected.len(), "f64_len({value:?})");
        }
    }
}
