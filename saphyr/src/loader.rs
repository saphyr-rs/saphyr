//! The default loader.

use alloc::{borrow::Cow, collections::BTreeMap, vec::Vec};
use core::marker::PhantomData;

use hashlink::LinkedHashMap;
use saphyr_parser::{
    BufferedInput, Event, Input, Marker, Parser, ScanError, Span, SpannedEventReceiver, Tag,
};
use thiserror::Error;

use crate::{CoreSchema, Mapping, Schema, Yaml};

#[cfg(feature = "encoding")]
use alloc::sync::Arc;

/// An open collection being loaded: (current node, `anchor_id`, tag, `node_count`, `height`).
///
/// `node_count` is the number of nodes in the collection's subtree, which aliases of it consume
/// from the alias budget. `height` is the number of levels of the subtree, counting the
/// collection itself. A `Tagged` wrapper added when the collection ends counts as one more
/// level.
type DocStackEntry<'input, Node> = (Node, usize, Option<Cow<'input, Tag>>, usize, usize);

/// Main structure for parsing YAML.
///
/// The `YamlLoader` may load raw YAML documents or add metadata if needed. The type of the `Node`
/// dictates what data and metadata the loader will add to the `Node`.
///
/// Each node must implement [`LoadableYamlNode`]. The methods are required for the loader to
/// manipulate and populate the `Node`.
#[allow(clippy::module_name_repetitions)]
pub struct YamlLoader<'input, Node, S = CoreSchema>
where
    Node: LoadableYamlNode<'input>,
    S: Schema,
{
    /// The different YAML documents that are loaded.
    docs: Vec<Node>,
    // states
    doc_stack: Vec<DocStackEntry<'input, Node>>,
    // (current key, marker at which the key started, key node_count) tuple
    //
    // The key is `None` when no key has been parsed yet for the current mapping
    // entry. Key presence is tracked separately from the key's value: a key may
    // legitimately be a `BadValue` node (e.g. a scalar whose tag cannot be
    // parsed), and using the value as the sentinel would shift keys and values.
    key_stack: Vec<(Option<Node>, Marker, usize)>,
    // Number of levels the open collections in `doc_stack` take up in the loaded tree,
    // counting the `Tagged` wrapper of a tagged collection as a level of its own.
    open_depth: usize,
    // anchor_id -> (node, node_count, height)
    anchor_map: BTreeMap<usize, (Node, usize, usize)>,
    marker: PhantomData<&'input u32>,
    /// See [`Self::early_parse()`]
    early_parse: bool,
    /// See [`Self::alias_limit()`]
    alias_limit: usize,
    /// See [`Self::alias_depth_limit()`]
    alias_depth_limit: usize,
    /// See [`Self::allow_duplicate_keys()`]
    allow_duplicate_keys: bool,
    /// The schema used to resolve scalars.
    schema: S,
    /// The first error that was encountered while loading, if any.
    error: Option<ScanError>,
}

/// Default budget (in nodes) for anchor alias expansion, used unless
/// [`YamlLoader::alias_limit`] overrides it.
///
/// Resolving an [`Event::Alias`] clones the anchor's already-built subtree. Without a
/// limit, a handful of nested anchors can be crafted to expand into an exponential number
/// of nodes (a "billion laughs" attack), exhausting memory.
const DEFAULT_ALIAS_LIMIT: usize = 100_000;

/// Default maximum nesting depth of a node produced by alias expansion, used unless
/// [`YamlLoader::alias_depth_limit`] overrides it.
///
/// Resolving an [`Event::Alias`] inserts a copy of the anchor's subtree at the alias's
/// position, which adds the anchor's height to the alias's depth. The parser bounds the
/// nesting of the input, but a chain of anchors, each aliasing the previous one from deep
/// inside its own nesting, multiplies the depth of the loaded tree with every link. Cloning,
/// dropping, comparing, hashing or emitting such a tree recurses once per level and
/// overflows the stack; cloning nested mappings overflows a 2 MiB thread stack from roughly
/// 800 levels in debug builds. At this limit, loading and using such a tree stays within
/// 2 MiB.
const DEFAULT_ALIAS_DEPTH_LIMIT: usize = 512;

