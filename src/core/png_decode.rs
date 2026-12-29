//! Reads PNG images, as map tiles are served: 8 bits a channel, of any color type, not interlaced.
//!
//! The images come from the network, so nothing in them is trusted: their size is capped, the
//! decompressed data never outgrows what the size calls for, and checksums are verified.

use std::fmt;

use crate::core::map_tiles::RgbaImage;

/// The longest side of an image that is read.
pub const MAX_SIDE: u32 = 2048;

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
const OPAQUE: u8 = 0xFF;

/// Why an image could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PngError {
    /// The data doesn't start like a PNG image.
    NotPng,
    /// The data ends too soon.
    Truncated,
    /// The image is valid, but of a kind that isn't read.
    Unsupported(&'static str),
    /// A side is 0 or over [`MAX_SIDE`].
    BadSize { width: u32, height: u32 },
    /// A checksum doesn't match.
    BadChecksum,
    /// The data breaks the rules of the format.
    Corrupt(&'static str),
}

impl fmt::Display for PngError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPng => f.write_str("not a PNG image"),
            Self::Truncated => f.write_str("the image is cut short"),
            Self::Unsupported(what) => write!(f, "unsupported image: {what}"),
            Self::BadSize { width, height } => write!(f, "unsupported size: {width}x{height}"),
            Self::BadChecksum => f.write_str("a checksum doesn't match"),
            Self::Corrupt(what) => write!(f, "corrupt image: {what}"),
        }
    }
}

impl std::error::Error for PngError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColorType {
    Gray,
    Rgb,
    Indexed,
    GrayAlpha,
    Rgba,
}

impl ColorType {
    fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Gray,
            2 => Self::Rgb,
            3 => Self::Indexed,
            4 => Self::GrayAlpha,
            6 => Self::Rgba,
            _ => return None,
        })
    }

    /// Bytes of a pixel, each channel being one.
    fn channels(self) -> usize {
        match self {
            Self::Gray | Self::Indexed => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

struct Header {
    width: u32,
    height: u32,
    color: ColorType,
}

/// Decodes a whole PNG file.
pub fn decode(png: &[u8]) -> Result<RgbaImage, PngError> {
    let mut rest = png.strip_prefix(&SIGNATURE).ok_or(PngError::NotPng)?;
    let (kind, data) = next_chunk(&mut rest)?;
    if kind != *b"IHDR" {
        return Err(PngError::Corrupt("the header is missing"));
    }
    let header = parse_header(data)?;

    let mut palette: Option<&[u8]> = None;
    let mut transparency: Option<&[u8]> = None;
    let mut compressed = Vec::new();
    loop {
        let (kind, data) = next_chunk(&mut rest)?;
        match &kind {
            b"IDAT" => compressed.extend_from_slice(data),
            b"PLTE" => {
                if data.is_empty() || data.len() % 3 != 0 || data.len() > 256 * 3 {
                    return Err(PngError::Corrupt("bad palette size"));
                }
                palette = Some(data);
            }
            b"tRNS" => transparency = Some(data),
            b"IEND" => break,
            // An uppercase first letter marks what can't be ignored.
            _ if kind[0].is_ascii_uppercase() => {
                return Err(PngError::Unsupported("unknown critical chunk"));
            }
            _ => {}
        }
    }

    let row_bytes = header.width as usize * header.color.channels();
    let expected = (row_bytes + 1) * header.height as usize;
    let mut data = zlib_decompress(&compressed, expected)?;
    unfilter(&mut data, row_bytes, header.color.channels())?;
    let rows = data.chunks_exact(row_bytes + 1).map(|row| &row[1..]);
    let pixels = to_rgba(rows, &header, palette, transparency)?;
    RgbaImage::new(header.width, header.height, pixels)
        .ok_or(PngError::Corrupt("wrong number of pixels"))
}

/// Takes the next chunk's type and data off `rest`.
fn next_chunk<'a>(rest: &mut &'a [u8]) -> Result<([u8; 4], &'a [u8]), PngError> {
    let (length, after) = rest.split_first_chunk().ok_or(PngError::Truncated)?;
    let length = u32::from_be_bytes(*length) as usize;
    let end = length.checked_add(4).ok_or(PngError::Truncated)?;
    let (checked, after) = after.split_at_checked(end).ok_or(PngError::Truncated)?;
    let (crc, after) = after.split_first_chunk().ok_or(PngError::Truncated)?;
    if crc32(checked) != u32::from_be_bytes(*crc) {
        return Err(PngError::BadChecksum);
    }
    let (kind, data) = checked.split_first_chunk().ok_or(PngError::Truncated)?;
    *rest = after;
    Ok((*kind, data))
}

fn parse_header(data: &[u8]) -> Result<Header, PngError> {
    let &[
        w0,
        w1,
        w2,
        w3,
        h0,
        h1,
        h2,
        h3,
        depth,
        color,
        compression,
        filter,
        interlace,
    ] = data
    else {
        return Err(PngError::Corrupt("bad header size"));
    };
    let width = u32::from_be_bytes([w0, w1, w2, w3]);
    let height = u32::from_be_bytes([h0, h1, h2, h3]);
    let sides = 1..=MAX_SIDE;
    if !sides.contains(&width) || !sides.contains(&height) {
        return Err(PngError::BadSize { width, height });
    }
    let color = ColorType::from_code(color).ok_or(PngError::Corrupt("unknown color type"))?;
    if depth != 8 {
        return Err(PngError::Unsupported("not 8 bits a channel"));
    }
    if compression != 0 || filter != 0 {
        return Err(PngError::Unsupported("unknown compression or filter"));
    }
    if interlace != 0 {
        return Err(PngError::Unsupported("interlaced"));
    }
    Ok(Header {
        width,
        height,
        color,
    })
}

/// Undoes each row's filter in place. A row is its filter's number, then `row_bytes` bytes.
fn unfilter(data: &mut [u8], row_bytes: usize, pixel_bytes: usize) -> Result<(), PngError> {
    let blank = vec![0; row_bytes];
    let mut above: &[u8] = &blank;
    for row in data.chunks_exact_mut(row_bytes + 1) {
        let (filter, row) = row.split_at_mut(1);
        match filter[0] {
            0 => {}
            1 => {
                for i in pixel_bytes..row_bytes {
                    row[i] = row[i].wrapping_add(row[i - pixel_bytes]);
                }
            }
            2 => {
                for (byte, up) in row.iter_mut().zip(above) {
                    *byte = byte.wrapping_add(*up);
                }
            }
            3 => {
                for i in 0..row_bytes {
                    let left = i.checked_sub(pixel_bytes).map_or(0, |at| row[at]);
                    row[i] = row[i].wrapping_add(left.midpoint(above[i]));
                }
            }
            4 => {
                for i in 0..row_bytes {
                    let (left, corner) = i
                        .checked_sub(pixel_bytes)
                        .map_or((0, 0), |at| (row[at], above[at]));
                    row[i] = row[i].wrapping_add(paeth(left, above[i], corner));
                }
            }
            _ => return Err(PngError::Corrupt("unknown row filter")),
        }
        above = row;
    }
    Ok(())
}

/// Whichever of the three is nearest to `left + up - corner`, the earlier one if tied.
fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let (a, b, c) = (i16::from(left), i16::from(up), i16::from(corner));
    let (to_a, to_b, to_c) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
    if to_a <= to_b && to_a <= to_c {
        left
    } else if to_b <= to_c {
        up
    } else {
        corner
    }
}

