//! Items shared in chat as runs of supplementary private-use characters.
//!
//! Bytes are mapped to codepoints as Wynntils does (`utils/EncodedByteBuffer.java`): a byte pair is
//! one character of Private Use Area-A, `U+F0000 + pair`, except `FF FE` and `FF FF`, which are
//! `U+100000` and `U+100001`; a last lone byte `b` is `U+100000 + (b << 8) + 0xEE`.
//!
//! The bytes themselves are our own format, not Wynntils' data blocks, so neither mod reads the
//! other's items:
//!
//! ```text
//! "WH" version name flags [rerolls] [shiny_stat shiny_count] powders identifications
//! ```
//!
//! Strings are a length byte then UTF-8, lists a count byte then entries, and numbers LEB128
//! varints (zigzag for signed ones). A powder is one byte, `element << 4 | tier`; an
//! identification is a name, a unit byte and a value.

use crate::core::items::StatUnit;

const MAGIC: [u8; 2] = *b"WH";
const VERSION: u8 = 1;
/// The character [`MAGIC`] packs into, which every encoded item starts with.
const MAGIC_CHAR: char = '\u{F5748}';

const FLAG_REROLLS: u8 = 1;
const FLAG_SHINY: u8 = 2;

const AREA_A: u32 = 0xF_0000;
const AREA_B: u32 = 0x10_0000;
/// Low byte of the Area-B characters that carry a single byte.
const SINGLE_MARK: u32 = 0xEE;

/// Longest item or statistic name, in UTF-8 bytes.
pub const MAX_NAME_BYTES: usize = 128;
pub const MAX_POWDERS: usize = 32;
pub const MAX_IDENTIFICATIONS: usize = 64;
pub const MAX_POWDER_TIER: u8 = 6;
/// Largest input [`unpack_bytes`] accepts, above the size of any encoded item.
pub const MAX_PAYLOAD_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Element {
    Earth,
    Thunder,
    Water,
    Fire,
    Air,
}

