use std::collections::HashMap;
use std::iter;
use std::ops::Range;

use tree_sitter::{Node, Parser, Query, QueryCursor, StreamingIterator, Tree};
use tree_sitter_highlight::{HighlightEvent, Highlighter};

use crate::SyntaxError;
use crate::runtime::{LanguageRuntime, STANDARD_HIGHLIGHT_NAMES, resolve_runtime};
use crate::session::parse_with_snapshot;
use crate::snapshot::{HighlightId, HighlightSet, HighlightSpan};
use crate::text::{TextSnapshot, validate_range};

const MAX_INJECTION_DEPTH: usize = 8;

/// Returns a tree-sitter text provider that slices nodes out of a snapshot
/// without materializing the whole document.
pub(crate) fn text_provider<'a, T: TextSnapshot + ?Sized>(
    text: &'a T,
) -> impl FnMut(Node) -> iter::Once<Vec<u8>> + 'a {
    move |node: Node<'_>| {
        let range = node.byte_range();
        let len = text.len();
        let bytes = if range.start <= range.end
            && range.end <= len
            && text.is_char_boundary(range.start)
            && text.is_char_boundary(range.end)
        {
            text.slice_to_cow(range).into_owned().into_bytes()
        } else {
            Vec::new()
        };
        iter::once(bytes)
    }
}

struct HighlightBuilder {
    name_to_id: HashMap<String, HighlightId>,
    names: Vec<String>,
    spans: Vec<HighlightSpan>,
}

impl HighlightBuilder {
    fn new() -> Self {
        Self {
            name_to_id: HashMap::new(),
            names: Vec::new(),
            spans: Vec::new(),
        }
    }

    fn intern(&mut self, name: &str) -> HighlightId {
        if let Some(id) = self.name_to_id.get(name) {
            return *id;
        }
        let id = HighlightId(self.names.len() as u32);
        self.names.push(name.to_owned());
        self.name_to_id.insert(name.to_owned(), id);
        id
    }

    fn push(&mut self, name: &str, start: usize, end: usize) {
        if start >= end {
            return;
        }
        let highlight = self.intern(name);
        self.spans.push(HighlightSpan {
            start_byte: start,
            end_byte: end,
            highlight,
        });
    }

    fn finish(self) -> HighlightSet {
        HighlightSet::from_raw(self.names, self.spans)
    }
}

fn is_highlight_capture(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('_')
        && name != "none"
        && !name.starts_with("injection.")
        && !name.starts_with("local.")
}

fn node_text<T: TextSnapshot + ?Sized>(text: &T, node: Node) -> String {
    let range = node.byte_range();
    let len = text.len();
    if range.start > range.end
        || range.end > len
        || !text.is_char_boundary(range.start)
        || !text.is_char_boundary(range.end)
    {
        return String::new();
    }
    text.slice_to_cow(range).trim().to_owned()
}

/// Computes semantic highlight spans for `range` from an existing tree,
/// following injections where a target grammar is available.
pub(crate) fn collect_highlights<T: TextSnapshot + ?Sized>(
    runtime: &'static LanguageRuntime,
    tree: &Tree,
    text: &T,
    range: Range<usize>,
) -> Result<HighlightSet, SyntaxError> {
    validate_range(&range, text)?;
    if range.start >= range.end {
        return Ok(HighlightSet::default());
    }
    let mut builder = HighlightBuilder::new();
    collect_highlights_for(&mut builder, runtime, tree, text, range, 0, None)?;
    Ok(builder.finish())
}