fn to_rgba<'a>(
    rows: impl Iterator<Item = &'a [u8]>,
    header: &Header,
    palette: Option<&[u8]>,
    transparency: Option<&[u8]>,
) -> Result<Vec<u8>, PngError> {
    let mut pixels = Vec::with_capacity(header.width as usize * header.height as usize * 4);
    let bad_transparency = PngError::Corrupt("bad transparency size");
    match header.color {
        ColorType::Gray => {
            // One 16-bit sample, that of the only transparent color.
            let clear = transparency
                .map(|data| <[u8; 2]>::try_from(data).map(u16::from_be_bytes))
                .transpose()
                .map_err(|_| bad_transparency)?;
            for &gray in rows.flatten() {
                let alpha = alpha_unless(clear == Some(u16::from(gray)));
                pixels.extend([gray, gray, gray, alpha]);
            }
        }
        ColorType::GrayAlpha => {
            for pixel in rows.flat_map(|row| row.as_chunks::<2>().0) {
                pixels.extend([pixel[0], pixel[0], pixel[0], pixel[1]]);
            }
        }
        ColorType::Rgb => {
            let clear = transparency
                .map(<[u8; 6]>::try_from)
                .transpose()
                .map_err(|_| bad_transparency)?;
            for pixel in rows.flat_map(|row| row.as_chunks::<3>().0) {
                let &[r, g, b] = pixel;
                let alpha = alpha_unless(clear == Some([0, r, 0, g, 0, b]));
                pixels.extend([r, g, b, alpha]);
            }
        }
        ColorType::Rgba => rows.for_each(|row| pixels.extend_from_slice(row)),
        ColorType::Indexed => {
            let palette = palette.ok_or(PngError::Corrupt("the palette is missing"))?;
            let alphas = transparency.unwrap_or_default();
            if alphas.len() > palette.len() / 3 {
                return Err(bad_transparency);
            }
            // Colors past the end of `alphas` are opaque.
            let alphas = alphas.iter().copied().chain(std::iter::repeat(OPAQUE));
            let colors: Vec<[u8; 4]> = palette
                .as_chunks::<3>()
                .0
                .iter()
                .zip(alphas)
                .map(|(rgb, alpha)| [rgb[0], rgb[1], rgb[2], alpha])
                .collect();
            for &index in rows.flatten() {
                let color = colors
                    .get(usize::from(index))
                    .ok_or(PngError::Corrupt("a color isn't in the palette"))?;
                pixels.extend_from_slice(color);
            }
        }
    }
    Ok(pixels)
}

fn alpha_unless(transparent: bool) -> u8 {
    if transparent { 0 } else { OPAQUE }
}

/// Decompresses a zlib stream that must hold exactly `size` bytes.
fn zlib_decompress(data: &[u8], size: usize) -> Result<Vec<u8>, PngError> {
    let (&[method, flags], deflated) = data.split_first_chunk().ok_or(PngError::Truncated)?;
    if method & 0x0F != 8
        || method >> 4 > 7
        || flags & 0x20 != 0
        || !u16::from_be_bytes([method, flags]).is_multiple_of(31)
    {
        return Err(PngError::Corrupt("bad zlib header"));
    }
    let mut bits = Bits::new(deflated);
    let inflated = inflate(&mut bits, size)?;
    let checksum = bits.rest().first_chunk().ok_or(PngError::Truncated)?;
    if adler32(&inflated) != u32::from_be_bytes(*checksum) {
        return Err(PngError::BadChecksum);
    }
    Ok(inflated)
}

