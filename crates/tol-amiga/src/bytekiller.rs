//! ByteKiller decompression.
//!
//! All compressed Times of Lore (Amiga) data files use the classic
//! ByteKiller stream layout, which the loader (`load`) and the game
//! programs (`AM-START`, `AM-GAME`) decrunch with the same routine. The
//! stream is read **backwards** from its end, and the output is written
//! backwards from its end:
//!
//! ```text
//! ... compressed longs ... | bits long | checksum | decompressed size
//!                                                    (last 4 bytes)
//! ```
//!
//! The three trailing longs are: decompressed size, XOR checksum of all
//! bit longs (must end at 0), and the first bit long. Bits are taken from
//! the bit long LSB first. When the remaining bits of a long are zero (the
//! highest set bit acts as an end marker), the previous long in the file is
//! loaded, XORed into the checksum, its lowest bit is used, and bit 31 is
//! set as the new marker.
//!
//! Tokens (bits in decode order):
//! - `0 0`: 3-bit count, count+1 literal bytes
//! - `0 1`: 8-bit offset, copy 2 bytes
//! - `1 00`: 9-bit offset, copy 3 bytes
//! - `1 01`: 10-bit offset, copy 4 bytes
//! - `1 10`: 8-bit count, 12-bit offset, copy count+1 bytes
//! - `1 11`: 8-bit count, count+9 literal bytes
//!
//! A copy reads bytes `offset` ahead in the output (already written, since
//! writing goes backwards). `AMERICAN.GRA` and `AMER_END.DAT` hold several
//! streams back to back after a small table of chunk boundaries.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BkError {
    TooShort,
    /// The decompressed size in the footer is implausibly large.
    BadSize(u32),
    Truncated,
    /// A copy referenced data beyond the end of the output.
    BadOffset,
    Checksum(u32),
}

impl fmt::Display for BkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BkError::TooShort => write!(f, "too short for a ByteKiller stream"),
            BkError::BadSize(s) => write!(f, "implausible decompressed size {s}"),
            BkError::Truncated => write!(f, "compressed data ended early"),
            BkError::BadOffset => write!(f, "copy offset out of range"),
            BkError::Checksum(c) => write!(f, "checksum mismatch ({c:#010x})"),
        }
    }
}

impl std::error::Error for BkError {}

/// Largest output accepted (sanity limit).
const MAX_SIZE: u32 = 16 * 1024 * 1024;

struct Bits<'a> {
    src: &'a [u8],
    /// Index just past the next long to read (reading backwards).
    pos: usize,
    bits: u32,
    crc: u32,
}

impl Bits<'_> {
    fn read_long(&mut self) -> Result<u32, BkError> {
        if self.pos < 4 {
            return Err(BkError::Truncated);
        }
        self.pos -= 4;
        Ok(u32::from_be_bytes(
            self.src[self.pos..self.pos + 4].try_into().unwrap(),
        ))
    }

    fn next_bit(&mut self) -> Result<u32, BkError> {
        let mut carry = self.bits & 1;
        self.bits >>= 1;
        if self.bits == 0 {
            self.bits = self.read_long()?;
            self.crc ^= self.bits;
            carry = self.bits & 1;
            self.bits = 0x8000_0000 | (self.bits >> 1);
        }
        Ok(carry)
    }

    fn get(&mut self, n: u32) -> Result<u32, BkError> {
        let mut v = 0;
        for _ in 0..n {
            v = (v << 1) | self.next_bit()?;
        }
        Ok(v)
    }
}

/// Result of decompressing one stream.
#[derive(Debug, Clone)]
pub struct Stream {
    pub data: Vec<u8>,
    /// Start offset of the stream in the input.
    pub start: usize,
    /// End offset (exclusive) of the stream in the input.
    pub end: usize,
}

/// Decompresses the ByteKiller stream that ends at `end` in `src`.
/// Fails if the checksum does not end at zero.
pub fn decompress_ending_at(src: &[u8], end: usize) -> Result<Stream, BkError> {
    if end < 12 || end > src.len() {
        return Err(BkError::TooShort);
    }
    let mut b = Bits {
        src,
        pos: end,
        bits: 0,
        crc: 0,
    };
    let size = b.read_long()?;
    if size == 0 || size > MAX_SIZE {
        return Err(BkError::BadSize(size));
    }
    b.crc = b.read_long()?;
    b.bits = b.read_long()?;
    b.crc ^= b.bits;
    let size = size as usize;
    let mut out = vec![0u8; size];
    // `dst` is the number of bytes already produced at the end of `out`;
    // the next byte is written at out[size - dst - 1].
    let mut dst = size;
    while dst < size + 1 && dst > 0 {
        enum Tok {
            Literal(usize),
            Copy(usize, u32),
        }
        let tok = if b.next_bit()? == 0 {
            if b.next_bit()? == 0 {
                Tok::Literal(b.get(3)? as usize + 1)
            } else {
                Tok::Copy(2, 8)
            }
        } else {
            match b.get(2)? {
                3 => Tok::Literal(b.get(8)? as usize + 9),
                2 => Tok::Copy(b.get(8)? as usize + 1, 12),
                1 => Tok::Copy(4, 10),
                _ => Tok::Copy(3, 9),
            }
        };
        match tok {
            Tok::Literal(count) => {
                let count = count.min(dst);
                for i in 0..count {
                    out[dst - 1 - i] = b.get(8)? as u8;
                }
                dst -= count;
            }
            Tok::Copy(count, offset_bits) => {
                let off = b.get(offset_bits)? as usize;
                let count = count.min(dst);
                for i in 0..count {
                    let d = dst - 1 - i;
                    let s = d + off;
                    if s >= size {
                        return Err(BkError::BadOffset);
                    }
                    out[d] = out[s];
                }
                dst -= count;
            }
        }
    }
    if b.crc != 0 {
        return Err(BkError::Checksum(b.crc));
    }
    Ok(Stream {
        data: out,
        start: b.pos,
        end,
    })
}

