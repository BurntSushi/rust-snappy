//! Round trips through the raw Snappy encoder and decoder, so the pointer
//! arithmetic in `src/compress.rs` and `src/decompress.rs` runs under Miri.

use snap::raw::{max_compress_len, Decoder, Encoder};

fn roundtrip(data: &[u8]) {
    let mut encoder = Encoder::new();
    let mut compressed = vec![0; max_compress_len(data.len())];
    let written = encoder.compress(data, &mut compressed).unwrap();
    compressed.truncate(written);

    let mut decoder = Decoder::new();
    let decompressed = decoder.decompress_vec(&compressed).unwrap();
    assert_eq!(decompressed, data);
}

#[test]
fn roundtrip_short_inputs() {
    for len in 0..40 {
        let data: Vec<u8> = (0..len).map(|i| (i * 7) as u8).collect();
        roundtrip(&data);
    }
}

#[test]
fn roundtrip_repeated_bytes() {
    // Long runs produce copy tags with short offsets, which is the path that
    // does the 8-byte load/store pairs.
    for byte in [0u8, 1, 0xff] {
        roundtrip(&vec![byte; 1000]);
    }
}

#[test]
fn roundtrip_alternating_runs() {
    // Alternating runs of varying length push the encoder through both short
    // and long copy tags.
    let mut data = Vec::new();
    for i in 0..200u32 {
        let len = (i % 23) as usize + 1;
        let byte = (i % 251) as u8;
        data.extend(std::iter::repeat(byte).take(len));
    }
    roundtrip(&data);
}

#[test]
fn roundtrip_incompressible() {
    // Pseudo-random bytes, so the encoder emits mostly literals.
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let data: Vec<u8> = (0..1024)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as u8
        })
        .collect();
    roundtrip(&data);
}

#[test]
fn decompress_overlapping_backref() {
    // Raw Snappy: a varint uncompressed length, then a literal of 8 bytes, a copy
    // of 8 bytes from offset 8, and another literal of 8 bytes. The copy is far
    // enough from the end of the output for the decoder to take its 16-byte
    // load/store path.
    let mut compressed = vec![24]; // uncompressed length
    compressed.push((8 - 1) << 2); // literal tag, length 8
    compressed.extend_from_slice(b"abcdefgh");
    compressed.push(((8 - 4) << 2) | 1); // copy tag, length 8, one-byte offset
    compressed.push(8);
    compressed.push((8 - 1) << 2); // literal tag, length 8
    compressed.extend_from_slice(b"ijklmnop");

    let mut decoder = Decoder::new();
    let out = decoder.decompress_vec(&compressed).unwrap();
    assert_eq!(&out[..], b"abcdefghabcdefghijklmnop");
}