fn collect_highlights_for<T: TextSnapshot + ?Sized>(
    builder: &mut HighlightBuilder,
    runtime: &'static LanguageRuntime,
    tree: &Tree,
    text: &T,
    range: Range<usize>,
    depth: usize,
    parent_language: Option<&'static str>,
) -> Result<(), SyntaxError> {
    if let Some(query) = &runtime.highlight_query {
        let mut cursor = QueryCursor::new();
        cursor.set_byte_range(range.clone());
        let provider = text_provider(text);
        let mut matches = cursor.matches(query, tree.root_node(), provider);
        while let Some(query_match) = matches.next() {
            for capture in query_match.captures {
                let index = capture.index as usize;
                let Some(name) = query.capture_names().get(index) else {
                    continue;
                };
                if !is_highlight_capture(name) {
                    continue;
                }
                let start = capture.node.start_byte().max(range.start);
                let end = capture.node.end_byte().min(range.end);
                builder.push(name, start, end);
            }
        }
    }

    if depth >= MAX_INJECTION_DEPTH {
        return Ok(());
    }
    let Some(injection_query) = &runtime.injection_query else {
        return Ok(());
    };
    let mut jobs = Vec::new();
    collect_injection_jobs(
        runtime,
        injection_query,
        tree,
        text,
        &range,
        parent_language,
        &mut jobs,
    );
    for job in jobs {
        let Some(injected_runtime) = resolve_runtime(&job.language) else {
            continue;
        };
        let mut parser = Parser::new();
        if parser.set_language(&injected_runtime.language).is_err() {
            continue;
        }
        if parser.set_included_ranges(&job.ranges).is_err() {
            continue;
        }
        let Some(injected_tree) = parse_with_snapshot(&mut parser, text, None) else {
            continue;
        };
        collect_highlights_for(
            builder,
            injected_runtime,
            &injected_tree,
            text,
            job.visible_range,
            depth + 1,
            Some(runtime.definition.id),
        )?;
    }
    Ok(())
}

struct InjectionJob {
    language: String,
    ranges: Vec<tree_sitter::Range>,
    visible_range: Range<usize>,
}

#[allow(clippy::too_many_arguments)]
fn collect_injection_jobs<T: TextSnapshot + ?Sized>(
    runtime: &'static LanguageRuntime,
    query: &'static Query,
    tree: &Tree,
    text: &T,
    visible_range: &Range<usize>,
    parent_language: Option<&'static str>,
    jobs: &mut Vec<InjectionJob>,
) {
    let mut cursor = QueryCursor::new();
    cursor.set_byte_range(visible_range.clone());
    let provider = text_provider(text);
    let mut matches = cursor.matches(query, tree.root_node(), provider);
    let mut combined: HashMap<(usize, String), InjectionJob> = HashMap::new();
    while let Some(query_match) = matches.next() {
        let mut language: Option<String> = None;
        let mut content_nodes: Vec<Node> = Vec::new();
        let mut include_children = false;
        let mut is_combined = false;

        for capture in query_match.captures {
            let index = capture.index as usize;
            let Some(name) = query.capture_names().get(index) else {
                continue;
            };
            match *name {
                "injection.language" => {
                    let value = node_text(text, capture.node);
                    if !value.is_empty() {
                        language = Some(value);
                    }
                }
                "injection.content" => content_nodes.push(capture.node),
                _ => {}
            }
        }

        for property in query.property_settings(query_match.pattern_index) {
            match property.key.as_ref() {
                "injection.language" => {
                    if language.is_none() {
                        language = property.value.as_deref().map(str::to_owned);
                    }
                }
                "injection.self" => {
                    if language.is_none() {
                        language = Some(runtime.definition.id.to_owned());
                    }
                }
                "injection.parent" => {
                    if language.is_none() {
                        language = parent_language.map(str::to_owned);
                    }
                }
                "injection.include-children" => include_children = true,
                "injection.combined" => is_combined = true,
                _ => {}
            }
        }

        let Some(language) = language.filter(|language| !language.is_empty()) else {
            continue;
        };
        let intersects_visible = content_nodes.iter().any(|node| {
            node.end_byte() > visible_range.start && node.start_byte() < visible_range.end
        });
        if !intersects_visible {
            continue;
        }

        let mut ranges = Vec::new();
        let mut content_span: Option<Range<usize>> = None;
        for node in content_nodes {
            let node_range = node.byte_range();
            content_span = Some(match content_span {
                Some(current) => Range {
                    start: current.start.min(node_range.start),
                    end: current.end.max(node_range.end),
                },
                None => node_range,
            });
            collect_content_ranges(node, include_children, &mut ranges);
        }
        let ranges = normalize_ranges(ranges);
        if ranges.is_empty() {
            continue;
        }
        let Some(content_span) = content_span else {
            continue;
        };
        let visible_intersection = Range {
            start: content_span.start.max(visible_range.start),
            end: content_span.end.min(visible_range.end),
        };
        if visible_intersection.start >= visible_intersection.end {
            continue;
        }

        if is_combined {
            let key = (query_match.pattern_index, language.clone());
            match combined.get_mut(&key) {
                Some(job) => {
                    job.ranges.extend(ranges);
                    job.ranges = normalize_ranges(std::mem::take(&mut job.ranges));
                    job.visible_range.start =
                        job.visible_range.start.min(visible_intersection.start);
                    job.visible_range.end = job.visible_range.end.max(visible_intersection.end);
                }
                None => {
                    combined.insert(
                        key,
                        InjectionJob {
                            language,
                            ranges,
                            visible_range: visible_intersection,
                        },
                    );
                }
            }
        } else {
            jobs.push(InjectionJob {
                language,
                ranges,
                visible_range: visible_intersection,
            });
        }
    }
    jobs.extend(combined.into_values());
}