/// Reads bits from the lowest of each byte up.
struct Bits<'a> {
    data: &'a [u8],
    held: u32,
    count: u32,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            held: 0,
            count: 0,
        }
    }

    /// The next `count` bits, at most 16, the first one lowest.
    fn take(&mut self, count: u32) -> Result<u16, PngError> {
        while self.count < count {
            let (&byte, rest) = self.data.split_first().ok_or(PngError::Truncated)?;
            self.data = rest;
            self.held |= u32::from(byte) << self.count;
            self.count += 8;
        }
        let bits = self.held & ((1 << count) - 1);
        self.held >>= count;
        self.count -= count;
        Ok(bits as u16)
    }

    /// Skips to the next whole byte. No whole byte is ever held back, as only the bits asked for
    /// are read.
    fn align(&mut self) {
        self.held = 0;
        self.count = 0;
    }

    /// The bytes after the current one.
    fn rest(&self) -> &'a [u8] {
        self.data
    }

    /// The next `count` whole bytes.
    fn bytes(&mut self, count: usize) -> Result<&'a [u8], PngError> {
        self.align();
        let (bytes, rest) = self
            .data
            .split_at_checked(count)
            .ok_or(PngError::Truncated)?;
        self.data = rest;
        Ok(bytes)
    }
}

const MAX_CODE_BITS: usize = 15;
const END_OF_BLOCK: u16 = 256;
/// The least length of each length symbol from 257, and the extra bits added to it.
const LENGTHS: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];
/// The least distance of each distance symbol, and the extra bits added to it.
const DISTANCES: [(u16, u8); 30] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 1),
    (7, 1),
    (9, 2),
    (13, 2),
    (17, 3),
    (25, 3),
    (33, 4),
    (49, 4),
    (65, 5),
    (97, 5),
    (129, 6),
    (193, 6),
    (257, 7),
    (385, 7),
    (513, 8),
    (769, 8),
    (1025, 9),
    (1537, 9),
    (2049, 10),
    (3073, 10),
    (4097, 11),
    (6145, 11),
    (8193, 12),
    (12289, 12),
    (16385, 13),
    (24577, 13),
];
/// The order in which a block gives the lengths of the codes for code lengths.
const LENGTH_CODE_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// A canonical Huffman code.
struct Huffman {
    /// How many codes there are of each length.
    counts: [u16; MAX_CODE_BITS + 1],
    /// The symbols by code.
    symbols: Vec<u16>,
}

impl Huffman {
    /// The code whose symbols have these lengths, 0 for those that aren't used. It must use every
    /// code there is, except that a single symbol, or none, may be all.
    fn new(lengths: &[u8]) -> Result<Self, PngError> {
        let mut counts = [0_u16; MAX_CODE_BITS + 1];
        for &length in lengths {
            counts[usize::from(length)] += 1;
        }
        counts[0] = 0;
        let mut unused = 1_i32;
        for &count in &counts[1..] {
            unused = unused * 2 - i32::from(count);
            if unused < 0 {
                return Err(PngError::Corrupt("too many codes"));
            }
        }
        let used: u16 = counts.iter().sum();
        if unused > 0 && !(used == 0 || used == 1 && counts[1] == 1) {
            return Err(PngError::Corrupt("missing codes"));
        }
        let mut symbols: Vec<u16> = (0..lengths.len() as u16)
            .filter(|&symbol| lengths[usize::from(symbol)] > 0)
            .collect();
        // Stable, so that symbols of the same length stay in order.
        symbols.sort_by_key(|&symbol| lengths[usize::from(symbol)]);
        Ok(Self { counts, symbols })
    }

    fn read(&self, bits: &mut Bits<'_>) -> Result<u16, PngError> {
        // `code` is counted from the first of its length.
        let (mut code, mut index) = (0_usize, 0_usize);
        for &count in &self.counts[1..] {
            let count = usize::from(count);
            code |= usize::from(bits.take(1)?);
            if code < count {
                return Ok(self.symbols[index + code]);
            }
            index += count;
            code = (code - count) << 1;
        }
        Err(PngError::Corrupt("unknown code"))
    }
}

/// Decompresses deflated data that must hold exactly `size` bytes.
fn inflate(bits: &mut Bits<'_>, size: usize) -> Result<Vec<u8>, PngError> {
    let mut out = Vec::with_capacity(size);
    loop {
        let last = bits.take(1)? == 1;
        match bits.take(2)? {
            0 => {
                let &[l0, l1, n0, n1] = bits.bytes(4)? else {
                    return Err(PngError::Truncated);
                };
                let length = u16::from_le_bytes([l0, l1]);
                if length != !u16::from_le_bytes([n0, n1]) {
                    return Err(PngError::Corrupt("bad block length"));
                }
                let bytes = bits.bytes(length.into())?;
                ensure_room(&out, bytes.len(), size)?;
                out.extend_from_slice(bytes);
            }
            1 => {
                let (literals, distances) = fixed_codes()?;
                inflate_block(bits, &literals, &distances, &mut out, size)?;
            }
            2 => {
                let (literals, distances) = dynamic_codes(bits)?;
                inflate_block(bits, &literals, &distances, &mut out, size)?;
            }
            _ => return Err(PngError::Corrupt("unknown block type")),
        }
        if last {
            break;
        }
    }
    if out.len() < size {
        return Err(PngError::Corrupt("too few pixels"));
    }
    Ok(out)
}

