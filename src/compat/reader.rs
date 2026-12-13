//! One checked byte cursor for the native import adapters. Each adapter
//! supplies its record diagnostics and parses its own text fields.
use legacy_format::{ByteReader, ReadError};
use std::marker::PhantomData;

pub(crate) trait Record {
    const TRUNCATED: &'static str;
    const OVERFLOW: &'static str = Self::TRUNCATED;

    fn error(error: ReadError) -> String {
        match error {
            ReadError::Overflow => Self::OVERFLOW,
            ReadError::Truncated => Self::TRUNCATED,
        }
        .into()
    }
}

pub(crate) struct Reader<'a, R>(pub(crate) ByteReader<'a>, PhantomData<R>);

impl<'a, R: Record> Reader<'a, R> {
    pub(crate) const fn new(bytes: &'a [u8]) -> Self {
        Self::at(bytes, 0)
    }

    pub(crate) const fn at(bytes: &'a [u8], offset: usize) -> Self {
        Self(ByteReader::at(bytes, offset), PhantomData)
    }

    pub(crate) const fn bytes(&self) -> &'a [u8] {
        self.0.bytes()
    }

    pub(crate) const fn offset(&self) -> usize {
        self.0.offset()
    }

    pub(crate) fn set_offset(&mut self, offset: usize) {
        self.0.set_offset(offset);
    }

    pub(crate) fn take(&mut self, length: usize) -> Result<&'a [u8], String> {
        self.0.take(length).map_err(R::error)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, String> {
        self.0.u8().map_err(R::error)
    }

    pub(crate) fn u16(&mut self) -> Result<u16, String> {
        self.0.u16().map_err(R::error)
    }

    pub(crate) fn i16(&mut self) -> Result<i16, String> {
        self.0.i16().map_err(R::error)
    }

    pub(crate) fn u32(&mut self) -> Result<u32, String> {
        self.0.u32().map_err(R::error)
    }

    pub(crate) fn i32(&mut self) -> Result<i32, String> {
        self.0.i32().map_err(R::error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DefaultOverflow;
    impl Record for DefaultOverflow {
        const TRUNCATED: &'static str = "Record is truncated.";
    }

    struct DistinctOverflow;
    impl Record for DistinctOverflow {
        const TRUNCATED: &'static str = "Record is truncated.";
        const OVERFLOW: &'static str = "Record offset overflowed.";
    }

    #[test]
    fn record_error_uses_truncated_fallback_unless_overflow_is_overridden() {
        assert_eq!(
            DefaultOverflow::error(ReadError::Truncated),
            "Record is truncated."
        );
        assert_eq!(
            DefaultOverflow::error(ReadError::Overflow),
            "Record is truncated."
        );
        assert_eq!(
            DistinctOverflow::error(ReadError::Truncated),
            "Record is truncated."
        );
        assert_eq!(
            DistinctOverflow::error(ReadError::Overflow),
            "Record offset overflowed."
        );
    }
}
