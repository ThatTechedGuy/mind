//! Attachments for `_assets/`: small PNG files with their content hash as the file name.

use std::fs;
use std::io;
use std::path::Path;

use crate::random::Random;

/// The width and the height of each image, in pixels.
const IMAGE_SIZE: u8 = 4;

/// Writes `count` PNG files to the folder `dir` and returns their file names.
pub(crate) fn write_images(
    dir: &Path,
    random: &mut Random,
    count: usize,
) -> io::Result<Vec<String>> {
    fs::create_dir_all(dir)?;
    let mut names = Vec::with_capacity(count);
    for _ in 0..count {
        let bytes = png(random);
        let name = format!("{:016x}.png", content_hash(&bytes));
        fs::write(dir.join(&name), &bytes)?;
        names.push(name);
    }
    Ok(names)
}

/// Returns a valid PNG file: RGB pixels with random colours and no compression.
fn png(random: &mut Random) -> Vec<u8> {
    let mut header = Vec::new();
    header.extend_from_slice(&u32::from(IMAGE_SIZE).to_be_bytes());
    header.extend_from_slice(&u32::from(IMAGE_SIZE).to_be_bytes());
    // Bit depth 8, colour type 2 (RGB), compression 0, filter 0, no interlace.
    header.extend_from_slice(&[8, 2, 0, 0, 0]);

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    push_chunk(&mut out, b"IHDR", &header);
    push_chunk(&mut out, b"IDAT", &zlib_stored(&pixel_rows(random)));
    push_chunk(&mut out, b"IEND", &[]);
    out
}

/// Returns the image data: each row is a filter byte (0, no filter) and the RGB pixels.
fn pixel_rows(random: &mut Random) -> Vec<u8> {
    let row_length = 1 + usize::from(IMAGE_SIZE) * 3;
    let mut rows = vec![0_u8; row_length * usize::from(IMAGE_SIZE)];
    for (index, byte) in rows.iter_mut().enumerate() {
        if index % row_length != 0 {
            *byte = random.next_u64().to_le_bytes()[0];
        }
    }
    rows
}

/// Returns a zlib stream with one stored (not compressed) deflate block.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let length = u16::try_from(data.len()).expect("the image is smaller than 64 KiB");
    let mut out = vec![0x78, 0x01, 0x01];
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(&(!length).to_le_bytes());
    out.extend_from_slice(data);
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

/// Appends one PNG chunk: its length, its type, its data, and the CRC of the type and the data.
fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    let length = u32::try_from(data.len()).expect("the chunk is smaller than 4 GiB");
    out.extend_from_slice(&length.to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut low, mut high) = (1_u32, 0_u32);
    for &byte in bytes {
        low = (low + u32::from(byte)) % 65_521;
        high = (high + low) % 65_521;
    }
    (high << 16) | low
}

/// FNV-1a, 64 bits. A stand-in for the content hash of the core, which the contract will choose.
fn content_hash(bytes: &[u8]) -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325_u64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01B3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_gives_the_reference_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn adler32_gives_the_reference_value() {
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn iend_chunk_has_the_reference_crc() {
        let mut out = Vec::new();
        push_chunk(&mut out, b"IEND", &[]);
        assert_eq!(
            out,
            [0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]
        );
    }
}