fn ensure_room(out: &[u8], more: usize, size: usize) -> Result<(), PngError> {
    if more > size - out.len() {
        return Err(PngError::Corrupt("too many pixels"));
    }
    Ok(())
}

fn fixed_codes() -> Result<(Huffman, Huffman), PngError> {
    let mut lengths = [8_u8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    Ok((Huffman::new(&lengths)?, Huffman::new(&[5; 32])?))
}

/// Reads the codes that a block starts with.
fn dynamic_codes(bits: &mut Bits<'_>) -> Result<(Huffman, Huffman), PngError> {
    let literals = usize::from(bits.take(5)?) + 257;
    let distances = usize::from(bits.take(5)?) + 1;
    let length_codes = usize::from(bits.take(4)?) + 4;
    if literals > 286 || distances > 30 {
        return Err(PngError::Corrupt("too many symbols"));
    }
    let mut lengths = [0_u8; 19];
    for &symbol in &LENGTH_CODE_ORDER[..length_codes] {
        lengths[symbol] = bits.take(3)? as u8;
    }
    let length_code = Huffman::new(&lengths)?;

    // Both codes' lengths are one list, which repeats may straddle.
    let total = literals + distances;
    let mut lengths: Vec<u8> = Vec::with_capacity(total);
    while lengths.len() < total {
        let (length, times) = match length_code.read(bits)? {
            16 => {
                let previous = *lengths
                    .last()
                    .ok_or(PngError::Corrupt("nothing to repeat"))?;
                (previous, 3 + bits.take(2)?)
            }
            17 => (0, 3 + bits.take(3)?),
            18 => (0, 11 + bits.take(7)?),
            length => (length as u8, 1),
        };
        let end = lengths.len() + usize::from(times);
        if end > total {
            return Err(PngError::Corrupt("too many code lengths"));
        }
        lengths.resize(end, length);
    }
    if lengths[usize::from(END_OF_BLOCK)] == 0 {
        return Err(PngError::Corrupt("the block has no end"));
    }
    let (literals, distances) = lengths.split_at(literals);
    Ok((Huffman::new(literals)?, Huffman::new(distances)?))
}

fn inflate_block(
    bits: &mut Bits<'_>,
    literals: &Huffman,
    distances: &Huffman,
    out: &mut Vec<u8>,
    size: usize,
) -> Result<(), PngError> {
    loop {
        let symbol = literals.read(bits)?;
        if symbol == END_OF_BLOCK {
            return Ok(());
        }
        let Some(symbol) = symbol.checked_sub(END_OF_BLOCK + 1) else {
            ensure_room(out, 1, size)?;
            out.push(symbol as u8);
            continue;
        };
        let length = extended(bits, &LENGTHS, symbol)?;
        let symbol = distances.read(bits)?;
        let distance = extended(bits, &DISTANCES, symbol)?;
        let start = out
            .len()
            .checked_sub(distance)
            .ok_or(PngError::Corrupt("a copy starts before the data"))?;
        ensure_room(out, length, size)?;
        // The copy may overlap what it writes, then repeating it.
        for at in start..start + length {
            out.push(out[at]);
        }
    }
}

/// A length or distance: the least one of its symbol, plus the extra bits that follow.
fn extended(bits: &mut Bits<'_>, table: &[(u16, u8)], symbol: u16) -> Result<usize, PngError> {
    let &(least, extra) = table
        .get(usize::from(symbol))
        .ok_or(PngError::Corrupt("unknown length or distance"))?;
    Ok(usize::from(least) + usize::from(bits.take(extra.into())?))
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut index = 0;
    while index < table.len() {
        let mut value = index as u32;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 == 1 {
                0xEDB8_8320 ^ (value >> 1)
            } else {
                value >> 1
            };
            bit += 1;
        }
        table[index] = value;
        index += 1;
    }
    table
};

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(u32::MAX, |crc, &byte| {
        CRC_TABLE[usize::from(crc as u8 ^ byte)] ^ (crc >> 8)
    })
}

