use super::*;

/// Host-backed, read-only document view.
///
/// This type never stores document bytes. Every slice and boundary probe is
/// answered by `document_read`, which keeps the host document authoritative and
/// lets tree-sitter streaming callbacks parse in chunks.
pub(crate) struct HostText {
    pub(super) host: HostBinding,
    pub(super) document: u64,
    pub(super) version: u64,
    pub(super) len: usize,
    pub(super) error: AtomicI32,
}

impl HostText {
    /// Creates a view for one document version and queries its byte length.
    pub(crate) fn new(host: HostBinding, document: u64, version: u64) -> Result<Self, i32> {
        let length = host.document_length(document, version)?;
        let len = usize::try_from(length).map_err(|_| ManjaStatus::LIMIT)?;
        Ok(Self {
            host,
            document,
            version,
            len,
            error: AtomicI32::new(ManjaStatus::OK),
        })
    }

    #[allow(dead_code)]
    /// Releases this read-only host document view.
    pub(crate) fn destroy(self) {}

    /// Returns the first host read error observed by this view, if any.
    pub(crate) fn error_status(&self) -> i32 {
        self.error.load(Ordering::Relaxed)
    }

    pub(super) fn record_error(&self, status: i32) {
        let normalized = HostBinding::normalize_status(status);
        if normalized != ManjaStatus::OK {
            self.error.store(normalized, Ordering::Relaxed);
        }
    }

    pub(super) fn read_raw(&self, range: Range<usize>, out: &mut Vec<u8>) -> Result<(), i32> {
        out.clear();
        if range.start > range.end || range.end > self.len {
            self.record_error(ManjaStatus::INVALID_ARGUMENT);
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        let count = range.end - range.start;
        out.resize(count, 0);
        let mut filled = 0usize;
        while filled < count {
            let offset = (range.start + filled) as u64;
            match self
                .host
                .document_read(self.document, self.version, offset, &mut out[filled..])
            {
                Ok(0) => {
                    self.record_error(ManjaStatus::INTERNAL);
                    return Err(ManjaStatus::INTERNAL);
                }
                Ok(written) => filled += written,
                Err(status) => {
                    self.record_error(status);
                    return Err(status);
                }
            }
        }
        Ok(())
    }

    pub(super) fn read_byte(&self, offset: usize) -> Option<u8> {
        if offset >= self.len {
            return None;
        }
        let mut byte = [0u8; 1];
        match self
            .host
            .document_read(self.document, self.version, offset as u64, &mut byte)
        {
            Ok(1) => Some(byte[0]),
            Ok(_) => {
                self.record_error(ManjaStatus::INTERNAL);
                None
            }
            Err(status) => {
                self.record_error(status);
                None
            }
        }
    }
}

impl TextSnapshot for HostText {
    fn len(&self) -> usize {
        self.len
    }

    fn slice_to_cow(&self, range: Range<usize>) -> Cow<'_, str> {
        let mut bytes = Vec::new();
        if self.read_raw(range, &mut bytes).is_err() {
            return Cow::Owned(String::new());
        }
        match String::from_utf8(bytes) {
            Ok(text) => Cow::Owned(text),
            Err(_) => {
                self.record_error(ManjaStatus::INVALID_ARGUMENT);
                Cow::Owned(String::new())
            }
        }
    }

    fn is_char_boundary(&self, offset: usize) -> bool {
        if offset > self.len {
            return false;
        }
        if offset == 0 || offset == self.len {
            return true;
        }
        match self.read_byte(offset) {
            Some(byte) => (byte & 0xC0) != 0x80,
            None => false,
        }
    }

    fn point_at(&self, byte_offset: usize) -> LineColumn {
        let offset = byte_offset.min(self.len);
        let mut row = 0usize;
        let mut line_start = 0usize;
        let mut position = 0usize;
        let mut buffer = Vec::new();
        while position < offset {
            let end = (position + 4096).min(offset);
            match self.read_raw(position..end, &mut buffer) {
                Ok(()) => {
                    for (relative, byte) in buffer.iter().enumerate() {
                        if *byte == b'\n' {
                            row += 1;
                            line_start = position + relative + 1;
                        }
                    }
                    position = end;
                }
                Err(_) => break,
            }
        }
        LineColumn::new(row, offset - line_start)
    }
}
