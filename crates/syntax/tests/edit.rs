use std::borrow::Cow;
use std::ops::Range;

use abi::ManjaStatus;
use syntax::{ByteEdit, LineColumn, SyntaxError, SyntaxSession, TextEdit, TextSnapshot};

mod fixture;
use fixture::LanguageFixture;

struct NonMonotonicSnapshot {
    text: String,
}

impl TextSnapshot for NonMonotonicSnapshot {
    fn len(&self) -> usize {
        self.text.len()
    }

    fn slice_to_cow(&self, range: Range<usize>) -> Cow<'_, str> {
        Cow::Borrowed(&self.text[range])
    }

    fn is_char_boundary(&self, offset: usize) -> bool {
        self.text.is_char_boundary(offset)
    }

    fn point_at(&self, byte_offset: usize) -> LineColumn {
        LineColumn::new(0, usize::MAX - byte_offset)
    }
}

#[test]
fn byte_edit_constructors_and_validation() {
    let insert = ByteEdit::insert(2, 3);
    assert_eq!(insert, ByteEdit::new(2, 2, 5));
    let delete = ByteEdit::delete(4, 2);
    assert_eq!(delete, ByteEdit::new(4, 6, 4));
    let replace = ByteEdit::replace(1, 3, 5);
    assert_eq!(replace, ByteEdit::new(1, 4, 6));
    assert_eq!(insert.validate(10), Ok(13));
    assert_eq!(delete.validate(10), Ok(8));
    assert_eq!(replace.validate(10), Ok(12));
    assert_eq!(ByteEdit::new(5, 5, 5).validate(10), Ok(10));
    assert_eq!(replace.clone(), replace);
    assert!(format!("{replace:?}").contains("ByteEdit"));

    let bad_start = ByteEdit::new(5, 4, 5).validate(10);
    assert_eq!(
        bad_start,
        Err(SyntaxError::InvalidEdit(
            "edit start 5 is after old end 4".into()
        ))
    );
    let bad_old_end = ByteEdit::new(0, 11, 0).validate(10);
    assert_eq!(
        bad_old_end,
        Err(SyntaxError::InvalidEdit(
            "edit old end 11 exceeds text length 10".into()
        ))
    );
    let bad_new_end = ByteEdit::new(5, 6, 4).validate(10);
    assert_eq!(
        bad_new_end,
        Err(SyntaxError::InvalidEdit(
            "edit new end 4 is before start 5".into()
        ))
    );
    assert_eq!(
        ByteEdit::new(0, 6, 4)
            .validate(5)
            .unwrap_err()
            .status_code(),
        ManjaStatus::INVALID_ARGUMENT
    );
}

