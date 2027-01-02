//! A YAML node with position in the source document.
//!
//! This is set aside so as to not clutter `annotated.rs`.

use alloc::{borrow::Cow, boxed::Box, string::String, vec::Vec};

use hashlink::LinkedHashMap;
use saphyr_parser::{Marker, ScalarStyle, Span, Tag};

use crate::{
    Accessor, LoadableYamlNode, SafelyIndex, Scalar, Schema, Yaml, YamlData, index::SafelyIndexMut,
};

/// A YAML node with [`Span`]s pointing to the start of the node.
///
/// This structure does not implement functions to operate on the YAML object. To access those,
/// refer to the [`Self::data`] field.
///
/// # Warning
/// In order to allow indexing by content in mappings, equality comparisons for this structure
/// **ignore** the [`Span`].
#[derive(Clone, Debug)]
pub struct MarkedYaml<'input> {
    /// The span indicating where in the input stream the object is.
    ///
    /// The markers are relative to the start of the input stream that was given to the parser, not
    /// to the start of the document within the input stream.
    pub span: Span,
    /// The YAML contents of the node.
    pub data: YamlData<'input, MarkedYaml<'input>>,
}

impl<'input> MarkedYaml<'input> {
    /// Convert a string to a scalar node.
    ///
    /// See [`YamlData::value_from_str`] for more details.
    ///
    /// The returned node is created with a default [`Span`].
    #[must_use]
    pub fn value_from_str(v: &'input str) -> Self {
        Self::value_from_cow(v.into())
    }

    /// Same as [`Self::value_from_str`] but uses a [`String`] instead.
    ///
    /// See [`YamlData::value_from_str`] for more details.
    ///
    /// The returned node is created with a default [`Span`].
    #[must_use]
    pub fn scalar_from_string(v: String) -> Self {
        Self::value_from_cow(v.into())
    }

    /// Same as [`Self::value_from_str`] but uses a [`Cow`] instead.
    ///
    /// See [`YamlData::value_from_str`] for more details.
    ///
    /// The returned node is created with a default [`Span`].
    #[must_use]
    pub fn value_from_cow(v: Cow<'input, str>) -> Self {
        Self {
            data: YamlData::Value(Scalar::parse_from_cow(v)),
            span: Span::default(),
        }
    }

    /// Convert a string to a scalar node, abiding by the given metadata.
    ///
    /// If `tag` is `Some` and not a YAML Core Schema tag, the returned node is wrapped in
    /// [`YamlData::Tagged`] around the value parsed without the tag. Otherwise, the variant
    /// returned by this function will be a [`YamlData::Value`], unless the tag forces a particular
    /// type and the representation cannot be parsed as this type, in which case it returns a
    /// [`YamlData::BadValue`].
    ///
    /// The returned node is created with a default [`Span`].
    #[must_use]
    pub fn value_from_cow_and_metadata(
        v: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Cow<'input, Tag>>,
    ) -> Self {
        Self::value_from_cow_and_metadata_with_schema(v, style, tag, crate::CoreSchema)
    }

    /// Convert a string to a scalar node, abiding by the given metadata and schema.
    ///
    /// See [`YamlData::value_from_cow_and_metadata`] for details about metadata handling. Scalar
    /// resolution is performed by `schema`.
    #[must_use]
    pub fn value_from_cow_and_metadata_with_schema<S: Schema>(
        v: Cow<'input, str>,
        style: ScalarStyle,
        tag: Option<&Cow<'input, Tag>>,
        schema: S,
    ) -> Self {
        Self {
            data: YamlData::value_from_cow_and_metadata_with_schema(v, style, tag, schema),
            span: Span::default(),
        }
    }

    /// See [`YamlData::parse_representation_with_schema`].
    pub fn parse_representation_with_schema<S: Schema>(&mut self, schema: S) -> bool {
        self.data.parse_representation_with_schema(schema)
    }

    /// See [`YamlData::parse_representation_recursive_with_schema`].
    pub fn parse_representation_recursive_with_schema<S: Schema>(&mut self, schema: S) -> bool {
        self.data.parse_representation_recursive_with_schema(schema)
    }
}

