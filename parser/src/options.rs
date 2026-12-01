//! Settings that control how YAML is parsed.

/// Settings that control how YAML is parsed.
///
/// Start from [`ParseOptions::default`], change the settings you need, and give the result to
/// [`Parser::new_with_options`], [`Parser::new_from_str_with_options`] or
/// [`Parser::new_from_iter_with_options`].
///
/// This struct is `#[non_exhaustive]` so that settings can be added without breaking callers. It
/// cannot be built with a struct literal outside of this crate; use the methods below.
///
/// # Example
/// ```
/// use saphyr_parser::{ParseOptions, Parser};
///
/// let options = ParseOptions::default().max_block_depth(1);
/// let mut parser = Parser::new_from_str_with_options("a:\n  b: c\n", options);
/// assert!(parser.any(|event| event.is_err()));
/// ```
///
/// [`Parser::new_with_options`]: crate::Parser::new_with_options
/// [`Parser::new_from_str_with_options`]: crate::Parser::new_from_str_with_options
/// [`Parser::new_from_iter_with_options`]: crate::Parser::new_from_iter_with_options
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ParseOptions {
    /// The maximum number of block collections that may be open at once.
    ///
    /// Parsing fails with a "recursion limit exceeded" error when the input exceeds it. A value
    /// of `0` rejects all block collections. Defaults to
    /// [`ParseOptions::DEFAULT_MAX_BLOCK_DEPTH`].
    ///
    /// This is not a limit on the total nesting depth of a document:
    ///   - Flow collections (`[...]` and `{...}`) are not counted. They have a separate, fixed
    ///     limit.
    ///   - A sequence written at the same indentation as its parent mapping key is not counted.
    ///
    /// [`Parser::load`] recurses once per nested collection, including those not counted here.
    /// The default therefore does not guarantee that `load` fits in a given stack size. Raising this value increases the
    /// stack space it may need, and a large enough value allows untrusted input to overflow the
    /// stack.
    ///
    /// [`Parser::load`]: crate::Parser::load
    pub max_block_depth: usize,
    /// Whether to keep tags across multiple documents. Defaults to `false`.
    ///
    /// See [`Parser::keep_tags`] for details.
    ///
    /// [`Parser::keep_tags`]: crate::Parser::keep_tags
    pub keep_tags: bool,
}

impl ParseOptions {
    /// The default value of [`ParseOptions::max_block_depth`].
    pub const DEFAULT_MAX_BLOCK_DEPTH: usize = 256;

    /// Set [`ParseOptions::max_block_depth`].
    #[must_use]
    pub fn max_block_depth(mut self, value: usize) -> Self {
        self.max_block_depth = value;
        self
    }

    /// Set [`ParseOptions::keep_tags`].
    #[must_use]
    pub fn keep_tags(mut self, value: bool) -> Self {
        self.keep_tags = value;
        self
    }
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            max_block_depth: Self::DEFAULT_MAX_BLOCK_DEPTH,
            keep_tags: false,
        }
    }
}