fn collect_content_ranges(node: Node, include_children: bool, out: &mut Vec<tree_sitter::Range>) {
    if include_children || node.child_count() == 0 {
        let range = node.range();
        if range.start_byte < range.end_byte {
            out.push(range);
        }
        return;
    }
    let mut cursor = node.walk();
    let mut start_byte = node.start_byte();
    let mut start_point = node.start_position();
    for child in node.named_children(&mut cursor) {
        if child.start_byte() > start_byte {
            out.push(tree_sitter::Range {
                start_byte,
                start_point,
                end_byte: child.start_byte(),
                end_point: child.start_position(),
            });
        }
        if child.end_byte() > start_byte {
            start_byte = child.end_byte();
            start_point = child.end_position();
        }
    }
    if node.end_byte() > start_byte {
        out.push(tree_sitter::Range {
            start_byte,
            start_point,
            end_byte: node.end_byte(),
            end_point: node.end_position(),
        });
    }
}

fn normalize_ranges(mut ranges: Vec<tree_sitter::Range>) -> Vec<tree_sitter::Range> {
    ranges.retain(|range| range.start_byte < range.end_byte);
    ranges.sort_by_key(|range| (range.start_byte, range.end_byte));
    let mut result: Vec<tree_sitter::Range> = Vec::new();
    for range in ranges {
        if let Some(previous) = result.last_mut() {
            if range.start_byte < previous.end_byte {
                continue;
            }
            if range.start_byte == previous.end_byte && range.start_point == previous.end_point {
                previous.end_byte = range.end_byte;
                previous.end_point = range.end_point;
                continue;
            }
        }
        result.push(range);
    }
    result
}

/// Full-document highlighting through `tree-sitter-highlight`'s `Highlighter`,
/// using the compiled and configured `HighlightConfiguration` (including its
/// locals and injection handling).
pub(crate) fn highlight_contiguous(
    runtime: &'static LanguageRuntime,
    text: &str,
) -> Result<HighlightSet, SyntaxError> {
    let mut highlighter = Highlighter::new();
    let source = text.as_bytes();
    let events = highlighter
        .highlight(&runtime.highlight_config, source, None, |name| {
            resolve_runtime(name).map(|runtime| &runtime.highlight_config)
        })
        .map_err(|error| SyntaxError::Highlight(error.to_string()))?;

    let mut builder = HighlightBuilder::new();
    let mut stack: Vec<(HighlightId, usize)> = Vec::new();
    let mut cursor = 0usize;
    for event in events {
        match event.map_err(|error| SyntaxError::Highlight(error.to_string()))? {
            HighlightEvent::Source { end, .. } => {
                cursor = end;
            }
            HighlightEvent::HighlightStart(highlight) => {
                let name = STANDARD_HIGHLIGHT_NAMES
                    .get(highlight.0)
                    .copied()
                    .unwrap_or("unknown");
                let id = builder.intern(name);
                stack.push((id, cursor));
            }
            HighlightEvent::HighlightEnd => {
                if let Some((highlight, start)) = stack.pop()
                    && start < cursor
                {
                    builder.spans.push(HighlightSpan {
                        start_byte: start,
                        end_byte: cursor,
                        highlight,
                    });
                }
            }
        }
    }
    Ok(builder.finish())
}