/// A trait providing methods used by the [`YamlLoader`].
///
/// This trait must be implemented on YAML node types (i.e.: [`Yaml`] and annotated YAML nodes). It
/// provides the necessary methods for [`YamlLoader`] to load data into the node.
pub trait LoadableYamlNode<'input>: Clone + core::hash::Hash + Eq {
    /// The type of the key for the hash variant of the YAML node.
    ///
    /// The `HashKey` must be [`Eq`] and [`Hash`] to satisfy the hash map requirements.
    /// It must also be [`Borrow<Self>`] so the hash map can borrow the key to a node and compare
    /// it with a node.
    /// Furthermore, it must be [`From<Self>`] so we can create a key from a node.
    /// Finally, if indexing mappings with `&str` is desired, it must also implement
    /// [`PartialEq<Self>`].
    /// These constraints are also highlighted in [`AnnotatedNode`].
    ///
    /// This indirection is required to solve lifetime issues with the hash map in annotated YAMLs.
    /// More details about the issue and possible workarounds can be found
    /// [here](https://github.com/rust-lang/rust/issues/124614#issuecomment-2090725842). A previous
    /// attempt at solving lifetimes used capsules, but [`AnnotatedNode`] is sufficient.
    ///
    /// [`Hash`]: core::hash::Hash
    /// [`Borrow<Self>`]: core::borrow::Borrow
    /// [`From<Self>`]: From
    /// [`PartialEq<Self>`]: PartialEq
    /// [`AnnotatedNode`]: crate::annotated::AnnotatedNode
    type HashKey: Eq + core::hash::Hash + core::borrow::Borrow<Self> + From<Self>;

    /// Create an instance of `Self` from a [`Yaml`].
    ///
    /// Nodes must implement this to be built. The optional metadata that they contain will be
    /// later provided by the loader and can be default initialized. The [`Yaml`] object passed as
    /// parameter may be of the [`Sequence`] or [`Mapping`] variants. In this event, the inner
    /// container will always be empty. There is no need to traverse all elements to convert them
    /// from [`Yaml`] to `Self`.
    ///
    /// [`Sequence`]: `Yaml::Sequence`
    /// [`Mapping`]: `Yaml::Mapping`
    fn from_bare_yaml(yaml: Yaml<'input>) -> Self;

    /// Return whether the YAML node is an array.
    ///
    /// If the YAML node is a tagged variant, this function must inspect the underlying node.
    fn is_sequence(&self) -> bool;

    /// Return whether the YAML node is a hash.
    ///
    /// If the YAML node is a tagged variant, this function must inspect the underlying node.
    fn is_mapping(&self) -> bool;

    /// Return whether the YAML node is `BadValue`.
    fn is_badvalue(&self) -> bool;

    /// Retrieve the sequence variant of the YAML node.
    ///
    /// If the YAML node is a tagged variant, this function must inspect the underlying node.
    ///
    /// # Panics
    /// This function panics if `self` is not a sequence.
    fn sequence_mut(&mut self) -> &mut Vec<Self>;

    /// Retrieve the mapping variant of the YAML node.
    ///
    /// If the YAML node is a tagged variant, this function must inspect the underlying node.
    ///
    /// # Panics
    /// This function panics if `self` is not a mapping.
    fn mapping_mut(&mut self) -> &mut LinkedHashMap<Self::HashKey, Self>;

    /// Turn `self` into a `Tagged` node, using the given tag.
    ///
    /// # Return
    /// Returns a new instance of `Self` of `Tagged` variant with `tag` as the tag and `self` as
    /// the value.
    #[must_use]
    fn into_tagged(self, tag: Cow<'input, Tag>) -> Self;

    /// Take the contained node out of `Self`, leaving a `BadValue` in its place.
    #[must_use]
    fn take(&mut self) -> Self;

    /// Provide the span for the node (builder-style).
    ///
    /// Either [`with_span`] is used (typically for scalars) or both [`with_start_marker`] and
    /// [`with_end_marker`] are used (typically for collections).
    ///
    /// [`with_span`]: `LoadableYamlNode::with_span`
    /// [`with_start_marker`]: `LoadableYamlNode::with_start_marker`
    /// [`with_end_marker`]: `LoadableYamlNode::with_end_marker`
    #[inline]
    #[must_use]
    fn with_span(self, _: Span) -> Self {
        self
    }

    /// Provide the start-marker for the node (builder-style).
    ///
    /// If this method is used by the loader, a call to [`with_end_marker`] will follow later.
    ///
    /// [`with_end_marker`]: `LoadableYamlNode::with_end_marker`
    #[inline]
    #[must_use]
    fn with_start_marker(self, _: Marker) -> Self {
        self
    }

    /// Provide the end-marker for the node (builder-style).
    ///
    /// This method is called after a call to [`with_start_marker`].
    ///
    /// [`with_start_marker`]: `LoadableYamlNode::with_start_marker`
    #[inline]
    #[must_use]
    fn with_end_marker(self, _: Marker) -> Self {
        self
    }

    /// Load the given string as an array of YAML documents.
    ///
    /// The `source` is interpreted as YAML documents and is parsed. Parsing succeeds if and only
    /// if all documents are parsed successfully. An error in a latter document prevents the former
    /// from being returned.
    ///
    /// Most often, only one document is loaded in a YAML string. In this case, only the first element
    /// of the returned `Vec` will be used. Otherwise, each element in the `Vec` is a document:
    ///
    /// ```
    /// use saphyr::{LoadableYamlNode, Scalar, Yaml};
    ///
    /// let docs = Yaml::load_from_str(r#"
    /// First document
    /// ---
    /// - Second document
    /// "#).unwrap();
    /// let first_document = &docs[0]; // Select the first YAML document
    /// // The document is a string containing "First document".
    /// assert_eq!(*first_document, Yaml::Value(Scalar::String("First document".into())));
    ///
    /// let second_document = &docs[1]; // Select the second YAML document
    /// // The document is an array containing a single string, "Second document".
    /// assert_eq!(second_document[0], Yaml::Value(Scalar::String("Second document".into())));
    /// ```
    ///
    /// # Errors
    /// Returns [`ScanError`] when loading fails. As mandated by the YAML specification, a mapping
    /// containing duplicate keys is an error. See [`allow_duplicate_keys`] to opt out of this
    /// check.
    ///
    /// [`allow_duplicate_keys`]: YamlLoader::allow_duplicate_keys
    fn load_from_str(source: &str) -> Result<Vec<Self>, ScanError> {
        Self::load_from_iter(source.chars())
    }

    /// Load the given string as an array of YAML documents using the given [`Schema`].
    ///
    /// See [`Self::load_from_str`] for details. Scalars are resolved according to `schema`.
    ///
    /// # Errors
    /// Returns [`ScanError`] when loading fails.
    ///
    /// # Examples
    /// ```
    /// use saphyr::{JsonSchema, LoadableYamlNode, Scalar, Yaml};
    ///
    /// let docs = Yaml::load_from_str_with_schema("[true, ~]", JsonSchema).unwrap();
    /// assert_eq!(docs[0][0], Yaml::Value(Scalar::Boolean(true)));
    /// assert_eq!(docs[0][1], Yaml::BadValue);
    /// ```
    fn load_from_str_with_schema<S: Schema>(
        source: &str,
        schema: S,
    ) -> Result<Vec<Self>, ScanError> {
        Self::load_from_iter_with_schema(source.chars(), schema)
    }

    /// Load the contents of the given reader as an array of YAML documents.
    ///
    /// The whole of `source` is read into memory as a UTF-8 string and then handed to
    /// [`load_from_str`]. Parsing is not incremental, so there is nothing to gain from feeding the
    /// reader in piecemeal, and reading it up-front keeps this a thin convenience wrapper. If you
    /// need to decode input that isn't UTF-8, use [`YamlDecoder`] instead.
    ///
    /// # Errors
    /// Returns [`LoadError::IO`] if reading from `source` fails, which includes the input not being
    /// valid UTF-8, and [`LoadError::Scan`] if the YAML is malformed.
    ///
    /// [`load_from_str`]: LoadableYamlNode::load_from_str
    /// [`YamlDecoder`]: crate::YamlDecoder
    #[cfg(feature = "encoding")]
    fn load_from_read<R: std::io::Read>(mut source: R) -> Result<Vec<Self>, LoadError> {
        let mut buffer = alloc::string::String::new();
        source.read_to_string(&mut buffer)?;
        Self::load_from_str(&buffer).map_err(LoadError::Scan)
    }

    /// Load the contents of the given reader as an array of YAML documents using the given
    /// [`Schema`].
    ///
    /// See [`Self::load_from_read`] for details.
    ///
    /// # Errors
    /// Returns [`LoadError::IO`] if reading from `source` fails, and [`LoadError::Scan`] if the
    /// YAML is malformed.
    #[cfg(feature = "encoding")]
    fn load_from_read_with_schema<R: std::io::Read, S: Schema>(
        mut source: R,
        schema: S,
    ) -> Result<Vec<Self>, LoadError> {
        let mut buffer = alloc::string::String::new();
        source.read_to_string(&mut buffer)?;
        Self::load_from_str_with_schema(&buffer, schema).map_err(LoadError::Scan)
    }

    /// Load the contents of the given iterator as an array of YAML documents.
    ///
    /// See [`load_from_str`] for details.
    ///
    /// # Errors
    /// Returns [`ScanError`] when loading fails.
    ///
    /// [`load_from_str`]: LoadableYamlNode::load_from_str
    fn load_from_iter<I: Iterator<Item = char>>(source: I) -> Result<Vec<Self>, ScanError> {
        let mut parser = Parser::new(BufferedInput::new(source));
        Self::load_from_parser(&mut parser)
    }

    /// Load the contents of the given iterator as an array of YAML documents using the given
    /// [`Schema`].
    ///
    /// See [`Self::load_from_iter`] for details.
    ///
    /// # Errors
    /// Returns [`ScanError`] when loading fails.
    fn load_from_iter_with_schema<I: Iterator<Item = char>, S: Schema>(
        source: I,
        schema: S,
    ) -> Result<Vec<Self>, ScanError> {
        let mut parser = Parser::new(BufferedInput::new(source));
        Self::load_from_parser_with_schema(&mut parser, schema)
    }

    /// Load the contents from the specified [`Parser`] as an array of YAML documents.
    ///
    /// See [`load_from_str`] for details.
    ///
    /// # Errors
    /// Returns [`ScanError`] when loading fails.
    ///
    /// [`load_from_str`]: LoadableYamlNode::load_from_str
    fn load_from_parser<I: Input>(parser: &mut Parser<'input, I>) -> Result<Vec<Self>, ScanError> {
        let mut loader = YamlLoader::default();
        parser.load(&mut loader, true)?;
        if let Some(e) = loader.error.take() {
            return Err(e);
        }
        Ok(loader.into_documents())
    }

    /// Load the contents from the specified [`Parser`] as an array of YAML documents using the
    /// given [`Schema`].
    ///
    /// See [`Self::load_from_parser`] for details.
    ///
    /// # Errors
    /// Returns [`ScanError`] when loading fails.
    fn load_from_parser_with_schema<I: Input, S: Schema>(
        parser: &mut Parser<'input, I>,
        schema: S,
    ) -> Result<Vec<Self>, ScanError> {
        let mut loader = YamlLoader::new(schema);
        parser.load(&mut loader, true)?;
        if let Some(e) = loader.error.take() {
            return Err(e);
        }
        Ok(loader.into_documents())
    }
}

impl<'input, Node, S> YamlLoader<'input, Node, S>
where
    Node: LoadableYamlNode<'input>,
    S: Schema,
{
    /// Create a loader using the given [`Schema`].
    #[must_use]
    pub fn new(schema: S) -> Self {
        Self {
            docs: vec![],
            doc_stack: vec![],
            key_stack: vec![],
            open_depth: 0,
            anchor_map: BTreeMap::new(),
            marker: PhantomData,
            early_parse: true,
            alias_limit: DEFAULT_ALIAS_LIMIT,
            alias_depth_limit: DEFAULT_ALIAS_DEPTH_LIMIT,
            allow_duplicate_keys: false,
            schema,
            error: None,
        }
    }

    /// Create a loader using the given [`Schema`].
    ///
    /// This is an alias for [`YamlLoader::new`].
    #[must_use]
    pub fn with_schema(schema: S) -> Self {
        Self::new(schema)
    }

    /// Set the schema used to resolve scalars.
    pub fn set_schema(&mut self, schema: S) {
        self.schema = schema;
    }

    /// Return a reference to the schema used to resolve scalars.
    #[must_use]
    pub fn schema(&self) -> &S {
        &self.schema
    }

    /// Return a mutable reference to the schema used to resolve scalars.
    #[must_use]
    pub fn schema_mut(&mut self) -> &mut S {
        &mut self.schema
    }

    /// Whether to parse scalars into their value while loading a YAML.
    ///
    /// If set to `true` (default), the loader will attempt to parse scalars into [`Scalar`]s. The
    /// loaded [`Yaml`] nodes will use the [`Value`] variant.
    /// If set to `false`, the loader will skip scalar parsing and only store the string
    /// representation in [`Representation`].
    ///
    /// [`Value`]: Yaml::Value
    /// [`Representation`]: Yaml::Representation
    /// [`Scalar`]: crate::Scalar
    pub fn early_parse(&mut self, enabled: bool) {
        self.early_parse = enabled;
    }

    /// Whether to accept mappings with duplicate keys while loading a YAML.
    ///
    /// The YAML specification mandates that keys in a mapping be unique. If set to `false`
    /// (default), the loader errors out when a key appears twice in the same mapping. If set to
    /// `true`, the loader keeps the last of the values associated with the key, as it did prior to
    /// duplicate key detection being introduced.
    pub fn allow_duplicate_keys(&mut self, enabled: bool) {
        self.allow_duplicate_keys = enabled;
    }

    /// Return the first error that was encountered while loading, if any.
    ///
    /// Events fed to the loader after an error occurred are ignored. The documents returned by
    /// [`into_documents`] must not be used if this returns `Some`.
    ///
    /// [`into_documents`]: YamlLoader::into_documents
    #[must_use]
    pub fn error(&self) -> Option<&ScanError> {
        self.error.as_ref()
    }

    /// Set the maximum number of nodes that anchor alias expansion may produce.
    ///
    /// Resolving an [`Event::Alias`] clones the anchor's already-built subtree. Without a
    /// limit, a handful of nested anchors can be crafted to expand into an exponential
    /// number of nodes (a "billion laughs" attack), exhausting memory: see
    /// <https://github.com/saphyr-rs/saphyr/issues/109>. This budget bounds the total
    /// number of nodes that may be produced via alias resolution across the whole load,
    /// beyond which loading fails with a [`ScanError`]. When [`Self::allow_duplicate_keys`]
    /// is enabled, overwritten mapping entries are counted cumulatively rather than
    /// subtracted. Defaults to `100000`.
    pub fn alias_limit(&mut self, alias_limit: usize) {
        self.alias_limit = alias_limit;
    }

    /// Set the maximum nesting depth of a node produced by anchor alias expansion.
    ///
    /// Resolving an [`Event::Alias`] inserts a copy of the anchor's subtree at the position of
    /// the alias. A chain of anchors, each aliasing the previous one from deep inside its own
    /// nesting, can make the loaded tree far deeper than the input, beyond the nesting limits
    /// of the parser. Cloning, dropping, comparing, hashing or emitting such a tree recurses
    /// once per level and overflows the stack.
    ///
    /// Loading fails with a [`ScanError`] when an alias would place a node deeper than this
    /// limit, counting the root of the document as depth 1. Defaults to `512`. Nesting that
    /// does not come from aliases is bounded by the parser instead (see
    /// [`ParseOptions::max_block_depth`]), so an alias is also rejected when it is used more
    /// than 512 levels deep in such a document, even if the anchor itself is small.
    ///
    /// [`ParseOptions::max_block_depth`]: saphyr_parser::ParseOptions::max_block_depth
    pub fn alias_depth_limit(&mut self, alias_depth_limit: usize) {
        self.alias_depth_limit = alias_depth_limit;
    }

    /// Return the document nodes from `self`, consuming it in the process.
    #[must_use]
    pub fn into_documents(self) -> Vec<Node> {
        self.docs
    }
}

impl<'input, Node> YamlLoader<'input, Node, CoreSchema>
where
    Node: LoadableYamlNode<'input>,
{
    /// Create a loader using the core schema.
    ///
    /// This inherent method preserves type inference for the historical
    /// `YamlLoader::default()` call syntax. Use [`Default::default`] when a different default
    /// schema type is needed.
    #[allow(clippy::should_implement_trait)]
    #[must_use]
    pub fn default() -> Self {
        Self::new(CoreSchema)
    }
}

impl<'input, Node, S> SpannedEventReceiver<'input> for YamlLoader<'input, Node, S>
where
    Node: LoadableYamlNode<'input>,
    S: Schema,
{
    fn on_event(&mut self, ev: Event<'input>, span: Span) {
        // Once an error occurred, the state of the loader is not to be trusted. Ignore the rest of
        // the stream and keep the first error around for `load_from_parser` to return.
        if self.error.is_some() {
            return;
        }
        if let Err(e) = self.on_event_impl(ev, span) {
            self.error = Some(e);
        }
    }
}

impl<'input, Node, S> YamlLoader<'input, Node, S>
where
    Node: LoadableYamlNode<'input>,
    S: Schema,
{
    fn on_event_impl(&mut self, ev: Event<'input>, span: Span) -> Result<(), ScanError> {
        let mark = span.start;
        match ev {
            Event::DocumentStart(_) | Event::Nothing | Event::StreamStart | Event::StreamEnd => {
                // do nothing
            }
            Event::DocumentEnd => {
                match self.doc_stack.len() {
                    // empty document
                    0 => self
                        .docs
                        .push(Node::from_bare_yaml(Yaml::BadValue).with_span(span)),
                    1 => self.docs.push(self.doc_stack.pop().unwrap().0),
                    _ => unreachable!(),
                }
            }
            Event::SequenceStart(aid, tag) => {
                self.open_depth = self.open_depth.saturating_add(levels(tag.as_ref()));
                self.doc_stack.push((
                    Node::from_bare_yaml(Yaml::Sequence(Vec::new())).with_start_marker(mark),
                    aid,
                    tag,
                    1,
                    1,
                ));
            }
            Event::MappingStart(aid, tag) => {
                self.open_depth = self.open_depth.saturating_add(levels(tag.as_ref()));
                self.doc_stack.push((
                    Node::from_bare_yaml(Yaml::Mapping(Mapping::new())).with_start_marker(mark),
                    aid,
                    tag,
                    1,
                    1,
                ));
                self.key_stack.push((None, mark, 0));
            }
            Event::MappingEnd | Event::SequenceEnd => {
                if ev == Event::MappingEnd {
                    self.key_stack.pop().unwrap();
                }

                let (mut node, anchor_id, tag, node_count, mut height) =
                    self.doc_stack.pop().unwrap();
                self.open_depth = self.open_depth.saturating_sub(levels(tag.as_ref()));
                node = node.with_end_marker(span.end);
                if let Some(tag) = tag {
                    if !tag.is_yaml_core_schema() {
                        node = node.into_tagged(tag);
                        // The `Tagged` wrapper is one more level of nesting.
                        height = height.saturating_add(1);
                    }
                }
                self.insert_new_node(node, node_count, height, anchor_id, None, mark)?;
            }
            Event::Scalar(v, style, aid, tag) => {
                // A scalar with a non-core tag may be wrapped in `Tagged`, which adds a level.
                let height = levels(tag.as_ref());
                let node = if self.early_parse {
                    Yaml::value_from_cow_and_metadata_with_schema(
                        v,
                        style,
                        tag.as_ref(),
                        &self.schema,
                    )
                } else {
                    Yaml::Representation(v, style, tag.clone())
                };
                let height = if self.early_parse {
                    if matches!(&node, Yaml::Tagged(..)) {
                        2
                    } else {
                        1
                    }
                } else {
                    height
                };
                self.insert_new_node(
                    Node::from_bare_yaml(node).with_span(span),
                    1,
                    height,
                    aid,
                    tag,
                    mark,
                )?;
            }
            Event::Alias(id) => {
                let (node, node_count, height) = self.resolve_alias(id, mark);
                self.insert_new_node(node.with_span(span), node_count, height, 0, None, mark)?;
            }
        }
        Ok(())
    }

    fn insert_new_node(
        &mut self,
        mut node: Node,
        node_count: usize,
        height: usize,
        anchor_id: usize,
        tag: Option<Cow<'input, Tag>>,
        mark: Marker,
    ) -> Result<(), ScanError> {
        // valid anchor id starts from 1
        if anchor_id > 0 {
            self.anchor_map
                .insert(anchor_id, (node.clone(), node_count, height));
        }
        if let Some((parent_node, _, _, parent_count, parent_height)) = self.doc_stack.last_mut() {
            *parent_height = (*parent_height).max(height.saturating_add(1));
            if let Some(tag) = tag {
                if (node.is_sequence() || node.is_mapping()) && !tag.is_yaml_core_schema() {
                    node = node.into_tagged(tag);
                }
            }
            if parent_node.is_sequence() {
                parent_node.sequence_mut().push(node);
                *parent_count = parent_count.saturating_add(node_count);
            } else if parent_node.is_mapping() {
                let (cur_key, key_mark, key_count) = self.key_stack.last_mut().unwrap();
                if let Some(key) = cur_key.take() {
                    // current node is a value
                    let key_mark = *key_mark;
                    let entry_count = key_count.saturating_add(node_count);
                    *key_count = 0;
                    let hash = parent_node.mapping_mut();
                    if hash.insert(key.into(), node).is_some() && !self.allow_duplicate_keys {
                        return Err(ScanError::new_str(key_mark, "duplicated key in mapping"));
                    }
                    *parent_count = parent_count.saturating_add(entry_count);
                } else {
                    // current node is a key
                    *cur_key = Some(node);
                    *key_mark = mark;
                    *key_count = node_count;
                }
            }
        } else {
            self.doc_stack
                .push((node, anchor_id, tag, node_count, height));
        }
        Ok(())
    }

    /// Resolve an [`Event::Alias`] by cloning the referenced anchor's subtree.
    ///
    /// Returns a `BadValue` node, without cloning, if the anchor is unknown, if cloning
    /// it would push the total number of alias-produced nodes past `self.alias_limit`, or if
    /// the copy would nest nodes deeper than `self.alias_depth_limit` (in which case
    /// `self.error` is set, once). Each anchor's cumulative node count—including
    /// mapping keys (and any overwritten duplicate entries) as well as values and sequence
    /// elements—is tracked while the anchor is built, so the budget check is O(1) and cannot
    /// be bypassed via key-side fan-out. See
    /// <https://github.com/saphyr-rs/saphyr/issues/109> and
    /// <https://github.com/saphyr-rs/saphyr/issues/167>.
    fn resolve_alias(&mut self, id: usize, mark: Marker) -> (Node, usize, usize) {
        if self.error.is_some() {
            return (Node::from_bare_yaml(Yaml::BadValue), 1, 1);
        }
        let Some((existing, node_count, height)) = self.anchor_map.get(&id) else {
            return (Node::from_bare_yaml(Yaml::BadValue), 1, 1);
        };
        let (node_count, height) = (*node_count, *height);
        // The open collections in `doc_stack` are the ancestors of the alias.
        if self.open_depth.saturating_add(height) > self.alias_depth_limit {
            self.error = Some(ScanError::new_str(
                mark,
                "alias expansion exceeded the maximum nesting depth",
            ));
            return (Node::from_bare_yaml(Yaml::BadValue), 1, 1);
        }
        if let Some(remaining) = self.alias_limit.checked_sub(node_count) {
            self.alias_limit = remaining;
            (existing.clone(), node_count, height)
        } else {
            self.error = Some(ScanError::new_str(
                mark,
                "alias expansion exceeded the maximum node budget (possible billion-laughs attack)",
            ));
            (Node::from_bare_yaml(Yaml::BadValue), 1, 1)
        }
    }
}

/// The number of levels a node with the given tag takes up in the loaded tree: 2 if a non-core
/// tag wraps it in a `Tagged` node, 1 otherwise.
fn levels(tag: Option<&Cow<'_, Tag>>) -> usize {
    if tag.is_some_and(|tag| !tag.is_yaml_core_schema()) {
        2
    } else {
        1
    }
}

impl<'input, Node, S> Default for YamlLoader<'input, Node, S>
where
    Node: LoadableYamlNode<'input>,
    S: Schema + Default,
{
    fn default() -> Self {
        Self::new(S::default())
    }
}

/// An error that happened when loading a YAML document.
#[derive(Debug, Clone, Error)]
#[non_exhaustive]
pub enum LoadError {
    /// An I/O error.
    #[cfg(feature = "encoding")]
    #[error("{0}")]
    IO(#[source] Arc<std::io::Error>),
    /// An error within the scanner. This indicates a malformed YAML input.
    #[error("{0}")]
    Scan(#[source] ScanError),
    /// A decoding error (e.g.: Invalid UTF-8).
    #[error("{0}")]
    Decode(Cow<'static, str>),
}

#[cfg(feature = "encoding")]
impl From<std::io::Error> for LoadError {
    fn from(error: std::io::Error) -> Self {
        LoadError::IO(Arc::new(error))
    }
}