impl Element {
    /// In wire order.
    const ALL: [Self; 5] = [
        Self::Earth,
        Self::Thunder,
        Self::Water,
        Self::Fire,
        Self::Air,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Powder {
    pub element: Element,
    /// From 1 to [`MAX_POWDER_TIER`].
    pub tier: u8,
}

/// The statistic a shiny item tracks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShinyStat {
    pub name: String,
    pub count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identification {
    /// Name as displayed, like `Walk Speed`.
    pub name: String,
    pub unit: StatUnit,
    pub value: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EncodedItem {
    pub name: String,
    pub rerolls: Option<u32>,
    pub shiny: Option<ShinyStat>,
    pub powders: Vec<Powder>,
    pub identifications: Vec<Identification>,
}

/// Wire order of the units.
const UNITS: [StatUnit; 6] = [
    StatUnit::Percent,
    StatUnit::Per3s,
    StatUnit::Per4s,
    StatUnit::Per5s,
    StatUnit::Tier,
    StatUnit::Raw,
];

/// Maps bytes to private-use characters.
pub fn pack_bytes(bytes: &[u8]) -> String {
    bytes
        .chunks(2)
        .filter_map(|chunk| {
            let code = match *chunk {
                [0xFF, low @ 0xFE..=0xFF] => AREA_B + u32::from(low - 0xFE),
                [high, low] => AREA_A + u32::from(u16::from_be_bytes([high, low])),
                [single] => AREA_B + (u32::from(single) << 8) + SINGLE_MARK,
                _ => return None,
            };
            char::from_u32(code)
        })
        .collect()
}

/// The inverse of [`pack_bytes`], or `None` if `packed` is not something it produces or holds more
/// than [`MAX_PAYLOAD_BYTES`].
pub fn unpack_bytes(packed: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut chars = packed.chars();
    while let Some(c) = chars.next() {
        let (first, second) = unpack_char(c)?;
        bytes.push(first);
        match second {
            Some(second) => bytes.push(second),
            // A lone byte can only end the data.
            None if !chars.as_str().is_empty() => return None,
            None => {}
        }
        if bytes.len() > MAX_PAYLOAD_BYTES {
            return None;
        }
    }
    Some(bytes)
}

/// The one or two bytes a character carries.
fn unpack_char(c: char) -> Option<(u8, Option<u8>)> {
    let code = u32::from(c);
    match code {
        0xF_0000..=0xF_FFFD => {
            let [_, _, high, low] = (code - AREA_A).to_be_bytes();
            Some((high, Some(low)))
        }
        0x10_0000 => Some((0xFF, Some(0xFE))),
        0x10_0001 => Some((0xFF, Some(0xFF))),
        AREA_B.. if code & 0xFF == SINGLE_MARK => {
            let [_, _, single, _] = (code - AREA_B).to_be_bytes();
            Some((single, None))
        }
        _ => None,
    }
}

/// Encodes an item as characters to put in a chat message.
///
/// What exceeds the format's limits is cut: names at [`MAX_NAME_BYTES`], lists at
/// [`MAX_POWDERS`] and [`MAX_IDENTIFICATIONS`]. Powders of an impossible tier are left out.
pub fn encode(item: &EncodedItem) -> String {
    let mut out = vec![MAGIC[0], MAGIC[1], VERSION];
    write_str(&mut out, &item.name);

    let mut flags = 0;
    if item.rerolls.is_some() {
        flags |= FLAG_REROLLS;
    }
    if item.shiny.is_some() {
        flags |= FLAG_SHINY;
    }
    out.push(flags);
    if let Some(rerolls) = item.rerolls {
        write_varint(&mut out, rerolls.into());
    }
    if let Some(shiny) = &item.shiny {
        write_str(&mut out, &shiny.name);
        write_varint(&mut out, shiny.count);
    }

    let powders: Vec<u8> = item
        .powders
        .iter()
        .filter(|powder| (1..=MAX_POWDER_TIER).contains(&powder.tier))
        .take(MAX_POWDERS)
        .map(|powder| (powder.element as u8) << 4 | powder.tier)
        .collect();
    out.push(powders.len() as u8);
    out.extend(powders);

    let identifications = &item.identifications;
    let count = identifications.len().min(MAX_IDENTIFICATIONS);
    out.push(count as u8);
    for identification in &identifications[..count] {
        write_str(&mut out, &identification.name);
        // `UNITS` lists every unit, so the position is always found.
        let unit = UNITS.iter().position(|&unit| unit == identification.unit);
        out.push(unit.unwrap_or_default() as u8);
        let value = identification.value;
        write_varint(&mut out, ((value << 1) ^ (value >> 31)) as u32 as u64);
    }

    pack_bytes(&out)
}

/// Decodes a string made of exactly one encoded item.
pub fn decode(encoded: &str) -> Option<EncodedItem> {
    let (item, rest) = decode_prefix(encoded)?;
    rest.is_empty().then_some(item)
}

/// Every well-formed item in a chat line, in order. Anything else is skipped.
pub fn extract_encoded_items(chat_line: &str) -> Vec<EncodedItem> {
    let mut items = Vec::new();
    let mut rest = chat_line;
    while let Some(start) = rest.find(MAGIC_CHAR) {
        let candidate = &rest[start..];
        match decode_prefix(candidate) {
            Some((item, after)) => {
                items.push(item);
                rest = after;
            }
            None => rest = &candidate[MAGIC_CHAR.len_utf8()..],
        }
    }
    items
}

/// Decodes the item at the start of `text` and returns what follows it.
fn decode_prefix(text: &str) -> Option<(EncodedItem, &str)> {
    let mut reader = Reader {
        chars: text.chars(),
        pending: None,
        ended: false,
    };
    if [reader.byte()?, reader.byte()?] != MAGIC || reader.byte()? != VERSION {
        return None;
    }
    let name = reader.string()?;

    let flags = reader.byte()?;
    if flags & !(FLAG_REROLLS | FLAG_SHINY) != 0 {
        return None;
    }
    let rerolls = if flags & FLAG_REROLLS != 0 {
        Some(u32::try_from(reader.varint()?).ok()?)
    } else {
        None
    };
    let shiny = if flags & FLAG_SHINY != 0 {
        Some(ShinyStat {
            name: reader.string()?,
            count: reader.varint()?,
        })
    } else {
        None
    };

    let count = reader.count(MAX_POWDERS)?;
    let mut powders = Vec::with_capacity(count);
    for _ in 0..count {
        let byte = reader.byte()?;
        let element = *Element::ALL.get(usize::from(byte >> 4))?;
        let tier = byte & 0x0F;
        if !(1..=MAX_POWDER_TIER).contains(&tier) {
            return None;
        }
        powders.push(Powder { element, tier });
    }

    let count = reader.count(MAX_IDENTIFICATIONS)?;
    let mut identifications = Vec::with_capacity(count);
    for _ in 0..count {
        let name = reader.string()?;
        let unit = *UNITS.get(usize::from(reader.byte()?))?;
        let zigzag = u32::try_from(reader.varint()?).ok()?;
        let value = (zigzag >> 1) as i32 ^ -((zigzag & 1) as i32);
        identifications.push(Identification { name, unit, value });
    }

    // The item must stop on a character boundary.
    if reader.pending.is_some() {
        return None;
    }
    let item = EncodedItem {
        name,
        rerolls,
        shiny,
        powders,
        identifications,
    };
    Some((item, reader.chars.as_str()))
}

/// Unpacks bytes as they are needed, so bad data is dropped at its first bad byte.
struct Reader<'a> {
    chars: std::str::Chars<'a>,
    /// Second byte of the last character, not read yet.
    pending: Option<u8>,
    /// Set by a single-byte character, which closes an item.
    ended: bool,
}

impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        if let Some(byte) = self.pending.take() {
            return Some(byte);
        }
        if self.ended {
            return None;
        }
        let (first, second) = unpack_char(self.chars.next()?)?;
        self.pending = second;
        self.ended = second.is_none();
        Some(first)
    }

