//! YAML 1.2 schemas.
//!
//! A YAML schema combines a set of tags with a mechanism for resolving non-specific tags.
//! This module implements the schemas recommended by the [YAML 1.2.2 specification, chapter
//! 10](https://yaml.org/spec/1.2.2/#chapter-10-recommended-schemas):
//!
//! - [`FailsafeSchema`]: only `!!str`, `!!seq` and `!!map` are supported. Every scalar is a
//!   string.
//! - [`JsonSchema`]: the JSON-compatible subset of the core schema (`!!null`, `!!bool`, `!!int`,
//!   `!!float`, `!!str`, `!!seq`, `!!map`) with strict JSON syntax rules.
//! - [`CoreSchema`]: the default YAML 1.2 core schema. This matches the historical behavior of
//!   `saphyr`.
//!
//! Custom schemas can be implemented with the [`Schema`] trait and passed to
//! [`LoadableYamlNode::load_from_str_with_schema`](crate::LoadableYamlNode::load_from_str_with_schema)
//! or [`YamlLoader`](crate::YamlLoader).
//!
//! # Examples
//!
//! ```
//! use saphyr::{JsonSchema, LoadableYamlNode, Scalar, Yaml};
//!
//! let docs = Yaml::load_from_str_with_schema("null", JsonSchema).unwrap();
//! assert_eq!(docs, vec![Yaml::Value(Scalar::Null)]);
//!
//! // Plain scalars that do not match a JSON type are unresolved under the JSON schema.
//! let docs = Yaml::load_from_str_with_schema("hello", JsonSchema).unwrap();
//! assert_eq!(docs, vec![Yaml::BadValue]);
//!
//! // Quoted scalars are always strings.
//! let docs = Yaml::load_from_str_with_schema("'hello'", JsonSchema).unwrap();
//! assert_eq!(docs, vec![Yaml::Value(Scalar::String("hello".into()))]);
//! ```

use alloc::borrow::Cow;

use ordered_float::OrderedFloat;
use saphyr_parser::{ScalarStyle, Tag};

use crate::{Scalar, scalar::parse_core_schema_scalar};

/// The result of resolving a scalar with a [`Schema`].
///
/// Most schemas can simply return [`Option<Scalar>`] from [`Schema::resolve_scalar`]; this enum
/// is used by [`Schema::resolve_scalar_with_tag`] to distinguish between a tag consumed by the
/// schema and an unrecognized tag that must be preserved in a `Tagged` node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScalarResolution<'input> {
    /// The scalar resolved to a value and the schema handled (or there was no) explicit tag.
    Value(Scalar<'input>),
    /// The explicit tag was not handled by the schema. Wrap the resolved scalar in a `Tagged`
    /// node using the original tag.
    Tagged(Scalar<'input>),
    /// The scalar could not be resolved and should be represented as `BadValue`.
    Unresolved,
}

impl<'input> ScalarResolution<'input> {
    /// Return the resolved scalar if resolution succeeded, regardless of whether its tag should
    /// be preserved.
    #[must_use]
    pub fn into_scalar(self) -> Option<Scalar<'input>> {
        match self {
            Self::Value(scalar) | Self::Tagged(scalar) => Some(scalar),
            Self::Unresolved => None,
        }
    }
}

/// A YAML schema, used to resolve scalar representations into [`Scalar`] values.
///
/// Implementors only need to provide [`Schema::resolve_scalar`]. By default, core schema tags
/// (`!!str`, `!!int`, ...) are passed to the schema while user-defined tags are preserved in a
/// `Tagged` node around the resolution of the untagged scalar. Override [`Schema::handles_tag`]
/// to handle additional tags, or [`Schema::resolve_scalar_with_tag`] for full control over tag
/// preservation.
///
/// # Examples
///
/// A custom schema resolving `yes`/`no` to booleans:
///
/// ```
/// use std::borrow::Cow;
///
/// use saphyr::{LoadableYamlNode, Scalar, ScalarStyle, Schema, Tag, Yaml};
///
/// struct YesNoSchema;
///
/// impl Schema for YesNoSchema {
///     fn resolve_scalar<'input>(
///         &self,
///         value: Cow<'input, str>,
///         style: ScalarStyle,
///         _tag: Option<&Tag>,
///     ) -> Option<Scalar<'input>> {
///         if style != ScalarStyle::Plain {
///             return Some(Scalar::String(value));
///         }
///         match value.as_ref() {
///             "yes" => Some(Scalar::Boolean(true)),
///             "no" => Some(Scalar::Boolean(false)),
///             _ => Some(Scalar::String(value)),
///         }
///     }
/// }
///
/// let docs = Yaml::load_from_str_with_schema("[yes, no, yes]", YesNoSchema).unwrap();
/// let seq = docs[0].as_sequence().unwrap();
/// assert_eq!(seq[0].as_bool(), Some(true));
/// assert_eq!(seq[1].as_bool(), Some(false));
/// assert_eq!(seq[2].as_bool(), Some(true));
/// ```
pub trait Schema {
    /// Resolve a scalar node according to this schema.
    ///
    /// `value` is the scalar's text, `style` is its presentation style, and `tag` is the
    /// explicit tag if one was present (and [`Self::handles_tag`] returned `true`, or for
    /// untagged nodes).
    ///
    /// Returning `None` results in a `BadValue` node.
    fn resolve_scalar<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> Option<Scalar<'input>>;

