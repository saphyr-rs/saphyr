//! Wrapper around a [YAML scalar](https://yaml.org/spec/1.2.2/#23-scalars).

use alloc::{borrow::Cow, string::String};

use ordered_float::OrderedFloat;
use saphyr_parser::{ScalarStyle, Tag};

use crate::schema::{ScalarResolution, Schema};

/// The resolved value of a scalar YAML node.
///
/// Scalar nodes are any leaf nodes when parsing YAML. In the [10.1 Failsafe
/// Schema](https://yaml.org/spec/1.2.2/#failsafe-schema), they would represent any `!!str` node.
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub enum Scalar<'input> {
    /// A null value ([10.2.1.1 Null](https://yaml.org/spec/1.2.2/#null)).
    Null,
    /// A boolean value ([10.2.1.2 Boolean](https://yaml.org/spec/1.2.2/#boolean)).
    Boolean(bool),
    /// An integer value ([10.2.1.3 Integer](https://yaml.org/spec/1.2.2/#integer)).
    Integer(i64),
    /// A floating point value ([10.2.1.4 Floating
    /// Point](https://yaml.org/spec/1.2.2/#floating-point)).
    FloatingPoint(OrderedFloat<f64>),
    /// A string ([10.1.1.3 Generic String](https://yaml.org/spec/1.2.2/#generic-string)).
    ///
    /// This variant is used when representing the node in any other representation fails.
    String(Cow<'input, str>),
}

/// The resolved value of a scalar YAML node, freed from borrowing.
///
/// Scalar nodes are any leaf nodes when parsing YAML. In the [10.1 Failsafe
/// Schema](https://yaml.org/spec/1.2.2/#failsafe-schema), they would represent any `!!str` node.
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub enum ScalarOwned {
    /// A null value ([10.2.1.1 Null](https://yaml.org/spec/1.2.2/#null)).
    Null,
    /// A boolean value ([10.2.1.2 Boolean](https://yaml.org/spec/1.2.2/#boolean)).
    Boolean(bool),
    /// An integer value ([10.2.1.3 Integer](https://yaml.org/spec/1.2.2/#integer)).
    Integer(i64),
    /// A floating point value ([10.2.1.4 Floating
    /// Point](https://yaml.org/spec/1.2.2/#floating-point)).
    FloatingPoint(OrderedFloat<f64>),
    /// A string ([10.1.1.3 Generic String](https://yaml.org/spec/1.2.2/#generic-string)).
    ///
    /// This variant is used when representing the node in any other representation fails.
    String(String),
}

impl<'input> Scalar<'input> {
    define_yaml_scalar_conversion_ops!(borrowing);

    /// Take ownership of `self` and turn it into a [`ScalarOwned`].
    #[must_use]
    pub fn into_owned(self) -> ScalarOwned {
        match self {
            Self::Null => ScalarOwned::Null,
            Self::Boolean(v) => ScalarOwned::Boolean(v),
            Self::Integer(v) => ScalarOwned::Integer(v),
            Self::FloatingPoint(v) => ScalarOwned::FloatingPoint(v),
            Self::String(v) => ScalarOwned::String(v.into_owned()),
        }
    }