    fn count(&mut self, max: usize) -> Option<usize> {
        Some(usize::from(self.byte()?)).filter(|&count| count <= max)
    }

    fn varint(&mut self) -> Option<u64> {
        let mut value = 0;
        for shift in (0..u64::BITS).step_by(7) {
            let byte = self.byte()?;
            let bits = u64::from(byte & 0x7F);
            // The tenth byte has room for one bit only.
            if shift == 63 && bits > 1 {
                return None;
            }
            value |= bits << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    fn string(&mut self) -> Option<String> {
        let len = self.count(MAX_NAME_BYTES)?;
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            bytes.push(self.byte()?);
        }
        String::from_utf8(bytes).ok()
    }
}

fn write_str(out: &mut Vec<u8>, text: &str) {
    let mut len = text.len().min(MAX_NAME_BYTES);
    while !text.is_char_boundary(len) {
        len -= 1;
    }
    out.push(len as u8);
    out.extend_from_slice(&text.as_bytes()[..len]);
}

fn write_varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> EncodedItem {
        EncodedItem {
            name: "Cataclysm".into(),
            rerolls: Some(3),
            shiny: Some(ShinyStat {
                name: "Mobs Killed".into(),
                count: 123_456,
            }),
            powders: vec![
                Powder {
                    element: Element::Earth,
                    tier: 6,
                },
                Powder {
                    element: Element::Air,
                    tier: 1,
                },
            ],
            identifications: vec![
                Identification {
                    name: "Walk Speed".into(),
                    unit: StatUnit::Percent,
                    value: 27,
                },
                Identification {
                    name: "Mana Steal".into(),
                    unit: StatUnit::Per3s,
                    value: -12,
                },
            ],
        }
    }

