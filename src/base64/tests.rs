use super::*;

#[test]
fn test_range_lengths_do_not_sum_to_64() {
    // only one range (26) -> should error with length sum != 64
    let res = Base64Config::new(vec![b'A'..=b'Z'], Padding::NoPadding);
    match res {
        Err(Base64ConfigError::RangeLengthsDoNotSumTo64(26)) => {}
        Err(e) => panic!("expected RangeLengthsDoNotSumTo64(26), got {:?}", e),
        Ok(_) => panic!("expected Err, got Ok"),
    }
}

#[test]
fn test_padding_char_in_range() {
    match Base64Config::new(vec![b'='..=b'='], Padding::Optional(b'=')) {
        Err(Base64ConfigError::PaddingCharInRange(c, _)) if c == b'=' => {}
        Err(other) => panic!("expected PaddingCharInRange('='), got {:?}", other),
        Ok(_) => panic!("expected PaddingCharInRange, got Ok"),
    }
}

#[test]
fn test_invalid_character_detection() {
    let cfg = Base64Config::standard();
    // Neither '?' nor '!' belongs to the standard alphabet.
    assert!(matches!(
        decode(&cfg, b"?"),
        Err(Base64Error::InvalidCharacter(b'?'))
    ));
    let res = decode_to_vec(&cfg, b"SGVsbG8sIS!");
    match res {
        Err(Base64Error::InvalidCharacter(c)) if c == b'!' => {}
        Err(e) => panic!("expected InvalidCharacter('!'), got {:?}", e),
        Ok(_) => panic!("expected Err, got Ok"),
    }
}

#[test]
fn test_encode_decode_roundtrip_standard() {
    let cfg = Base64Config::standard();
    let input = b"Hello, World!";
    let encoded = encode_to_vec(&cfg, input);
    let decoded = decode_to_vec(&cfg, &encoded).expect("decode should succeed");
    assert_eq!(decoded, input);
}

#[test]
fn test_decode_without_padding_optional() {
    let cfg = Base64Config::standard();
    // Base64 for "Hello, World!" without trailing padding (two '=' omitted)
    let input_b64 = b"SGVsbG8sIFdvcmxkIQ";
    let decoded = decode_to_vec(&cfg, input_b64).expect("decode should succeed");
    assert_eq!(decoded, b"Hello, World!");
}

#[test]
fn test_error_display_and_config_variants() {
    // Base64ConfigError display variants
    let ovr = Base64ConfigError::OverlappingRanges(b'A'..=b'Z', b'Z'..=b'z');
    let s = format!("{ovr}");
    assert!(s.contains("Overlapping ranges"));

    let pad_in_range = Base64ConfigError::PaddingCharInRange(b'=', b'='..=b'=');
    let s = format!("{pad_in_range}");
    assert!(s.contains("Padding character"));

    let len_err = Base64ConfigError::RangeLengthsDoNotSumTo64(10);
    let s = format!("{len_err}");
    assert!(s.contains("not 64"));

    // Base64Error display variants
    let e1 = Base64Error::InvalidCharacter(b'!');
    assert!(format!("{e1}").contains("Invalid character"));
    let e2 = Base64Error::InvalidLength(3, b'=');
    assert!(format!("{e2}").contains("Length 3"));
    let e3 = Base64Error::HasPaddingAndLengthNotMultipleOf4(7);
    assert!(format!("{e3}").contains("Padding characters detected"));
    let e4 = Base64Error::TooManyPaddingCharacters(3);
    assert!(format!("{e4}").contains("Too many padding"));
}

#[test]
fn test_overlapping_ranges_validation() {
    match Base64Config::new(vec![b'A'..=b'Z', b'Z'..=b'z'], Padding::NoPadding) {
        Err(Base64ConfigError::OverlappingRanges(_, _)) => {}
        Err(other) => panic!("expected overlapping ranges error, got {:?}", other),
        Ok(_) => panic!("expected overlapping ranges error, got Ok"),
    }
}

#[test]
fn test_padding_errors() {
    let std = Base64Config::standard();
    // Too many '=' padding (3) should error
    let res = decode_to_vec(&std, b"AAAA===");
    match res {
        Err(Base64Error::TooManyPaddingCharacters(3)) => {}
        Err(e) => panic!("expected TooManyPaddingCharacters, got {:?}", e),
        Ok(_) => panic!("expected Err, got Ok"),
    }

    // Required padding and invalid length
    let mime = Base64Config::mime();
    let res = decode_to_vec(&mime, b"AA");
    match res {
        Err(Base64Error::InvalidLength(_, _)) => {}
        other => panic!("expected InvalidLength for mime, got {:?}", other),
    }

    // Optional padding present but length not multiple of 4
    let res = decode_to_vec(&std, b"AA=");
    match res {
        Err(Base64Error::HasPaddingAndLengthNotMultipleOf4(_)) => {}
        other => panic!(
            "expected HasPaddingAndLengthNotMultipleOf4, got {:?}",
            other
        ),
    }
}