#[test]
fn text_edit_from_byte_edit_positions_and_errors() {
    let old = "fn main() {\n    let x = 1;\n}\n";
    let new = old.replace('1', "42");
    let offset = old.find('1').expect("digit");
    let edit = ByteEdit::replace(offset, 1, 2);
    let text_edit = TextEdit::from_byte_edit(edit, old, &new).expect("text edit");
    assert_eq!(text_edit.start_byte, offset);
    assert_eq!(text_edit.old_end_byte, offset + 1);
    assert_eq!(text_edit.new_end_byte, offset + 2);
    assert_eq!(text_edit.start_position, LineColumn::new(1, 12));
    assert_eq!(text_edit.old_end_position, LineColumn::new(1, 13));
    assert_eq!(text_edit.new_end_position, LineColumn::new(1, 14));

    let multiline_old = "a\nb\n";
    let multiline_new = "a\nx\ny\nb\n";
    let insert = ByteEdit::insert(2, 4);
    let multiplied =
        TextEdit::from_byte_edit(insert, multiline_old, multiline_new).expect("multiline edit");
    assert_eq!(multiplied.start_position, LineColumn::new(1, 0));
    assert_eq!(multiplied.old_end_position, LineColumn::new(1, 0));
    assert_eq!(multiplied.new_end_position, LineColumn::new(3, 0));

    let rope_old = floem_rope::Rope::from(old);
    let rope_new = floem_rope::Rope::from(new.as_str());
    let from_rope = TextEdit::from_byte_edit(edit, &rope_old, &rope_new).expect("rope edit");
    assert_eq!(from_rope, text_edit);

    let mismatch = TextEdit::from_byte_edit(edit, old, old);
    assert_eq!(
        mismatch,
        Err(SyntaxError::InvalidEdit(format!(
            "edit implies new length {}, but new text has length {}",
            old.len() + 1,
            old.len()
        )))
    );

    let unicode_old = "é";
    let unicode_new = "e";
    let unicode_edit = ByteEdit::replace(0, 2, 1);
    assert!(TextEdit::from_byte_edit(unicode_edit, unicode_old, unicode_new).is_ok());
    let split_old = ByteEdit::new(0, 1, 1);
    assert_eq!(
        TextEdit::from_byte_edit(split_old, unicode_old, "ee"),
        Err(SyntaxError::InvalidEdit(
            "edit offsets do not fall on UTF-8 character boundaries".into()
        ))
    );
    let split_new_edit = ByteEdit::new(0, 1, 1);
    assert_eq!(
        TextEdit::from_byte_edit(split_new_edit, "ab", unicode_old),
        Err(SyntaxError::InvalidEdit(
            "edit offsets do not fall on UTF-8 character boundaries".into()
        ))
    );

    let non_monotonic = NonMonotonicSnapshot { text: "ab".into() };
    let reversed_positions = ByteEdit::new(0, 2, 2);
    let error = TextEdit::from_byte_edit(reversed_positions, &non_monotonic, "ab")
        .expect_err("non-monotonic positions");
    assert_eq!(
        error,
        SyntaxError::InvalidEdit("edit start position is after old end position".into())
    );
}

#[test]
fn session_apply_edit_validation_paths() {
    let fixture = LanguageFixture::rust();
    let old = "ab";
    let mut session =
        SyntaxSession::from_descriptor(&fixture.descriptor, 1, old).expect("rust session");

    let length_mismatch = TextEdit {
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 0,
        start_position: LineColumn::new(0, 0),
        old_end_position: LineColumn::new(0, 0),
        new_end_position: LineColumn::new(0, 0),
    };
    assert_eq!(
        session.apply_edit(2, &length_mismatch, "abc"),
        Err(SyntaxError::TextLengthMismatch {
            expected: 2,
            actual: 3
        })
    );

    let char_boundary_edit = TextEdit {
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 1,
        start_position: LineColumn::new(0, 0),
        old_end_position: LineColumn::new(0, 0),
        new_end_position: LineColumn::new(0, 1),
    };
    assert_eq!(
        session.apply_edit(2, &char_boundary_edit, "éa"),
        Err(SyntaxError::InvalidEdit(
            "edit offsets do not fall on UTF-8 character boundaries in new text".into()
        ))
    );

    let non_monotonic_start = TextEdit {
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 0,
        start_position: LineColumn::new(1, 0),
        old_end_position: LineColumn::new(0, 0),
        new_end_position: LineColumn::new(0, 0),
    };
    assert_eq!(
        session.apply_edit(2, &non_monotonic_start, old),
        Err(SyntaxError::InvalidEdit(
            "edit positions are not monotonic".into()
        ))
    );

    let non_monotonic_new_end = TextEdit {
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 0,
        start_position: LineColumn::new(0, 1),
        old_end_position: LineColumn::new(0, 1),
        new_end_position: LineColumn::new(0, 0),
    };
    assert_eq!(
        session.apply_edit(2, &non_monotonic_new_end, old),
        Err(SyntaxError::InvalidEdit(
            "edit positions are not monotonic".into()
        ))
    );

    let wrong_positions = TextEdit {
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 0,
        start_position: LineColumn::new(0, 0),
        old_end_position: LineColumn::new(0, 0),
        new_end_position: LineColumn::new(0, 5),
    };
    assert_eq!(
        session.apply_edit(2, &wrong_positions, old),
        Err(SyntaxError::InvalidEdit(
            "edit positions do not match the new text snapshot".into()
        ))
    );
    assert_eq!(session.version(), 1);
    assert_eq!(session.text_len(), 2);
}