    /// Xorshift, enough to fuzz without a dependency.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, bound: usize) -> usize {
            (self.next() % bound as u64) as usize
        }
    }

    #[test]
    fn round_trips_items() {
        let empty = EncodedItem::default();
        for item in [sample(), empty] {
            let encoded = encode(&item);
            assert!(encoded.starts_with(MAGIC_CHAR));
            assert_eq!(decode(&encoded), Some(item));
        }
    }

    #[test]
    fn round_trips_extreme_values_and_every_unit() {
        let item = EncodedItem {
            name: "é".repeat(MAX_NAME_BYTES / 2),
            rerolls: Some(u32::MAX),
            shiny: Some(ShinyStat {
                name: String::new(),
                count: u64::MAX,
            }),
            powders: vec![
                Powder {
                    element: Element::Fire,
                    tier: 3,
                };
                MAX_POWDERS
            ],
            identifications: UNITS
                .iter()
                .zip([i32::MIN, i32::MAX, 0, -1, 1, 64])
                .map(|(&unit, value)| Identification {
                    name: "x".into(),
                    unit,
                    value,
                })
                .collect(),
        };
        assert_eq!(decode(&encode(&item)), Some(item));
    }

    #[test]
    fn maps_bytes_like_wynntils() {
        assert_eq!(pack_bytes(&[0x00, 0x00]), "\u{F0000}");
        assert_eq!(pack_bytes(&[0x12, 0x34]), "\u{F1234}");
        assert_eq!(pack_bytes(&[0xFF, 0xFD]), "\u{FFFFD}");
        assert_eq!(pack_bytes(&[0xFF, 0xFE]), "\u{100000}");
        assert_eq!(pack_bytes(&[0xFF, 0xFF]), "\u{100001}");
        assert_eq!(pack_bytes(&[0xFF]), "\u{10FFEE}");
        assert_eq!(pack_bytes(&[1, 2, 3]), "\u{F0102}\u{1003EE}");
    }

    #[test]
    fn every_byte_pair_and_single_byte_round_trips() {
        for pair in 0..=u16::MAX {
            let bytes = pair.to_be_bytes();
            assert_eq!(unpack_bytes(&pack_bytes(&bytes)), Some(bytes.to_vec()));
        }
        for byte in 0..=u8::MAX {
            assert_eq!(unpack_bytes(&pack_bytes(&[byte])), Some(vec![byte]));
        }
    }

    #[test]
    fn rejects_foreign_characters_and_oversized_input() {
        for text in ["a", "\u{E000}", "\u{100002}", "\u{1000EE}\u{F0000}"] {
            assert_eq!(unpack_bytes(text), None, "{text:?}");
        }
        assert_eq!(unpack_bytes(&"\u{F0000}".repeat(MAX_PAYLOAD_BYTES)), None);
        assert_eq!(decode(&MAGIC_CHAR.to_string().repeat(100_000)), None);
    }

    #[test]
    fn rejects_bad_headers_and_fields() {
        let valid = [b'W', b'H', VERSION, 0, 0, 0, 0];
        assert!(decode(&pack_bytes(&valid)).is_some());
        let bad: [&[u8]; 10] = [
            b"XH\x01\0\0\0\0",
            b"WH\x02\0\0\0\0",
            b"WH\x01\xFF\0\0\0",         // name too long
            b"WH\x01\x01\xFF\0\0\0",     // name not UTF-8
            b"WH\x01\0\x04\0\0",         // unknown flag
            b"WH\x01\0\0\xFF\0",         // too many powders
            b"WH\x01\0\0\x01\x50\0",     // unknown element
            b"WH\x01\0\0\x01\x07\0",     // powder tier 7
            b"WH\x01\0\0\0\xFF",         // too many identifications
            b"WH\x01\0\0\0\x01\0\x06\0", // unknown unit
        ];
        for bytes in bad {
            assert_eq!(decode(&pack_bytes(bytes)), None, "{bytes:?}");
        }
        let mut huge_varint = b"WH\x01\0\x01".to_vec();
        huge_varint.extend([0xFF; 12]);
        assert_eq!(decode(&pack_bytes(&huge_varint)), None);
        let mut trailing = valid.to_vec();
        trailing.push(0);
        assert_eq!(decode(&pack_bytes(&trailing)), None);
    }

    #[test]
    fn every_truncation_is_rejected() {
        let encoded = encode(&sample());
        for (end, _) in encoded.char_indices() {
            assert_eq!(decode(&encoded[..end]), None, "cut at {end}");
            assert!(extract_encoded_items(&encoded[..end]).is_empty());
        }
    }

    #[test]
    fn encoding_cuts_what_exceeds_the_limits() {
        let mut item = sample();
        item.name = format!("a{}", "é".repeat(MAX_NAME_BYTES));
        item.powders = vec![
            Powder {
                element: Element::Water,
                tier: 0,
            };
            3
        ];
        item.powders.extend(vec![
            Powder {
                element: Element::Water,
                tier: 2,
            };
            MAX_POWDERS + 5
        ]);
        item.identifications = vec![sample().identifications[0].clone(); 300];

        let decoded = decode(&encode(&item)).expect("cut item still decodes");
        assert_eq!(decoded.name, format!("a{}", "é".repeat(63)));
        assert_eq!(decoded.powders.len(), MAX_POWDERS);
        assert!(decoded.powders.iter().all(|powder| powder.tier == 2));
        assert_eq!(decoded.identifications.len(), MAX_IDENTIFICATIONS);
    }

    #[test]
    fn extracts_items_from_a_chat_line() {
        let first = sample();
        let second = EncodedItem {
            name: "Guardian".into(),
            ..EncodedItem::default()
        };
        let (a, b) = (encode(&first), encode(&second));
        let line = format!("Steve: WTS {a} \"crafted\" and {b}{a}!");
        assert_eq!(
            extract_encoded_items(&line),
            [first.clone(), second.clone(), first]
        );
        // Stray private-use data around an item, or a broken one before it, does not hide it.
        let noisy = format!("\u{F0001}{MAGIC_CHAR}{MAGIC_CHAR}{b}\u{F0002}");
        assert_eq!(extract_encoded_items(&noisy), [second]);
        assert!(extract_encoded_items("plain chat \u{E000}\u{D0000}").is_empty());
    }

    #[test]
    fn random_and_mutated_input_never_panics() {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let original: Vec<char> = encode(&sample()).chars().collect();
        for _ in 0..20_000 {
            let mut mutated = original.clone();
            for _ in 0..=rng.below(4) {
                let code = AREA_A + rng.below(0x2_0000) as u32;
                let index = rng.below(mutated.len());
                mutated[index] = char::from_u32(code).unwrap_or('a');
            }
            mutated.truncate(rng.below(mutated.len() + 1));
            let text: String = mutated.iter().collect();
            // Whatever survives the damage is a valid item, so it encodes back to itself.
            for item in decode(&text)
                .into_iter()
                .chain(extract_encoded_items(&text))
            {
                assert_eq!(decode(&encode(&item)), Some(item));
            }

            let mut bytes = vec![b'W', b'H', VERSION];
            bytes.extend((0..rng.below(64)).map(|_| rng.next() as u8));
            if let Some(item) = decode(&pack_bytes(&bytes)) {
                assert_eq!(decode(&encode(&item)), Some(item));
            }
        }
    }
}
