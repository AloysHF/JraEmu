//! Whole-buffer apple_data transforms for signed entry modules.
//! MD5 is part of the legacy format and provides no authentication.

// The two 258-byte schedule inputs differ only at offsets 66..130.
const NORMAL: [u8; 64] = [
    0xd4, 0xdb, 0xee, 0x8d, 0x6f, 0x8a, 0xff, 0xc0, 0x2f, 0xc9, 0xd1, 0x4a, 0xeb, 0x72, 0x6e, 0xef,
    0xbd, 0x8c, 0xce, 0x77, 0xb7, 0xd6, 0xe3, 0x06, 0xa6, 0x5d, 0xfb, 0x3a, 0xb4, 0x40, 0x10, 0xc4,
    0x20, 0xc5, 0xfa, 0x7f, 0x34, 0xcc, 0x3e, 0x41, 0x9f, 0xe8, 0xc1, 0xfc, 0x67, 0xc4, 0xea, 0x3b,
    0x67, 0x1c, 0x1c, 0x84, 0x6a, 0x3f, 0x34, 0x9e, 0xd5, 0x17, 0x54, 0x87, 0x1a, 0x12, 0x37, 0x4b,
];
const SPECIAL: [u8; 64] = [
    0xd2, 0x62, 0x10, 0x3f, 0xe0, 0xa6, 0x0d, 0xfc, 0xe4, 0x68, 0x3d, 0xb8, 0xe6, 0x02, 0x06, 0x97,
    0x37, 0xd2, 0x0c, 0x91, 0x35, 0xd5, 0x8f, 0x91, 0xbb, 0x89, 0xb9, 0xed, 0x6e, 0x5a, 0x79, 0x31,
    0x11, 0x75, 0x06, 0x57, 0x9b, 0x6a, 0xb2, 0xaf, 0x69, 0x08, 0x18, 0x99, 0x20, 0x32, 0x77, 0x79,
    0x40, 0x04, 0xf9, 0xf1, 0xba, 0x1d, 0xa9, 0x0c, 0x3e, 0x99, 0x7a, 0xe9, 0x3d, 0x9a, 0x41, 0xcd,
];

fn schedule(key: u32) -> ([u8; 16], [u8; 16]) {
    let mut table = [0; 258];
    table[1] = 2;
    table[66..130].copy_from_slice(match key {
        0x01f0_0001 | 0x0300_0000 => &SPECIAL,
        _ => &NORMAL,
    });
    table[255] = 1;
    table[257] = 1;
    let k = key.to_le_bytes();
    let inv = (!key).to_le_bytes();
    let mut first = md5::Context::new();
    first.consume(k);
    first.consume(table);
    first.consume(inv);
    let h1 = first.finalize().0;
    let mut second = md5::Context::new();
    second.consume(inv);
    second.consume(h1);
    second.consume(k);
    (h1, second.finalize().0)
}

fn mask(data: &mut [u8], h: &[u8; 16]) {
    for (i, b) in data.iter_mut().enumerate() {
        let v = (i >> 24) + (i >> 16) + (i >> 8) + (i >> 5) + usize::from(h[i & 15]);
        let t = (i >> 3) + (i >> 2) + (i >> 1);
        *b ^= h[(v ^ !t) & 15] ^ i as u8;
    }
}

fn mix(data: &mut [u8], i: usize) {
    // The neighbour is read from the current state, including at wraparound.
    data[i] = !(data[i] ^ data[(i + 1) % data.len()].rotate_left(3));
}

fn xor_digest(data: &mut [u8], h: &[u8; 16]) {
    for (b, k) in data.iter_mut().zip(h.iter().cycle()) {
        *b ^= k;
    }
}

/// Decrypt one complete file in place (apple_data_out).
pub fn decrypt(key: u32, data: &mut [u8]) {
    let (h1, h2) = schedule(key);
    xor_digest(data, &h2);
    for i in (0..data.len()).rev() {
        mix(data, i);
    }
    mask(data, &h1);
}

/// Encrypt one complete file in place (apple_data_in).
/// For a single byte the neighbour is itself, so the original transform is lossy.
pub fn encrypt(key: u32, data: &mut [u8]) {
    let (h1, h2) = schedule(key);
    mask(data, &h1);
    for i in 0..data.len() {
        mix(data, i);
    }
    xor_digest(data, &h2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_answers() {
        for (key, expected) in [
            (
                0x12345678,
                [
                    0x5e, 0x3d, 0x18, 0xa0, 0x98, 0x8d, 0xc6, 0x39, 0xad, 0x3a, 0xbb, 0x41, 0x92,
                    0x8a, 0x29, 0x3f,
                ],
            ),
            (
                0x03000000,
                [
                    0xd6, 0xdd, 0x57, 0xd6, 0x45, 0x2a, 0xcb, 0xf7, 0xae, 0xe4, 0x45, 0xd0, 0x0c,
                    0x88, 0x3e, 0x9d,
                ],
            ),
            (
                0x01f00001,
                [
                    0x98, 0xcc, 0xb0, 0x0f, 0x13, 0x0f, 0x83, 0x3c, 0xf3, 0x11, 0xff, 0xa0, 0x40,
                    0x86, 0xa1, 0x30,
                ],
            ),
        ] {
            let mut data = std::array::from_fn::<_, 32, _>(|i| i as u8);
            encrypt(key, &mut data);
            assert_eq!(data[..16], expected);
            decrypt(key, &mut data);
            assert_eq!(data, std::array::from_fn(|i| i as u8));
        }
    }

    #[test]
    fn circular_boundaries() {
        for n in [0, 2, 15, 16, 17, 256, 513, 65539] {
            let original: Vec<_> = (0..n).map(|i| (i * 31) as u8).collect();
            let mut data = original.clone();
            encrypt(u32::MAX, &mut data);
            decrypt(u32::MAX, &mut data);
            assert_eq!(data, original);
        }
        let mut single = [0];
        encrypt(0x03000000, &mut single);
        assert_eq!(single, [0x18]);
        decrypt(0x03000000, &mut single);
        assert_eq!(single, [0xf9]);
    }
}