    /// Return whether this schema handles the given explicit tag.
    ///
    /// Tags for which this returns `false` are not passed to [`Self::resolve_scalar`]. Instead,
    /// the scalar is resolved as if it had no tag and is then wrapped in a `Tagged` node with
    /// the original tag. By default, core schema tags are handled and user-defined tags are
    /// preserved.
    fn handles_tag(&self, tag: &Tag) -> bool {
        tag.is_yaml_core_schema()
    }

    /// Resolve a scalar node, including deciding how to handle its tag.
    ///
    /// The default implementation delegates to [`Self::handles_tag`] and [`Self::resolve_scalar`].
    /// Override this if a schema needs to preserve a tag while still influencing how the tagged
    /// scalar is resolved.
    fn resolve_scalar_with_tag<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> ScalarResolution<'input> {
        match tag {
            Some(tag) if !self.handles_tag(tag) => match self.resolve_scalar(value, style, None) {
                Some(scalar) => ScalarResolution::Tagged(scalar),
                None => ScalarResolution::Unresolved,
            },
            _ => match self.resolve_scalar(value, style, tag) {
                Some(scalar) => ScalarResolution::Value(scalar),
                None => ScalarResolution::Unresolved,
            },
        }
    }
}

impl<T: Schema + ?Sized> Schema for &T {
    fn resolve_scalar<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> Option<Scalar<'input>> {
        (*self).resolve_scalar(value, style, tag)
    }

    fn handles_tag(&self, tag: &Tag) -> bool {
        (*self).handles_tag(tag)
    }

    fn resolve_scalar_with_tag<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> ScalarResolution<'input> {
        (*self).resolve_scalar_with_tag(value, style, tag)
    }
}

impl<T: Schema + ?Sized> Schema for &mut T {
    fn resolve_scalar<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> Option<Scalar<'input>> {
        (**self).resolve_scalar(value, style, tag)
    }

    fn handles_tag(&self, tag: &Tag) -> bool {
        (**self).handles_tag(tag)
    }

    fn resolve_scalar_with_tag<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> ScalarResolution<'input> {
        (**self).resolve_scalar_with_tag(value, style, tag)
    }
}

/// The YAML 1.2.2 failsafe schema (§10.1).
///
/// The failsafe schema only recognizes `!!str`, `!!seq` and `!!map`. Every scalar, plain or
/// quoted, resolves to [`Scalar::String`].
///
/// # Examples
///
/// ```
/// use saphyr::{FailsafeSchema, LoadableYamlNode, Scalar, Yaml};
///
/// let docs = Yaml::load_from_str_with_schema("[true, null, 42]", FailsafeSchema).unwrap();
/// let seq = docs[0].as_sequence().unwrap();
/// assert_eq!(seq[0], Yaml::Value(Scalar::String("true".into())));
/// assert_eq!(seq[1], Yaml::Value(Scalar::String("null".into())));
/// assert_eq!(seq[2], Yaml::Value(Scalar::String("42".into())));
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FailsafeSchema;

impl FailsafeSchema {
    /// Create a failsafe schema.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Schema for FailsafeSchema {
    fn resolve_scalar<'input>(
        &self,
        value: Cow<'input, str>,
        _style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> Option<Scalar<'input>> {
        if let Some(tag) = tag.filter(|tag| tag.is_yaml_core_schema()) {
            return match tag.suffix.as_str() {
                "str" => Some(Scalar::String(value)),
                _ => None,
            };
        }
        Some(Scalar::String(value))
    }
}

/// The YAML 1.2.2 JSON schema (§10.2).
///
/// Quoted/non-plain scalars resolve to [`Scalar::String`]. Plain scalars resolve to JSON values:
///
/// - `null` resolves to [`Scalar::Null`];
/// - `true` and `false` resolve to [`Scalar::Boolean`];
/// - JSON integers (`0` or `-?[1-9][0-9]*`) resolve to [`Scalar::Integer`];
/// - JSON floats (`-?(0|[1-9][0-9]*)(\.[0-9]*)?([eE][-+]?[0-9]+)?`) resolve to
///   [`Scalar::FloatingPoint`].
///
/// Plain scalars that do not match one of these forms are unresolved and become `BadValue`
/// nodes. Explicit `!!null`, `!!bool`, `!!int`, `!!float` and `!!str` tags use the same rules.
///
/// # Examples
///
/// ```
/// use saphyr::{JsonSchema, LoadableYamlNode, Scalar, Yaml};
///
/// let docs = Yaml::load_from_str_with_schema(
///     "[null, true, -12, 1.5e2, '42', ~, 0x10]",
///     JsonSchema,
/// )
/// .unwrap();
/// let seq = docs[0].as_sequence().unwrap();
/// assert_eq!(seq[0], Yaml::Value(Scalar::Null));
/// assert_eq!(seq[1], Yaml::Value(Scalar::Boolean(true)));
/// assert_eq!(seq[2], Yaml::Value(Scalar::Integer(-12)));
/// assert_eq!(seq[3].as_floating_point(), Some(150.0));
/// assert_eq!(seq[4], Yaml::Value(Scalar::String("42".into())));
/// assert_eq!(seq[5], Yaml::BadValue);
/// assert_eq!(seq[6], Yaml::BadValue);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JsonSchema;

