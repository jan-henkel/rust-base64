use std::error;
use std::ops::RangeInclusive;

#[allow(dead_code)]
pub enum Padding {
    Required(u8),
    Optional(u8),
    NoPadding,
}

const INVALID: u8 = u8::MAX;

pub struct Base64Config {
    decode_table: [u8; 256],
    ranges: Vec<RangeInclusive<u8>>,
    padding: Padding,
}

#[derive(Debug)]
pub enum Base64ConfigError {
    OverlappingRanges(RangeInclusive<u8>, RangeInclusive<u8>),
    PaddingCharInRange(u8, RangeInclusive<u8>),
    RangeLengthsDoNotSumTo64(usize),
}

#[derive(Debug)]
pub enum Base64Error {
    InvalidCharacter(u8),
    InvalidLength(usize, u8),
    HasPaddingAndLengthNotMultipleOf4(usize),
    TooManyPaddingCharacters(usize),
}

impl error::Error for Base64ConfigError {}
impl error::Error for Base64Error {}

impl std::fmt::Display for Base64ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Base64ConfigError::OverlappingRanges(range1, range2) => {
                write!(
                    f,
                    "Overlapping ranges {}..={} and {}..={}",
                    *range1.start() as char,
                    *range1.end() as char,
                    *range2.start() as char,
                    *range2.end() as char
                )
            }
            Base64ConfigError::PaddingCharInRange(c, range) => {
                write!(
                    f,
                    "Padding character \'{}\' found in range {}..={}",
                    *c as char,
                    *range.start() as char,
                    *range.end() as char
                )
            }
            Base64ConfigError::RangeLengthsDoNotSumTo64(length) => {
                write!(f, "Range lengths sum to {}, not 64", *length)
            }
        }
    }
}

impl std::fmt::Display for Base64Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Base64Error::InvalidCharacter(c) => {
                write!(f, "Invalid character \'{}\'", *c as char)
            }
            Base64Error::InvalidLength(length, padding_char) => {
                write!(
                    f,
                    "Length {} not a multiple of 4. Padding with character \'{}\' required",
                    *length, *padding_char as char
                )
            }
            Base64Error::HasPaddingAndLengthNotMultipleOf4(length) => {
                write!(
                    f,
                    "Padding characters detected and length {} not a multiple of 4",
                    *length
                )
            }
            Base64Error::TooManyPaddingCharacters(count) => {
                write!(f, "Too many padding characters: {}", *count)
            }
        }
    }
}

impl Base64Config {
    #[allow(dead_code)]
    pub fn new(
        ranges: Vec<RangeInclusive<u8>>,
        padding: Padding,
    ) -> Result<Self, Base64ConfigError> {
        for (i, range) in ranges.iter().enumerate() {
            for other in &ranges[i + 1..] {
                if range.end() >= other.start() && range.start() <= other.end() {
                    return Err(Base64ConfigError::OverlappingRanges(
                        range.clone(),
                        other.clone(),
                    ));
                }
            }
        }
        if let Padding::Required(c) | Padding::Optional(c) = padding {
            if let Some(range) = ranges.iter().find(|r| r.contains(&c)) {
                return Err(Base64ConfigError::PaddingCharInRange(c, range.clone()));
            }
        }
        let len = ranges.iter().map(|r| r.len()).sum::<usize>();
        if len != 64 {
            return Err(Base64ConfigError::RangeLengthsDoNotSumTo64(len));
        }

        let mut decode_table = [INVALID; 256];
        for (value, byte) in ranges.iter().cloned().flatten().enumerate() {
            decode_table[byte as usize] = value as u8;
        }
        Ok(Self {
            ranges,
            padding,
            decode_table,
        })
    }
    #[allow(dead_code)]
    pub fn standard() -> Self {
        Base64Config::new(
            vec![
                b'A'..=b'Z',
                b'a'..=b'z',
                b'0'..=b'9',
                b'+'..=b'+',
                b'/'..=b'/',
            ],
            Padding::Optional(b'='),
        )
        .unwrap()
    }
    #[allow(dead_code)]
    pub fn url() -> Self {
        Base64Config::new(
            vec![
                b'A'..=b'Z',
                b'a'..=b'z',
                b'0'..=b'9',
                b'-'..=b'-',
                b'_'..=b'_',
            ],
            Padding::Optional(b'='),
        )
        .unwrap()
    }
    #[allow(dead_code)]
    pub fn mime() -> Self {
        Base64Config::new(
            vec![
                b'A'..=b'Z',
                b'a'..=b'z',
                b'0'..=b'9',
                b'+'..=b'+',
                b'/'..=b'/',
            ],
            Padding::Required(b'='),
        )
        .unwrap()
    }
}

fn encode_byte(config: &Base64Config, b: u8) -> u8 {
    let mut b_minus_offset = b;
    for r in &config.ranges {
        if b_minus_offset < r.len() as u8 {
            return r.start() + b_minus_offset;
        }
        b_minus_offset -= r.len() as u8;
    }
    return 0u8;
}