    /// Parse a scalar node representation into a [`Scalar`].
    ///
    /// If `tag` is not [`None`]:
    ///   - If the handle is `tag:yaml.org,2022:`, attempt to parse as the given suffix. If parsing
    ///     fails or the suffix is unknown, return [`None`].
    ///   - If the handle is unknown, use the fallback parsing schema.
    ///
    /// # Return
    /// Returns the parsed [`Scalar`].
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// # use saphyr::{Scalar, ScalarStyle, Tag};
    /// use alloc::borrow::Cow::Owned;
    /// let yaml_handle = "tag:yaml.org,2002:".to_string();
    /// assert_eq!(
    ///     Scalar::parse_from_cow_and_metadata("123".into(), ScalarStyle::Plain, None),
    ///     Some(Scalar::Integer(123))
    /// );
    /// assert_eq!(
    ///     Scalar::parse_from_cow_and_metadata(
    ///         "123".into(),
    ///         ScalarStyle::Plain,
    ///         Some(&Owned(Tag { handle: yaml_handle.clone(), suffix: "str".into() }))
    ///     ),
    ///     Some(Scalar::String("123".into()))
    /// );
    /// assert_eq!(
    ///     Scalar::parse_from_cow_and_metadata(
    ///         "not a number".into(),
    ///         ScalarStyle::Plain,
    ///         Some(&Owned(Tag { handle: yaml_handle.clone(), suffix: "int".into() }))
    ///     ),
    ///     None
    /// );
    /// assert_eq!(
    ///     Scalar::parse_from_cow_and_metadata(
    ///         "No".into(),
    ///         ScalarStyle::Plain,
    ///         Some(&Owned(Tag { handle: yaml_handle.clone(), suffix: "bool".into() }))
    ///     ),
    ///     None
    /// );
    /// assert_eq!(
    ///     Scalar::parse_from_cow_and_metadata(
    ///         "123".into(),
    ///         ScalarStyle::Plain,
    ///         Some(&Owned(Tag { handle: yaml_handle.clone(), suffix: "unknown".into() }))
    ///     ),
    ///     None
    /// );
    /// assert_eq!(
    ///     Scalar::parse_from_cow_and_metadata(
    ///         "123".into(),
    ///         ScalarStyle::Plain,
    ///         Some(&Owned(Tag { handle: "custom".into(), suffix: "a".into() }))
    ///     ),
    ///     Some(Scalar::Integer(123))
    /// );
    /// assert_eq!(
    ///     Scalar::parse_from_cow_and_metadata(
    ///         "123".into(),
    ///         ScalarStyle::SingleQuoted, // Quotation forces interpretation as str.
    ///         Some(&Owned(Tag { handle: "custom".into(), suffix: "a".into() }))
    ///     ),
    ///     Some(Scalar::String("123".into()))
    /// );
    /// ```
    pub fn parse_from_cow_and_metadata(
        v: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Cow<'input, Tag>>,
    ) -> Option<Self> {
        parse_core_schema_scalar(v, style, tag.map(Cow::as_ref))
    }

    /// Parse a scalar node representation into a [`Scalar`] using the given [`Schema`].
    ///
    /// The `tag` is the explicit tag of the scalar, if any. When the schema does not handle the
    /// tag, the scalar is resolved as untagged, matching the behavior of the YAML loader for
    /// user-defined tags.
    ///
    /// # Return
    /// Returns the parsed [`Scalar`], or `None` if the scalar is unresolved under `schema`.
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// # use saphyr::{JsonSchema, Scalar};
    /// assert_eq!(
    ///     Scalar::parse_from_cow_and_metadata_with_schema(
    ///         "true".into(),
    ///         saphyr::ScalarStyle::Plain,
    ///         None,
    ///         JsonSchema,
    ///     ),
    ///     Some(Scalar::Boolean(true))
    /// );
    /// assert_eq!(
    ///     Scalar::parse_from_cow_and_metadata_with_schema(
    ///         "True".into(),
    ///         saphyr::ScalarStyle::Plain,
    ///         None,
    ///         JsonSchema,
    ///     ),
    ///     None
    /// );
    /// ```
    pub fn parse_from_cow_and_metadata_with_schema<S: Schema>(
        v: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Cow<'input, Tag>>,
        schema: S,
    ) -> Option<Self> {
        match schema.resolve_scalar_with_tag(v, style, tag.map(Cow::as_ref)) {
            ScalarResolution::Value(scalar) | ScalarResolution::Tagged(scalar) => Some(scalar),
            ScalarResolution::Unresolved => None,
        }
    }