impl JsonSchema {
    /// Create a JSON schema.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Schema for JsonSchema {
    fn resolve_scalar<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> Option<Scalar<'input>> {
        if let Some(tag) = tag.filter(|tag| tag.is_yaml_core_schema()) {
            return match tag.suffix.as_str() {
                "str" => Some(Scalar::String(value)),
                "null" => match value.as_ref() {
                    "null" => Some(Scalar::Null),
                    _ => None,
                },
                "bool" => match value.as_ref() {
                    "true" => Some(Scalar::Boolean(true)),
                    "false" => Some(Scalar::Boolean(false)),
                    _ => None,
                },
                "int" => parse_json_int(&value).map(Scalar::Integer),
                "float" => parse_json_float(&value)
                    .map(OrderedFloat)
                    .map(Scalar::FloatingPoint),
                _ => None,
            };
        }

        if style != ScalarStyle::Plain {
            return Some(Scalar::String(value));
        }

        match value.as_ref() {
            "null" => Some(Scalar::Null),
            "true" => Some(Scalar::Boolean(true)),
            "false" => Some(Scalar::Boolean(false)),
            _ => {
                if let Some(integer) = parse_json_int(&value) {
                    Some(Scalar::Integer(integer))
                } else {
                    parse_json_float(&value)
                        .map(OrderedFloat)
                        .map(Scalar::FloatingPoint)
                }
            }
        }
    }
}

/// Parse a JSON integer: `0 | -? [1-9] [0-9]*`.
fn parse_json_int(value: &str) -> Option<i64> {
    let bytes = value.as_bytes();
    let digits = value.strip_prefix('-').unwrap_or(value).as_bytes();
    let negative = bytes.first() == Some(&b'-');

    if digits.is_empty()
        || (negative && digits == b"0")
        || (digits.len() > 1 && digits[0] == b'0')
        || !digits.iter().all(u8::is_ascii_digit)
    {
        return None;
    }

    value.parse::<i64>().ok()
}

/// Parse a JSON float: `-? (0 | [1-9] [0-9]*) (\. [0-9]*)? ([eE] [-+]? [0-9]+)?`.
fn parse_json_float(value: &str) -> Option<f64> {
    let bytes = value.as_bytes();
    let mut i = 0;

    if bytes.first() == Some(&b'-') {
        i += 1;
    }
    if i >= bytes.len() {
        return None;
    }

    if bytes[i] == b'0' {
        i += 1;
        if i < bytes.len() && bytes[i].is_ascii_digit() {
            return None;
        }
    } else if matches!(bytes[i], b'1'..=b'9') {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
    } else {
        return None;
    }

    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
    }

    if i < bytes.len() && matches!(bytes[i], b'e' | b'E') {
        i += 1;
        if i < bytes.len() && matches!(bytes[i], b'+' | b'-') {
            i += 1;
        }
        let exponent_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exponent_start {
            return None;
        }
    }

    if i != bytes.len() {
        return None;
    }

    value.parse::<f64>().ok()
}

/// The YAML 1.2.2 core schema (§10.3).
///
/// This is the default schema used by `saphyr` and matches its historical scalar resolution
/// behavior. It supports the YAML core schema tags (`!!null`, `!!bool`, `!!int`, `!!float`,
/// `!!str`) as well as hex/octal integers and `.inf`/`.nan` floating point values.
///
/// # Examples
///
/// ```
/// use saphyr::{CoreSchema, LoadableYamlNode, Scalar, Yaml};
///
/// let docs = Yaml::load_from_str_with_schema("[0x10, 0o10, .inf, ~]", CoreSchema).unwrap();
/// let seq = docs[0].as_sequence().unwrap();
/// assert_eq!(seq[0], Yaml::Value(Scalar::Integer(16)));
/// assert_eq!(seq[1], Yaml::Value(Scalar::Integer(8)));
/// assert_eq!(seq[2].as_floating_point(), Some(f64::INFINITY));
/// assert_eq!(seq[3], Yaml::Value(Scalar::Null));
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CoreSchema;

impl CoreSchema {
    /// Create a core schema.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Schema for CoreSchema {
    fn resolve_scalar<'input>(
        &self,
        value: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Tag>,
    ) -> Option<Scalar<'input>> {
        parse_core_schema_scalar(value, style, tag)
    }
}