/// Decompresses a single ByteKiller stream occupying the whole input.
pub fn decompress(src: &[u8]) -> Result<Vec<u8>, BkError> {
    decompress_ending_at(src, src.len()).map(|s| s.data)
}

/// Splits a file into consecutive ByteKiller streams, scanning from the end.
/// Returns `(header, streams)` where `header` is the leading bytes before
/// the first stream (a chunk-boundary table in `AMERICAN.GRA`).
pub fn split_streams(src: &[u8]) -> (Vec<u8>, Vec<Stream>) {
    let mut end = src.len();
    let mut streams = Vec::new();
    while end >= 12 {
        match decompress_ending_at(src, end) {
            Ok(s) => {
                end = s.start;
                streams.push(s);
            }
            Err(_) => break,
        }
    }
    streams.reverse();
    (src[..end].to_vec(), streams)
}

/// Reads the chunk-boundary table at the start of `AMERICAN.GRA` /
/// `AMER_END.DAT`: a big-endian word `n` (bytes of table that follow),
/// then `n/4` big-endian longs that are memory addresses of the chunk
/// boundaries. Returns file offsets of the boundaries (the load base is
/// chosen so the first boundary is the end of the table).
pub fn chunk_table(header: &[u8]) -> Option<Vec<usize>> {
    if header.len() < 2 {
        return None;
    }
    let n = u16::from_be_bytes([header[0], header[1]]) as usize;
    if n == 0 || n % 4 != 0 || 2 + n != header.len() {
        return None;
    }
    let entries: Vec<u32> = (0..n / 4)
        .map(|i| u32::from_be_bytes(header[2 + 4 * i..6 + 4 * i].try_into().unwrap()))
        .collect();
    let base = entries[0].checked_sub(header.len() as u32)?;
    entries
        .into_iter()
        .map(|e| e.checked_sub(base).map(|v| v as usize))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::hex;

    /// Synthetic streams made by a Python ByteKiller encoder: (stream, output).
    const VECTORS: &[(&str, &str)] = &[
        (
            "05aabc3c811caf4b809395c8042586bf0000000a",
            "adeae109c4a997203975",
        ),
        (
            "00000002191b19140120c4a9c6c6dec4defd037b00000012",
            "61626348656c6c6f48656c6c6f48656c6c6f",
        ),
        (
            "00000002c065d28776a9b538553b197accb998fdb443b83878c790e30693a6aeca07161707931a8b77805786ea5e31b317ed3daa9a29dbd9ea2c78aea8270b277524fcdf2c250e02ce27bc636700136acef32f874409e54f0000004c",
            "0d982e85bb55b672a872637acd7466fcb60e0e8ff18463b0e4b2ba29703474f064ac68f700f5b02b3dc666f45bdeaa2ccaedcd2b5157410e4dee4af2b34f430a073447de636c0e806c957ba6",
        ),
    ];

    #[test]
    fn decodes_synthetic_vectors() {
        for (bk, out) in VECTORS {
            let got = decompress(&hex(bk)).expect("decode");
            assert_eq!(got, hex(out));
        }
    }

    #[test]
    fn splits_back_to_back_streams() {
        let mut f = hex("000000000000");
        let header_len = f.len();
        for (bk, _) in VECTORS {
            f.extend(hex(bk));
        }
        let (hdr, st) = split_streams(&f);
        assert_eq!(hdr.len(), header_len);
        assert_eq!(st.len(), VECTORS.len());
        for (s, (_, out)) in st.iter().zip(VECTORS) {
            assert_eq!(s.data, hex(out));
        }
    }

    #[test]
    fn chunk_table_converts_addresses() {
        let hdr = hex("000c000100000001001000010020");
        assert_eq!(chunk_table(&hdr), Some(vec![0x0e, 0x1e, 0x2e]));
        assert_eq!(chunk_table(&hex("0000")), None);
    }

    #[test]
    fn detects_corruption() {
        let mut bk = hex(VECTORS[0].0);
        bk[2] ^= 0x55;
        assert!(decompress(&bk).is_err());
        assert!(decompress(&[0; 4]).is_err());
    }
}
