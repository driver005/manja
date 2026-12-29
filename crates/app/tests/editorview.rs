use super::*;
use crate::highlight::TokenClass;

#[test]
fn token_runs_cover_text_and_apply_spans() {
    let mono = font(EDITOR_FONT_FAMILY);
    let text = "fn x";
    let base_runs = build_line_runs(text, &[], &mono);
    assert_eq!(base_runs.len(), 1);
    assert_eq!(base_runs[0].len, text.len());
    assert_eq!(base_runs[0].color, color(COLOR_TEXT));

    let spans = TokenSpan::normalize(
        text,
        &[
            TokenSpan::new(0, 2, TokenClass::Keyword),
            TokenSpan::new(3, 4, TokenClass::Variable),
        ],
    );
    let runs = build_line_runs(text, &spans, &mono);
    assert_eq!(runs.iter().map(|run| run.len).sum::<usize>(), text.len());
    assert_eq!(runs[0].color, color(token_color(TokenClass::Keyword)));
    assert_eq!(runs[1].len, 1);
    assert_eq!(runs[1].color, color(COLOR_TEXT));
    assert_eq!(runs[2].color, color(token_color(TokenClass::Variable)));
}

#[test]
fn empty_lines_need_no_runs() {
    let mono = font(EDITOR_FONT_FAMILY);
    assert!(build_line_runs("", &[], &mono).is_empty());
}

#[test]
fn token_colors_cover_every_semantic_class() {
    let cases = [
        (TokenClass::Keyword, 0x569cd6),
        (TokenClass::Tag, 0x569cd6),
        (TokenClass::String, 0xce9178),
        (TokenClass::Comment, 0x6a9955),
        (TokenClass::Number, 0xb5cea8),
        (TokenClass::Function, 0xdcdcaa),
        (TokenClass::Type, 0x4ec9b0),
        (TokenClass::Variable, 0x9cdcfe),
        (TokenClass::Attribute, 0x9cdcfe),
        (TokenClass::Constant, 0x4fc1ff),
        (TokenClass::Operator, COLOR_TEXT),
        (TokenClass::Other, COLOR_TEXT),
        (TokenClass::Punctuation, 0x808080),
        (TokenClass::Invalid, 0xf44747),
    ];
    for (class, expected) in cases {
        assert_eq!(token_color(class), expected, "class {class:?}");
    }
}

#[test]
fn clamp_boundary_snaps_indices_into_text() {
    let text = "é😀z";
    assert_eq!(clamp_boundary(text, 0), 0);
    assert_eq!(clamp_boundary(text, 1), 0);
    assert_eq!(clamp_boundary(text, 2), 2);
    assert_eq!(clamp_boundary(text, 3), 2);
    assert_eq!(clamp_boundary(text, 5), 2);
    assert_eq!(clamp_boundary(text, 6), 6);
    assert_eq!(clamp_boundary(text, 7), 7);
    assert_eq!(clamp_boundary(text, 999), 7);
}

#[test]
fn line_runs_cover_span_with_no_unstyled_gaps() {
    let mono = font(EDITOR_FONT_FAMILY);
    let text = "abcdef";
    let spans = TokenSpan::normalize(
        text,
        &[
            TokenSpan::new(1, 3, TokenClass::Keyword),
            TokenSpan::new(3, 5, TokenClass::Keyword),
        ],
    );
    let runs = build_line_runs(text, &spans, &mono);
    assert_eq!(runs.iter().map(|run| run.len).sum::<usize>(), text.len());
    assert_eq!(runs[0].len, 1);
    assert_eq!(runs[0].color, color(COLOR_TEXT));
    assert_eq!(runs[1].len, 2);
    assert_eq!(runs[1].color, color(token_color(TokenClass::Keyword)));
    assert_eq!(runs[2].len, 2);
    assert_eq!(runs[2].color, color(token_color(TokenClass::Keyword)));
    assert_eq!(runs[3].len, 1);
    assert_eq!(runs[3].color, color(COLOR_TEXT));
}