#[test]
fn test_pack_unpack_roundtrip_and_byte_mappings() {
    // pack/unpack roundtrip
    let raw = [0x01u8, 0x02u8, 0x03u8];
    let segments = unpack_triplet(&raw);
    let out = pack_triplet(segments);
    assert_eq!(out, raw);

    // First and last values in the standard alphabet
    let std = Base64Config::standard();
    assert_eq!(encode_byte(&std, 0), b'A');
    assert_eq!(std.decode_table[b'A' as usize], 0);
    assert_eq!(encode_byte(&std, 63), b'/');
    assert_eq!(std.decode_table[b'/' as usize], 63);
}

#[test]
fn test_chunk_iter_partial() {
    let v = vec![1u8, 2u8, 3u8, 4u8, 5u8];
    let iter = v.into_iter();
    let mut chunks = chunk_iter::<u8, 3, _>(&iter);
    let first = chunks.next().expect("first chunk");
    assert_eq!(first, [1u8, 2u8, 3u8]);
    // there should be no second full chunk (only 2 elements left)
    assert!(chunks.next().is_none());
}

#[test]
fn decode_url_alphabet() {
    assert_eq!(
        decode_to_vec(&Base64Config::url(), b"-_8").unwrap(),
        [251, 255]
    );
}

#[test]
fn test_no_padding() {
    // construct a standard-like config but with NoPadding
    let cfg = Base64Config::new(
        vec![
            b'A'..=b'Z',
            b'a'..=b'z',
            b'0'..=b'9',
            b'+'..=b'+',
            b'/'..=b'/',
        ],
        Padding::NoPadding,
    )
    .expect("valid config");

    assert!(matches!(
        decode(&cfg, b"AA="),
        Err(Base64Error::InvalidCharacter(b'='))
    ));
    let enc = encode_to_vec(&cfg, b"Hi");
    assert_eq!(enc, b"SGk");
}

#[test]
fn decode_reports_errors_before_iteration() {
    assert!(matches!(
        decode(&Base64Config::mime(), b"AA"),
        Err(Base64Error::InvalidLength(2, b'='))
    ));
    let std = Base64Config::standard();
    assert!(matches!(
        decode(&std, b"AA="),
        Err(Base64Error::HasPaddingAndLengthNotMultipleOf4(3))
    ));

    let mut input = [b'A'; 67];
    input[1] = b'!';
    input[64] = b'?';
    input[66] = b'=';
    assert!(matches!(
        decode(&std, &input),
        Err(Base64Error::InvalidCharacter(b'?'))
    ));
    input[63..].fill(b'=');
    assert!(matches!(
        decode(&std, &input),
        Err(Base64Error::TooManyPaddingCharacters(3))
    ));
}

#[test]
fn test_encode_byte_no_match_returns_zero() {
    let std = Base64Config::standard();
    // pick a byte that is too high to fit into 6 bits (e.g. 64)
    // encode_byte should return 0 for values outside 0..=63
    assert_eq!(encode_byte(&std, 64u8), 0u8);
}

#[test]
fn decode_custom_alphabet_across_group_boundaries() {
    let cfg = Base64Config::new(vec![240..=255, 0..=47], Padding::Optional(b'~')).unwrap();
    let data: Vec<u8> = (0..49).map(|i| i * 4).collect();
    for len in 44..=49 {
        let encoded = encode_to_vec(&cfg, &data[..len]);
        assert_eq!(decode_to_vec(&cfg, &encoded).unwrap(), &data[..len]);
    }
    // A single unpadded symbol is accepted and contributes no whole byte.
    assert_eq!(decode_to_vec(&cfg, &[255]).unwrap(), b"");
}

#[test]
fn test_valid_optional_padding_decodes() {
    let cfg = Base64Config::standard(); // Padding::Optional
    // "Hello, World!" with standard base64 including optional padding
    let b64 = b"SGVsbG8sIFdvcmxkIQ==";
    let decoded = decode_to_vec(&cfg, b64).expect("should decode with optional padding");
    assert_eq!(decoded, b"Hello, World!");
}

#[test]
fn test_valid_required_padding_decodes() {
    let cfg = Base64Config::mime(); // Padding::Required
    // "Ma" encoded with required padding is "TWE="
    let b64 = b"TWE=";
    let decoded = decode_to_vec(&cfg, b64).expect("should decode with required padding");
    assert_eq!(decoded, b"Ma");
}
