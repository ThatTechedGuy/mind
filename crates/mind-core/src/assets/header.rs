//! What: This file is responsible for the format and the size of a picture. It reads them from the
//! first bytes of the file.
//! Why: a picture block keeps the size of its picture, thus its row has its height before the
//! file loads, and the page does not jump. The app must know the size when it makes the block,
//! and a decode of a 20 MB picture only for its size is slow.
//! How: `read` looks at the signature of each of the four formats, and reads the size from the
//! header of that format: the IHDR chunk of a PNG, the screen of a GIF, the first frame of a
//! JPEG, and the VP8, VP8L, or VP8X chunk of a WebP. Each read uses `get`, thus damaged bytes
//! give `None` and never a panic. A size of 0 is damage.

use super::AssetFormat;

/// The format and the size in pixels of the picture in `bytes`. `None` when the bytes are not a
/// PNG, a JPEG, a GIF, or a WebP, or when the header is damaged.
pub(super) fn read(bytes: &[u8]) -> Option<(AssetFormat, (u32, u32))> {
    let (format, size) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        (AssetFormat::Png, png(bytes)?)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        let size = (u16_le(bytes, 6)?, u16_le(bytes, 8)?);
        (AssetFormat::Gif, (u32::from(size.0), u32::from(size.1)))
    } else if bytes.starts_with(b"\xff\xd8") {
        (AssetFormat::Jpeg, jpeg(bytes)?)
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        (AssetFormat::Webp, webp(bytes)?)
    } else {
        return None;
    };
    (size.0 > 0 && size.1 > 0).then_some((format, size))
}

/// The two bytes at `at` as a little-endian number.
fn u16_le(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

/// The two bytes at `at` as a big-endian number.
fn u16_be(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

/// The four bytes at `at` as a little-endian number.
fn u32_le(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// The size in the IHDR chunk, which is the first chunk of each PNG.
fn png(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.get(12..16)? != b"IHDR" {
        return None;
    }
    let number = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    Some((number(16)?, number(20)?))
}

/// The size in the first start-of-frame segment of a JPEG. The walk skips the other segments by
/// their lengths.
fn jpeg(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    loop {
        if *bytes.get(at)? != 0xff {
            return None;
        }
        // Each marker can have more 0xff bytes before it.
        let marker = *bytes.get(at + 1)?;
        if marker == 0xff {
            at += 1;
            continue;
        }
        match marker {
            // The start-of-frame markers, but not DHT (C4), JPG (C8), and DAC (CC).
            0xc0..=0xcf if !matches!(marker, 0xc4 | 0xc8 | 0xcc) => {
                let height = u16_be(bytes, at + 5)?;
                let width = u16_be(bytes, at + 7)?;
                return Some((u32::from(width), u32::from(height)));
            }
            // The markers with no length.
            0x01 | 0xd0..=0xd8 => at += 2,
            _ => at += 2 + usize::from(u16_be(bytes, at + 2)?),
        }
    }
}

/// The size in the first chunk of a WebP: VP8X for an extended file, VP8 for a lossy file, and
/// VP8L for a lossless file.
fn webp(bytes: &[u8]) -> Option<(u32, u32)> {
    // A number of three bytes, little-endian, plus 1.
    let u24 = |at: usize| {
        let b = bytes.get(at..at + 3)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], 0]) + 1)
    };
    match bytes.get(12..16)? {
        b"VP8X" => Some((u24(24)?, u24(27)?)),
        b"VP8 " => {
            if bytes.get(23..26)? != b"\x9d\x01\x2a" {
                return None;
            }
            let size = |at| Some(u32::from(u16_le(bytes, at)? & 0x3fff));
            Some((size(26)?, size(28)?))
        }
        b"VP8L" => {
            if *bytes.get(20)? != 0x2f {
                return None;
            }
            let bits = u32_le(bytes, 21)?;
            Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first bytes of a file of `format` with the size `(w, h)`, as an encoder writes them.
    fn header(format: u8, (w, h): (u32, u32)) -> (AssetFormat, Vec<u8>) {
        let mut bytes = Vec::new();
        let format = match format {
            0 => {
                bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR");
                bytes.extend_from_slice(&w.to_be_bytes());
                bytes.extend_from_slice(&h.to_be_bytes());
                AssetFormat::Png
            }
            1 => {
                bytes.extend_from_slice(b"GIF89a");
                bytes.extend_from_slice(&(w as u16).to_le_bytes());
                bytes.extend_from_slice(&(h as u16).to_le_bytes());
                AssetFormat::Gif
            }
            2 => {
                // SOI, then an APP0 segment and a DHT segment, which the walk skips, then SOF2.
                bytes.extend_from_slice(b"\xff\xd8\xff\xe0\0\x10JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
                bytes.extend_from_slice(b"\xff\xff\xc4\0\x04\0\0\xff\xc2\0\x11\x08");
                bytes.extend_from_slice(&(h as u16).to_be_bytes());
                bytes.extend_from_slice(&(w as u16).to_be_bytes());
                AssetFormat::Jpeg
            }
            3 => {
                bytes.extend_from_slice(b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0");
                bytes.extend_from_slice(&(w - 1).to_le_bytes()[..3]);
                bytes.extend_from_slice(&(h - 1).to_le_bytes()[..3]);
                AssetFormat::Webp
            }
            4 => {
                bytes.extend_from_slice(b"RIFF\0\0\0\0WEBPVP8 \0\0\0\0\0\0\0\x9d\x01\x2a");
                bytes.extend_from_slice(&(w as u16).to_le_bytes());
                bytes.extend_from_slice(&(h as u16).to_le_bytes());
                AssetFormat::Webp
            }
            _ => {
                bytes.extend_from_slice(b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2f");
                bytes.extend_from_slice(&((w - 1) | ((h - 1) << 14)).to_le_bytes());
                AssetFormat::Webp
            }
        };
        (format, bytes)
    }

    /// Random sizes in each format give back their format and size. Each shorter part of a
    /// header, and random bytes, give `None` and no panic.
    #[test]
    fn random_headers_give_their_format_and_size() {
        let mut seed = 5u64;
        let mut below = |n: u32| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as u32 % n
        };
        for _ in 0..2000 {
            let format = below(6) as u8;
            // Each format can hold at least 14 bits of a size, and 0 is not a size.
            let size = (below(0x3fff) + 1, below(0x3fff) + 1);
            let (want, bytes) = header(format, size);
            assert_eq!(read(&bytes), Some((want, size)), "{format} {size:?}");
            let cut = below(bytes.len() as u32) as usize;
            assert_eq!(read(&bytes[..cut]), None, "{format} {cut}");
            let noise: Vec<u8> = (0..below(64)).map(|_| below(256) as u8).collect();
            let _ = read(&noise);
        }
        // A size of 0 is damage, and text is not a picture.
        assert_eq!(read(&header(1, (0, 5)).1), None);
        assert_eq!(read(b"hello"), None);
    }
}