fn unpack_triplet(raw_triplet: &[u8]) -> [u8; 4] {
    let bits_per_element: usize = 6;
    let bits_per_byte: usize = 8;
    let number = (raw_triplet[0] as u32) << bits_per_byte * 2
        | (raw_triplet[1] as u32) << bits_per_byte * 1
        | (raw_triplet[2] as u32);
    let element_mask = (1u32 << bits_per_element) - 1;
    [
        ((number >> bits_per_element * 3) & element_mask) as u8,
        ((number >> bits_per_element * 2) & element_mask) as u8,
        ((number >> bits_per_element * 1) & element_mask) as u8,
        (number & element_mask) as u8,
    ]
}

fn pack_triplet([a, b, c, d]: [u8; 4]) -> [u8; 3] {
    [a << 2 | b >> 4, b << 4 | c >> 2, c << 6 | d]
}

fn chunk_iter<T: Default + Copy, const CHUNK_SIZE: usize, U: Iterator<Item = T> + Clone>(
    iter: &U,
) -> impl Iterator<Item = [T; CHUNK_SIZE]> + use<T, CHUNK_SIZE, U> {
    let mut iter = iter.clone();
    std::iter::from_fn(move || {
        let mut array_chunk: [T; CHUNK_SIZE] = [T::default(); CHUNK_SIZE];
        for i in 0..CHUNK_SIZE {
            array_chunk[i] = iter.next()?;
        }
        Some(array_chunk)
    })
}

pub fn decode<'a>(
    config: &'a Base64Config,
    input: &'a [u8],
) -> Result<impl Iterator<Item = u8> + use<'a>, Base64Error> {
    let pad = match config.padding {
        Padding::Required(p) | Padding::Optional(p) => {
            input.iter().rev().take(3).take_while(|&&b| b == p).count()
        }
        Padding::NoPadding => 0,
    };
    if pad == 3 {
        return Err(Base64Error::TooManyPaddingCharacters(pad));
    }

    // Report the rightmost invalid byte before checking the length.
    let payload = &input[..input.len() - pad];
    let table = &config.decode_table;
    for &byte in payload.iter().rev() {
        if table[byte as usize] == INVALID {
            return Err(Base64Error::InvalidCharacter(byte));
        }
    }
    let len = input.len();
    if !len.is_multiple_of(4) {
        match config.padding {
            Padding::Required(p) => return Err(Base64Error::InvalidLength(len, p)),
            Padding::Optional(_) if pad != 0 => {
                return Err(Base64Error::HasPaddingAndLengthNotMultipleOf4(len));
            }
            _ => {}
        }
    }

    let (groups, tail) = payload.as_chunks::<4>();
    let triples = groups
        .iter()
        .flat_map(|group| pack_triplet(group.map(|b| table[b as usize])));

    // A tail of one, two or three symbols contains zero, one or two whole bytes.
    let mut last = [0; 4];
    for (value, &byte) in last.iter_mut().zip(tail) {
        *value = table[byte as usize];
    }
    Ok(triples.chain(
        pack_triplet(last)
            .into_iter()
            .take(tail.len().saturating_sub(1)),
    ))
}

pub fn decode_to_vec(config: &Base64Config, input: &[u8]) -> Result<Vec<u8>, Base64Error> {
    Ok(decode(config, input)?.collect())
}

pub fn encode(config: &Base64Config, bytes: &[u8]) -> impl Iterator<Item = u8> {
    let pad_length = (3 - bytes.len() % 3) % 3;
    let zeroes = [0u8].repeat(pad_length);
    let padded_bytes = bytes.iter().map(|c| *c).chain(zeroes);
    let chunked_bytes = chunk_iter::<u8, 3, _>(&padded_bytes);
    let chunked_segments = chunked_bytes.map(|chunk| unpack_triplet(chunk.as_slice()));
    let segments = chunked_segments.flatten();
    let base64_encoded_segments = segments.map(|b| encode_byte(config, b));
    let bits_per_segment = 6usize;
    let bits_per_byte = 8usize;
    let num_segments_unpadded =
        (bytes.len() * bits_per_byte + bits_per_segment - 1) / bits_per_segment;
    let num_pad_segments = pad_length * bits_per_byte / bits_per_segment;
    match config.padding {
        Padding::Required(c) | Padding::Optional(c) => base64_encoded_segments
            .take(num_segments_unpadded)
            .chain([c].repeat(num_pad_segments)),
        Padding::NoPadding => base64_encoded_segments
            .take(num_segments_unpadded)
            .chain([0u8].repeat(0)), // to obtain the same type
    }
}

pub fn encode_to_vec(config: &Base64Config, bytes: &[u8]) -> Vec<u8> {
    let encoded_iter = encode(config, bytes);
    Vec::from_iter(encoded_iter)
}

#[cfg(test)]
mod tests;