    /// Parse a scalar node representation into a [`Scalar`].
    ///
    /// This function cannot fail. It will fallback to [`Scalar::String`] if everything else fails.
    ///
    /// # Return
    /// Returns the parsed [`Scalar`].
    #[must_use]
    pub fn parse_from_cow(v: Cow<'input, str>) -> Self {
        let s = &*v;
        let bytes = s.as_bytes();

        if bytes.len() >= 2 {
            match (bytes[0], bytes[1]) {
                // `from_str_radix` and `parse` accept a sign of their own, which the core schema does
                // not allow after a prefix (`0x-1`, `+-1`).
                (b'0', b'x') if !s[2..].starts_with(['+', '-']) => {
                    if let Ok(i) = i64::from_str_radix(&s[2..], 16) {
                        return Self::Integer(i);
                    }
                }
                (b'0', b'o') if !s[2..].starts_with(['+', '-']) => {
                    if let Ok(i) = i64::from_str_radix(&s[2..], 8) {
                        return Self::Integer(i);
                    }
                }
                (b'+', b'0'..=b'9') => {
                    if let Ok(i) = s[1..].parse::<i64>() {
                        return Self::Integer(i);
                    }
                }
                _ => {}
            }
        }

        match bytes.len() {
            1 if bytes[0] == b'~' => return Self::Null,
            4 => {
                let f = bytes[0] & 0xDF;
                if f == b'N' && matches!(s, "null" | "Null" | "NULL") {
                    return Self::Null;
                } else if f == b'T' && matches!(s, "true" | "True" | "TRUE") {
                    return Self::Boolean(true);
                }
            }
            5 if matches!(s, "false" | "False" | "FALSE") => {
                return Self::Boolean(false);
            }
            _ => {}
        }

        if let Ok(integer) = s.parse::<i64>() {
            return Self::Integer(integer);
        }

        if let Some(float) = parse_core_schema_fp(s) {
            return Self::FloatingPoint(float.into());
        }

        Self::String(v)
    }
}

impl ScalarOwned {
    define_yaml_scalar_conversion_ops!(owned);

    /// Borrow from `self` to create a [`Scalar`].
    ///
    /// Mutating the [`Scalar`] will not change the values of `self`. This method is meant for
    /// simplifying processing of scalars when owning the data is not required.
    ///
    /// For instance:
    /// ```
    /// # use saphyr::{Scalar, ScalarOwned};
    /// fn process(scalar: &Scalar<'_>) {
    ///   // ...
    /// }
    ///
    /// let scalar = Scalar::Integer(3);
    /// let owned_scalar = ScalarOwned::String("v".into());
    ///
    /// process(&scalar);
    /// // process(&owned_scalar); <-- Would require another implementation of `process` with
    /// //                             `ScalarOwned`.
    /// process(&owned_scalar.as_scalar()); // No need for duplication.
    /// ```
    #[must_use]
    pub fn as_scalar(&self) -> Scalar<'_> {
        match self {
            Self::Null => Scalar::Null,
            Self::Boolean(v) => Scalar::Boolean(*v),
            Self::Integer(v) => Scalar::Integer(*v),
            Self::FloatingPoint(v) => Scalar::FloatingPoint(*v),
            Self::String(v) => Scalar::String(v.as_str().into()),
        }
    }

    /// Parse a scalar node representation into a [`ScalarOwned`].
    ///
    /// # Return
    /// Returns the parsed [`ScalarOwned`].
    ///
    /// If `tag` is not [`None`] and `v` cannot be parsed as that specific tag, this function
    /// returns `None`.
    ///
    /// # Examples
    /// See [`Scalar::parse_from_cow_and_metadata`].
    pub fn parse_from_cow_and_metadata(
        v: Cow<'_, str>,
        style: ScalarStyle,
        tag: Option<&Cow<'_, Tag>>,
    ) -> Option<Self> {
        Scalar::parse_from_cow_and_metadata(v, style, tag).map(Scalar::into_owned)
    }

    /// Parse a scalar node representation into a [`ScalarOwned`] using the given [`Schema`].
    ///
    /// See [`Scalar::parse_from_cow_and_metadata_with_schema`].
    pub fn parse_from_cow_and_metadata_with_schema<S: Schema>(
        v: Cow<'_, str>,
        style: ScalarStyle,
        tag: Option<&Cow<'_, Tag>>,
        schema: S,
    ) -> Option<Self> {
        Scalar::parse_from_cow_and_metadata_with_schema(v, style, tag, schema)
            .map(Scalar::into_owned)
    }

    /// Parse a scalar node representation into a [`ScalarOwned`].
    ///
    /// This function cannot fail. It will fallback to [`ScalarOwned::String`] if everything else
    /// fails.
    ///
    /// # Return
    /// Returns the parsed [`ScalarOwned`].
    #[must_use]
    pub fn parse_from_cow(v: Cow<'_, str>) -> Self {
        Scalar::parse_from_cow(v).into_owned()
    }
}