fn adler32(data: &[u8]) -> u32 {
    const MODULUS: u32 = 65_521;
    /// The most bytes before the sums could overflow.
    const RUN: usize = 5552;
    let (mut a, mut b) = (1_u32, 0_u32);
    for run in data.chunks(RUN) {
        for &byte in run {
            a += u32::from(byte);
            b += a;
        }
        a %= MODULUS;
        b %= MODULUS;
    }
    b << 16 | a
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const GRAY: u8 = 0;
    const RGB: u8 = 2;
    const INDEXED: u8 = 3;
    const GRAY_ALPHA: u8 = 4;
    const RGBA: u8 = 6;

    /// Writes bits in the order deflate has them.
    #[derive(Default)]
    struct BitWriter {
        bytes: Vec<u8>,
        used: u32,
    }

    impl BitWriter {
        fn put(&mut self, value: u32, count: u32) {
            for bit in 0..count {
                if self.used == 0 {
                    self.bytes.push(0);
                }
                *self.bytes.last_mut().unwrap() |= ((value >> bit & 1) as u8) << self.used;
                self.used = (self.used + 1) % 8;
            }
        }

        /// Huffman codes go highest bit first.
        fn code(&mut self, code: u32, count: u32) {
            for bit in (0..count).rev() {
                self.put(code >> bit & 1, 1);
            }
        }

        /// A symbol of the canonical code with these lengths.
        fn symbol(&mut self, lengths: &[u8], symbol: usize) {
            let length = lengths[symbol];
            assert_ne!(length, 0);
            let mut code = 0;
            for bits in 1..=length {
                let shorter = lengths
                    .iter()
                    .filter(|&&other| other == bits - 1 && bits > 1);
                code = (code + shorter.count() as u32) << 1;
            }
            let before = lengths[..symbol].iter().filter(|&&other| other == length);
            self.code(code + before.count() as u32, length.into());
        }
    }

    #[derive(Clone, Copy, Debug)]
    enum Method {
        Stored,
        Fixed,
        Dynamic,
    }

    /// Bytes as they are, and runs of three as a copy from one byte before.
    fn put_data(out: &mut BitWriter, data: &[u8], literals: &[u8], distances: &[u8]) {
        let mut at = 0;
        while at < data.len() {
            if at > 0 && data[at..].starts_with(&[data[at - 1]; 3]) {
                out.symbol(literals, 257);
                out.symbol(distances, 0);
                at += 3;
            } else {
                out.symbol(literals, data[at].into());
                at += 1;
            }
        }
        out.symbol(literals, END_OF_BLOCK.into());
    }

    fn deflate(data: &[u8], method: Method) -> Vec<u8> {
        let mut out = BitWriter::default();
        match method {
            Method::Stored => {
                // For small images to have several blocks, and large ones not too many.
                let block_size = (data.len() / 64).clamp(100, 0xFFFF);
                let mut blocks = data.chunks(block_size).peekable();
                while let Some(block) = blocks.next() {
                    let length = block.len() as u16;
                    out.bytes.push(u8::from(blocks.peek().is_none()));
                    out.bytes.extend(length.to_le_bytes());
                    out.bytes.extend((!length).to_le_bytes());
                    out.bytes.extend(block);
                }
            }
            Method::Fixed => {
                let mut literals = [8_u8; 288];
                literals[144..256].fill(9);
                literals[256..280].fill(7);
                out.put(0b011, 3);
                put_data(&mut out, data, &literals, &[5; 32]);
            }
            Method::Dynamic => {
                let mut literals = [8_u8; 258];
                literals[254..].fill(9);
                // Lengths 1, 8, 9 and the repeat 16 have a code of two bits each.
                let mut length_code = [0_u8; 19];
                for symbol in [1, 8, 9, 16] {
                    length_code[symbol] = 2;
                }
                out.put(0b101, 3);
                out.put(258 - 257, 5);
                out.put(0, 5);
                out.put(19 - 4, 4);
                for symbol in LENGTH_CODE_ORDER {
                    out.put(length_code[symbol].into(), 3);
                }
                // 254 times 8 is once, 42 repeats of 6 and one 8 more; then four 9.
                out.symbol(&length_code, 8);
                for _ in 0..42 {
                    out.symbol(&length_code, 16);
                    out.put(3, 2);
                }
                out.symbol(&length_code, 8);
                for _ in 0..4 {
                    out.symbol(&length_code, 9);
                }
                out.symbol(&length_code, 1);
                put_data(&mut out, data, &literals, &[1]);
            }
        }
        out.bytes
    }

    fn zlib(data: &[u8], method: Method) -> Vec<u8> {
        let mut out = vec![0x78, 0x01];
        out.extend(deflate(data, method));
        out.extend(adler32(data).to_be_bytes());
        out
    }

    fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let checked = [kind.as_slice(), data].concat();
        [
            (data.len() as u32).to_be_bytes().as_slice(),
            &checked,
            &crc32(&checked).to_be_bytes(),
        ]
        .concat()
    }

    fn header(width: u32, height: u32, color: u8) -> Vec<u8> {
        let mut data = [width.to_be_bytes(), height.to_be_bytes()].concat();
        data.extend([8, color, 0, 0, 0]);
        data
    }

    fn png(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut out = SIGNATURE.to_vec();
        for (kind, data) in chunks {
            out.extend(chunk(kind, data));
        }
        out
    }

    fn filter_rows(
        data: &[u8],
        row_bytes: usize,
        pixel: usize,
        filter: impl Fn(usize) -> u8,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        for (y, row) in data.chunks_exact(row_bytes).enumerate() {
            let above = |x: usize| {
                if y == 0 {
                    0
                } else {
                    data[(y - 1) * row_bytes + x]
                }
            };
            let filter = filter(y);
            out.push(filter);
            for x in 0..row_bytes {
                let (left, corner) = match x.checked_sub(pixel) {
                    Some(at) => (row[at], above(at)),
                    None => (0, 0),
                };
                let guess = match filter {
                    1 => left,
                    2 => above(x),
                    3 => ((u16::from(left) + u16::from(above(x))) / 2) as u8,
                    4 => paeth(left, above(x), corner),
                    _ => 0,
                };
                out.push(row[x].wrapping_sub(guess));
            }
        }
        out
    }

    /// An image with unfiltered rows, and `extra` chunks before its data.
    fn encode(size: [u32; 2], color: u8, data: &[u8], extra: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        encode_as(Method::Fixed, size, color, data, extra)
    }

    fn encode_as(
        method: Method,
        size: [u32; 2],
        color: u8,
        data: &[u8],
        extra: &[(&[u8; 4], &[u8])],
    ) -> Vec<u8> {
        let rows = filter_rows(data, data.len() / size[1] as usize, 1, |_| 0);
        let (header, data) = (header(size[0], size[1], color), zlib(&rows, method));
        let mut chunks: Vec<(&[u8; 4], &[u8])> = vec![(b"IHDR", &header)];
        chunks.extend(extra);
        chunks.extend([(b"IDAT", data.as_slice()), (b"IEND", &[])]);
        png(&chunks)
    }

    /// An RGBA image as a PNG file, for the tests of other modules. Not compressed, as their
    /// images may be large.
    pub(crate) fn encode_rgba(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
        encode_as(Method::Stored, [width, height], RGBA, pixels, &[])
    }

    /// Bytes with runs, slopes and every value.
    fn sample(count: usize) -> Vec<u8> {
        (0..count)
            .map(|i| {
                if i % 50 < 12 {
                    7
                } else {
                    (i * i / 3 + i) as u8
                }
            })
            .collect()
    }

    fn pixels(png: &[u8]) -> Vec<u8> {
        decode(png).unwrap().into_pixels()
    }

    #[test]
    fn checksums_match_known_ones() {
        assert_eq!(crc32(b"123456789"), 3_421_780_262);
        assert_eq!(adler32(b"Wikipedia"), 300_286_872);
    }

    #[test]
    fn every_filter_and_compression_is_undone() {
        let (width, height) = (13, 11);
        let data = sample(width * height * 4);
        let header = header(width as u32, height as u32, RGBA);
        for method in [Method::Stored, Method::Fixed, Method::Dynamic] {
            // 5 mixes them all, and has each one first in some row.
            for filter in 0..=5 {
                let pick = |y: usize| {
                    if filter == 5 {
                        (y * 3 % 5) as u8
                    } else {
                        filter
                    }
                };
                let rows = filter_rows(&data, width * 4, 4, pick);
                let compressed = zlib(&rows, method);
                let png = png(&[(b"IHDR", &header), (b"IDAT", &compressed), (b"IEND", &[])]);
                let image = decode(&png).unwrap();
                assert_eq!((image.width(), image.height()), (13, 11));
                assert_eq!(image.pixels(), data, "{method:?}, filter {filter}");
            }
        }
    }

    #[test]
    fn filters_step_by_whole_pixels() {
        let data = sample(9 * 7 * 3);
        for filter in 0..=4 {
            let rows = filter_rows(&data, 27, 3, |_| filter);
            let png = png(&[
                (b"IHDR", &header(9, 7, RGB)),
                (b"IDAT", &zlib(&rows, Method::Dynamic)),
                (b"IEND", &[]),
            ]);
            let expected: Vec<u8> = data
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255])
                .collect();
            assert_eq!(pixels(&png), expected, "filter {filter}");
        }
    }

    /// `zlib.compress(raw, 9)`, with a dynamic block, as made by zlib itself.
    #[test]
    fn reads_what_zlib_writes() {
        const COMPRESSED: &str = "\
             78da1dd4798cd4e519c0f1e7bd8fdf7bfc767666762ee6dad9ddd9d9d9617676989d5d677755\
             1483c1a058540a05a15aabf5a8d6d66a6d6d1545f14231180c090991785f351a89a44402a1a5\
             5eadad2d2d29916068301a8d46a3b1b193f9ff93ef93bc6f9e07000001a28015901068125809\
             f80488d3415e00ea32d03743b005cc53600f80fb007cd717009d05f84a205b80ee017602785f\
             cf5f0fea71d0472008c12c05bb11dc1b3d7f06a08d80ffd4ebaf02f638f0cf4000e94e452030\
             3104f753966174848ba6e08ba5fa9e9257e8e0d6406f35f6596b0e397fc23b12a2521f9c1321\
             57f7e3ad51b637464fc64574802f4ea81b93f289547034adfb3376d902b329eb0fe41cc9a3b3\
             0ab0a948de1cc4fd25b666883e312cbe18e1c00177a76a0a9ea3b8e4392d2a864e39b624d417\
             4782aba2f2b6b8da96702fa4fce18c3999b53c8f478ae4dc125c378cb695f9be8a3855a50335\
             b6a4ae6f6a044f37e5b1968ab7ddf219bfb9630ecdd96eff1c4c365378a7d75fa7c5d3867ee5\
             18745f58136c398a28481a51f47c3cc26662746922f87e5a5f9355b717e4f692fffd887bab62\
             4f8d1b552795497c5e0bdd300ddb3b62ff3cff18b314a34b65704ba09f73ea789f4c46fd8a01\
             777fca1e5e60549e9c3b88ef1f467f1d8564556c58c89f6bb06f165130402d65a1e431233221\
             0c45513d8167336459defca0647f5a767756fd8eba7ca5a9de6deb8f3b41d78f5376bee43f37\
             62470807a3e8d3045ed0f3bf2ed917cbeec3aacfd4e5caa6dad2d66ff5fc79946d91fcefbdfe\
             e551f46202ff2f43babfcf4246fbb548789e8ba2721226b3e4f441bcbc6c2f1d373f6bf8bba7\
             dcce8e7a0dc9f778f069a07dc8ea317a614afc32c77796d01f47e1f31ac94fe2e56dfbdb59f3\
             32f6ff152e67d4257d726b3c7837ad7d9e9d3f44b756c43f17f25c13fd781a5e9e2340304480\
             f7731137341d61c5041ecb9256091657d08abafb61cbffa263eec57697d4afbbe0fda8fc3ca5\
             22793e392c2eaad25f35d8ae36fef31cf992c2a0462b427747dcbf9a311f156db1ac57d7826d\
             4df9de8ceaf62fe4629ba1ffeef57f9225af96805410c440c4054f3a968dd1a10ca90de2e90a\
             5a32012bdbfe47f3ee666e1fb0667734f8435a1f29aa2f4765ac2e5a537cd51cfb0da3bb0d79\
             bb1f7f9d42c3055859f6772d747b5af69359334483b581de1e51ef27652c2f2e1ae1db6bec3f\
             8be850875c4bf01e8dbafb07099049a932a12e248272de4c946da7ee96b6fd2500574a746b88\
             1f4a9027f3f48d323b5ae75fb745d74f4bb526d4bf4b044fe6cd5fcaf6dbba1bedf97b24da1b\
             e2cf12a49ca7ebcb6c479d1fe9f95552ed08f507bdfef565bbb7ee54db431a5446c95c2428a5\
             f558c936c7cd7ccb2f9b77ab25baba0f6e4b914706f133557660113d3627be153c1daa4e52ae\
             2b061bc7f4334dfbb759f31df755ef5627d07d05d857215f4ce2b10ebb8cd19d4e1c1de0e9bc\
             5a332a77368213a7e9316a6fb4665fdc9b9c832ce89c0e8a51399255b5b29b6af8333b6639b7\
             6b437c5d8adc5e82476be8f9363f84c57143bf8bb36c5ecf57820d4db9694e3d2fdd3f221e67\
             ccc261bbb68e1f9c21fb297ce5502dc1af288a5d557aacc5bafd753ad81595277bfd9b1a7e7f\
             c7786ebbf72f28067a28ae2a053951f53353ee6c6c5758b33e416e18c477d6d063d3f0121587\
             3dff30c5f0102dd483334fd39773b5b94fbe94f1ff1a71ac611bb366bd240ff7e38359f4cd28\
             4c34c555f37cb766c763b4900f368ce9dd2d750ac909e36f1970078b36326efe0f10d30a38";
        let compressed: Vec<u8> = COMPRESSED
            .as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|hex| u8::from_str_radix(std::str::from_utf8(hex).unwrap(), 16).unwrap())
            .collect();
        let png = png(&[
            (b"IHDR", &header(40, 12, RGB)),
            (b"IDAT", &compressed),
            (b"IEND", &[]),
        ]);
        let image = decode(&png).unwrap();
        for (y, x) in (0..12_u32).flat_map(|y| (0..40_u32).map(move |x| (y, x))) {
            let expected = [
                (x * x + y * 3) as u8,
                (x * y) as u8 & 63,
                (x ^ y) as u8 & 15,
                255,
            ];
            assert_eq!(image.pixel(x, y), Some(expected), "{x}, {y}");
        }
    }

    #[test]
    fn grayscale_is_spread_over_the_channels() {
        assert_eq!(
            pixels(&encode([3, 1], GRAY, &[0, 128, 255], &[])),
            [0, 0, 0, 255, 128, 128, 128, 255, 255, 255, 255, 255]
        );
        assert_eq!(
            pixels(&encode([2, 1], GRAY_ALPHA, &[10, 20, 30, 0], &[])),
            [10, 10, 10, 20, 30, 30, 30, 0]
        );
    }

    #[test]
    fn one_color_may_be_transparent() {
        assert_eq!(
            pixels(&encode([2, 1], GRAY, &[5, 6], &[(b"tRNS", &[0, 6])])),
            [5, 5, 5, 255, 6, 6, 6, 0]
        );
        let clear = (b"tRNS", [0, 1, 0, 2, 0, 3].as_slice());
        assert_eq!(
            pixels(&encode([2, 1], RGB, &[1, 2, 3, 1, 2, 4], &[clear])),
            [1, 2, 3, 0, 1, 2, 4, 255]
        );
    }

    #[test]
    fn palettes_are_looked_up() {
        let palette = (b"PLTE", [255, 0, 0, 0, 255, 0, 0, 0, 255].as_slice());
        let opaque = encode([3, 1], INDEXED, &[2, 0, 1], &[palette]);
        assert_eq!(
            pixels(&opaque),
            [0, 0, 255, 255, 255, 0, 0, 255, 0, 255, 0, 255]
        );
        // Shorter than the palette: the rest is opaque.
        let some = encode([3, 1], INDEXED, &[2, 0, 1], &[palette, (b"tRNS", &[0, 9])]);
        assert_eq!(pixels(&some), [0, 0, 255, 255, 255, 0, 0, 0, 0, 255, 0, 9]);
    }

    #[test]
    fn broken_palettes_are_refused() {
        let palette = (b"PLTE", [1, 2, 3].as_slice());
        for extra in [
            vec![],
            vec![(b"PLTE", [1, 2].as_slice())],
            vec![(b"PLTE", [].as_slice())],
            vec![(b"PLTE", [0; 257 * 3].as_slice())],
            vec![palette, (b"tRNS", [1, 2].as_slice())],
        ] {
            let png = encode([1, 1], INDEXED, &[0], &extra);
            assert!(matches!(decode(&png), Err(PngError::Corrupt(_))));
        }
        let outside = encode([1, 1], INDEXED, &[1], &[palette]);
        assert!(matches!(decode(&outside), Err(PngError::Corrupt(_))));
    }

    #[test]
    fn data_may_be_split_and_other_chunks_ignored() {
        let data = sample(8 * 8 * 4);
        let compressed = zlib(&filter_rows(&data, 32, 4, |_| 4), Method::Fixed);
        let (first, second) = compressed.split_at(17);
        let png = png(&[
            (b"IHDR", &header(8, 8, RGBA)),
            (b"tEXt", b"Comment\0hello"),
            (b"IDAT", first),
            (b"IDAT", &[]),
            (b"IDAT", second),
            (b"IEND", &[]),
        ]);
        assert_eq!(pixels(&png), data);
    }

    #[test]
    fn sizes_are_capped() {
        for (width, height) in [(0, 1), (1, 0), (MAX_SIDE + 1, 1), (1, u32::MAX)] {
            // Refused from the header alone.
            let png = png(&[(b"IHDR", &header(width, height, RGBA))]);
            assert_eq!(decode(&png), Err(PngError::BadSize { width, height }));
        }
        let largest = encode([MAX_SIDE, 1], GRAY, &vec![3; MAX_SIDE as usize], &[]);
        assert_eq!(decode(&largest).unwrap().width(), MAX_SIDE);
    }

    #[test]
    fn unsupported_images_are_refused() {
        for (at, value) in [(8, 16), (8, 4), (10, 1), (11, 1), (12, 1)] {
            let mut header = header(1, 1, RGBA);
            header[at] = value;
            let png = png(&[(b"IHDR", &header)]);
            assert!(matches!(decode(&png), Err(PngError::Unsupported(_))));
        }
        let unknown = encode([1, 1], GRAY, &[0], &[(b"ABCD", &[])]);
        assert!(matches!(decode(&unknown), Err(PngError::Unsupported(_))));
        for color in [1, 5, 7] {
            let png = png(&[(b"IHDR", &header(1, 1, color))]);
            assert!(matches!(decode(&png), Err(PngError::Corrupt(_))));
        }
    }

    #[test]
    fn data_of_another_size_is_refused() {
        for (rows, error) in [
            (&[0, 1, 2][..], "too many pixels"),
            (&[0], "too few pixels"),
            (&[0, 1, 1, 1, 1, 1, 1], "too many pixels"),
        ] {
            for method in [Method::Stored, Method::Fixed, Method::Dynamic] {
                let png = png(&[
                    (b"IHDR", &header(1, 1, GRAY)),
                    (b"IDAT", &zlib(rows, method)),
                    (b"IEND", &[]),
                ]);
                assert_eq!(decode(&png), Err(PngError::Corrupt(error)), "{method:?}");
            }
        }
    }

    #[test]
    fn broken_compression_is_refused() {
        let decompress = |bits: &[(u32, u32)]| {
            let mut out = BitWriter::default();
            for &(value, count) in bits {
                out.put(value, count);
            }
            out.bytes.extend([0; 8]);
            inflate(&mut Bits::new(&out.bytes), 100)
        };
        let corrupt = |error| Err(PngError::Corrupt(error));
        assert_eq!(decompress(&[(0b111, 3)]), corrupt("unknown block type"));
        assert_eq!(
            decompress(&[(0b001, 3), (0, 5), (4, 16), (4, 16)]),
            corrupt("bad block length")
        );
        // Length 3 (0000001) and distance 1 (00000), with nothing written yet.
        assert_eq!(
            decompress(&[(0b011, 3), (0b100_0000, 7), (0, 5)]),
            corrupt("a copy starts before the data")
        );
        assert_eq!(
            decompress(&[(0b101, 3), (31, 5), (0, 5), (0, 4)]),
            corrupt("too many symbols")
        );
        // Four code lengths of one bit each.
        assert_eq!(
            decompress(&[(0b101, 3), (0, 5), (0, 5), (0, 4), (0o1111, 12)]),
            corrupt("too many codes")
        );
        // Lengths 16 and 17 have codes 0 and 1, and the first repeats what isn't there.
        assert_eq!(
            decompress(&[(0b101, 3), (0, 5), (0, 5), (0, 4), (0o0011, 12), (0, 1)]),
            corrupt("nothing to repeat")
        );
        assert!(Huffman::new(&[2, 2, 2]).is_err());
        assert!(Huffman::new(&[0, 1]).is_ok());

        let mut zlib = zlib(&[0, 1], Method::Fixed);
        zlib[1] ^= 1;
        assert_eq!(zlib_decompress(&zlib, 2), corrupt("bad zlib header"));
    }

    #[test]
    fn an_unknown_filter_is_refused() {
        let png = png(&[
            (b"IHDR", &header(1, 1, GRAY)),
            (b"IDAT", &zlib(&[5, 0], Method::Stored)),
            (b"IEND", &[]),
        ]);
        assert_eq!(decode(&png), Err(PngError::Corrupt("unknown row filter")));
    }

    #[test]
    fn damaged_files_are_errors() {
        assert_eq!(decode(b""), Err(PngError::NotPng));
        assert_eq!(decode(b"<html>Not found</html>"), Err(PngError::NotPng));
        assert_eq!(
            decode(&png(&[(b"IEND", &[])])),
            Err(PngError::Corrupt("the header is missing"))
        );
        let good = encode([6, 5], RGBA, &sample(120), &[]);
        assert!(decode(&good).is_ok());
        for length in 0..good.len() {
            assert!(decode(&good[..length]).is_err(), "cut at {length}");
        }
        for at in 0..good.len() {
            let mut bad = good.clone();
            bad[at] ^= 0x10;
            assert!(decode(&bad).is_err(), "damaged at {at}");
        }
        // Without the chunks' checksums to catch it, the decompressor itself must not panic.
        let rows = filter_rows(&sample(120), 24, 4, |_| 1);
        let compressed = zlib(&rows, Method::Dynamic);
        for at in 0..compressed.len() * 8 {
            let mut bad = compressed.clone();
            bad[at / 8] ^= 1 << (at % 8);
            // The bits that fill up the last byte mean nothing.
            let read = zlib_decompress(&bad, rows.len());
            assert!(read.is_err() || read == Ok(rows.clone()), "bit {at}");
        }
    }
}
