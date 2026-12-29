use crate::message::CiError;

/// Reads fields of 7-bit bytes, with the lowest bits first.
pub(crate) struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub(crate) fn bytes(&mut self, count: usize) -> Result<&'a [u8], CiError> {
        let (bytes, rest) = self.0.split_at_checked(count).ok_or(CiError::TooShort)?;
        self.0 = rest;
        Ok(bytes)
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], CiError> {
        let mut array = [0; N];
        array.copy_from_slice(self.bytes(N)?);
        Ok(array)
    }

    pub(crate) fn byte(&mut self) -> Result<u8, CiError> {
        Ok(self.array::<1>()?[0])
    }

    /// 14 bits
    pub(crate) fn short(&mut self) -> Result<u16, CiError> {
        let [low, high] = self.array()?;
        Ok(u16::from(high) << 7 | u16::from(low))
    }

    /// 28 bits
    pub(crate) fn long(&mut self) -> Result<u32, CiError> {
        let bytes = self.array::<4>()?;
        Ok(bytes
            .iter()
            .rev()
            .fold(0, |number, byte| number << 7 | u32::from(*byte)))
    }

    /// A length of 14 bits and that many bytes.
    pub(crate) fn block(&mut self) -> Result<&'a [u8], CiError> {
        let count = self.short()?;
        self.bytes(usize::from(count))
    }
}

pub(crate) fn put_short(out: &mut Vec<u8>, value: u16) {
    out.extend([value as u8 & 0x7F, (value >> 7) as u8 & 0x7F]);
}

pub(crate) fn put_long(out: &mut Vec<u8>, value: u32) {
    out.extend([0, 7, 14, 21].map(|shift| (value >> shift) as u8 & 0x7F));
}

/// Writes a length of 14 bits and the bytes, without those that the length cannot count.
pub(crate) fn put_block(out: &mut Vec<u8>, bytes: &[u8]) {
    let bytes = &bytes[..bytes.len().min(0x3FFF)];
    put_short(out, bytes.len() as u16);
    put_data(out, bytes);
}

pub(crate) fn put_data(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend(bytes.iter().map(|byte| byte & 0x7F));
}