impl super::AnnotatedNode for MarkedYaml<'_> {
    type HashKey<'a> = MarkedYaml<'a>;

    fn parse_representation_recursive(&mut self) -> bool {
        self.data.parse_representation_recursive()
    }

    fn parse_representation_recursive_with_schema_ref<S: Schema>(&mut self, schema: &S) -> bool {
        self.data
            .parse_representation_recursive_with_schema_ref(schema)
    }
}

impl<'a> From<YamlData<'a, MarkedYaml<'a>>> for MarkedYaml<'a> {
    fn from(value: YamlData<'a, MarkedYaml<'a>>) -> Self {
        Self {
            span: Span::default(),
            data: value,
        }
    }
}

impl<'b> PartialEq<MarkedYaml<'b>> for MarkedYaml<'_> {
    fn eq(&self, other: &MarkedYaml<'b>) -> bool {
        self.data.eq(&other.data)
    }
}

// I don't know if it's okay to implement that, but we need it for the hashmap.
impl Eq for MarkedYaml<'_> {}

impl core::hash::Hash for MarkedYaml<'_> {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.data.hash(state);
    }
}

impl SafelyIndex for MarkedYaml<'_> {
    fn get(&self, key: impl Into<Accessor>) -> Option<&Self> {
        self.data.get(key)
    }
}

impl SafelyIndexMut for MarkedYaml<'_> {
    fn get_mut(&mut self, key: impl Into<Accessor>) -> Option<&mut Self> {
        self.data.get_mut(key)
    }
}

impl<'input> LoadableYamlNode<'input> for MarkedYaml<'input> {
    type HashKey = MarkedYaml<'input>;

    fn from_bare_yaml(yaml: Yaml<'input>) -> Self {
        Self {
            span: Span::default(),
            data: match yaml {
                // Sequence and Mapping will always have their container empty.
                Yaml::Sequence(_) => YamlData::Sequence(vec![]),
                Yaml::Mapping(_) => YamlData::Mapping(LinkedHashMap::new()),
                Yaml::Alias(x) => YamlData::Alias(x),
                Yaml::BadValue => YamlData::BadValue,
                Yaml::Representation(v, style, tag) => YamlData::Representation(v, style, tag),
                Yaml::Tagged(tag, node) => {
                    YamlData::Tagged(tag, Box::new(Self::from_bare_yaml(*node)))
                }
                Yaml::Value(x) => YamlData::Value(x),
            },
        }
    }

    fn is_sequence(&self) -> bool {
        match &self.data {
            YamlData::Sequence(_) => true,
            YamlData::Tagged(_, node) => LoadableYamlNode::is_sequence(node.as_ref()),
            _ => false,
        }
    }

    fn is_mapping(&self) -> bool {
        match &self.data {
            YamlData::Mapping(_) => true,
            YamlData::Tagged(_, node) => LoadableYamlNode::is_mapping(node.as_ref()),
            _ => false,
        }
    }

    fn is_badvalue(&self) -> bool {
        self.data.is_badvalue()
    }

    fn into_tagged(self, tag: Cow<'input, Tag>) -> Self {
        Self {
            span: self.span,
            data: YamlData::Tagged(tag, Box::new(self)),
        }
    }

    fn sequence_mut(&mut self) -> &mut Vec<Self> {
        match &mut self.data {
            YamlData::Sequence(vec) => vec,
            YamlData::Tagged(_, node) => node.sequence_mut(),
            _ => panic!("Called sequence_mut on a non-array"),
        }
    }

    fn mapping_mut(&mut self) -> &mut LinkedHashMap<Self::HashKey, Self> {
        match &mut self.data {
            YamlData::Mapping(map) => map,
            YamlData::Tagged(_, node) => node.mapping_mut(),
            _ => panic!("Called mapping_mut on a non-hash"),
        }
    }

    fn take(&mut self) -> Self {
        let mut taken_out = MarkedYaml {
            span: Span::default(),
            data: YamlData::BadValue,
        };
        core::mem::swap(&mut taken_out, self);
        taken_out
    }

    fn with_span(mut self, span: Span) -> Self {
        self.span = span;
        self
    }

    fn with_start_marker(mut self, mark: Marker) -> Self {
        self.span.start = mark;
        self
    }

    fn with_end_marker(mut self, mark: Marker) -> Self {
        self.span.end = mark;
        self
    }
}
