use super::*;

/// Extracts outline entries from a language runtime's tags query.
pub(crate) struct OutlineExtractor;

impl OutlineExtractor {
    #[allow(dead_code)]
    /// Creates an outline extractor.
    pub(crate) const fn new() -> Self {
        Self
    }

    #[allow(dead_code)]
    /// Releases this stateless outline extractor.
    pub(crate) const fn destroy(self) {}

    /// Extracts outline entries from the language's tags query, when compiled.
    pub(crate) fn tags<T: TextSnapshot + ?Sized>(
        runtime: &LanguageRuntime,
        tree: &Tree,
        text: &T,
    ) -> Vec<OutlineItem> {
        let Some(query) = &runtime.tags_query else {
            return Vec::new();
        };
        let mut cursor = QueryCursor::new();
        let mut matches = cursor.matches(query, tree.root_node(), NodeTextProvider::new(text));
        let mut items = Vec::new();
        while let Some(query_match) = matches.next() {
            let mut kind: Option<String> = None;
            let mut name_node: Option<tree_sitter::Node> = None;
            let mut definition_node: Option<tree_sitter::Node> = None;
            for capture in query_match.captures {
                let Some(capture_name) = query.capture_names().get(capture.index as usize) else {
                    continue;
                };
                if let Some(definition_kind) = capture_name.strip_prefix("definition.") {
                    kind = Some(definition_kind.to_owned());
                    definition_node = Some(capture.node);
                } else if *capture_name == "name" {
                    name_node = Some(capture.node);
                }
            }
            let (Some(kind), Some(name_node)) = (kind, name_node) else {
                continue;
            };
            let name_range = name_node.byte_range();
            let len = text.len();
            if name_range.start > name_range.end
                || name_range.end > len
                || !text.is_char_boundary(name_range.start)
                || !text.is_char_boundary(name_range.end)
            {
                continue;
            }
            let name = text.slice_to_cow(name_range).trim().to_owned();
            if name.is_empty() {
                continue;
            }
            let span = definition_node.unwrap_or(name_node);
            items.push(OutlineItem::new(
                name,
                kind,
                span.start_byte(),
                span.end_byte(),
                span.start_position().row,
                span.end_position().row,
            ));
        }
        items.sort();
        items.dedup();
        items
    }
}