impl<'input> From<&'input ScalarOwned> for Scalar<'input> {
    fn from(value: &'input ScalarOwned) -> Self {
        value.as_scalar()
    }
}

/// Parse the given string as a floating point according to the core schema.
///
/// See [10.2.1.4](https://yaml.org/spec/1.2.2/#10214-floating-point) for the floating point
/// definition.
///
/// # Return
/// Returns `Some` if parsing succeeding, `None` otherwise. This function is used in the process of
/// parsing scalars, where failing to parse a scalar as a floating point is not an error. As such,
/// this function purposefully does not return a `Result`.
pub fn parse_core_schema_fp(v: &str) -> Option<f64> {
    match v {
        ".inf" | ".Inf" | ".INF" | "+.inf" | "+.Inf" | "+.INF" => Some(f64::INFINITY),
        "-.inf" | "-.Inf" | "-.INF" => Some(f64::NEG_INFINITY),
        ".nan" | ".NaN" | ".NAN" => Some(f64::NAN),
        // Test that `v` contains a digit so as not to pass in strings like `inf`,
        // which rust will parse as a float.
        _ if v.as_bytes().iter().any(u8::is_ascii_digit) => v.parse::<f64>().ok(),
        _ => None,
    }
}

/// Parse the given string as an integer according to the YAML 1.2.2 Core Schema
/// (`[-+]?[0-9]+ | 0o[0-7]+ | 0x[0-9a-fA-F]+`, section 10.3.2).
pub(crate) fn parse_core_schema_int(s: &str) -> Option<i64> {
    if let Some(hex) = s.strip_prefix("0x") {
        // `from_str_radix` accepts a leading sign, which the core schema does not allow after `0x`.
        if !hex.starts_with(['+', '-']) {
            return i64::from_str_radix(hex, 16).ok();
        }
        return None;
    }
    if let Some(oct) = s.strip_prefix("0o") {
        if !oct.starts_with(['+', '-']) {
            return i64::from_str_radix(oct, 8).ok();
        }
        return None;
    }
    s.parse::<i64>().ok()
}

/// Parse a scalar node representation using the YAML 1.2.2 Core Schema.
///
/// This is the shared implementation behind [`Scalar::parse_from_cow_and_metadata`] and
/// [`crate::CoreSchema`].
pub(crate) fn parse_core_schema_scalar<'input>(
    v: Cow<'input, str>,
    style: ScalarStyle,
    tag: Option<&Tag>,
) -> Option<Scalar<'input>> {
    if style != ScalarStyle::Plain {
        // Any quoted scalar is a string.
        Some(Scalar::String(v))
    } else if let Some(tag) = tag {
        if tag.is_yaml_core_schema() {
            match tag.suffix.as_ref() {
                "bool" => match v.as_ref() {
                    "true" | "True" | "TRUE" => Some(Scalar::Boolean(true)),
                    "false" | "False" | "FALSE" => Some(Scalar::Boolean(false)),
                    _ => None,
                },
                "int" => parse_core_schema_int(&v).map(Scalar::Integer),
                "float" => parse_core_schema_fp(&v)
                    .map(OrderedFloat)
                    .map(Scalar::FloatingPoint),
                "null" => match v.as_ref() {
                    "" | "~" | "null" | "Null" | "NULL" => Some(Scalar::Null),
                    _ => None,
                },
                "str" => Some(Scalar::String(v)),
                // If we have a tag we do not recognize, return `None`.
                _ => None,
            }
        } else {
            // If we have a tag we do not recognize, parse it regularly.
            // This will sound more intuitive when instance reading tagged scalars like
            // `!degree 50`.
            Some(Scalar::parse_from_cow(v))
        }
    } else if v.is_empty() {
        // An empty node is an untagged empty plain scalar, which the core schema resolves to
        // null.
        Some(Scalar::Null)
    } else {
        // No tag means we have to guess.
        Some(Scalar::parse_from_cow(v))
    }
}
