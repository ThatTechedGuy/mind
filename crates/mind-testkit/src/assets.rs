//! Attachments for `_assets/`: small PNG files with their content hash as the file name.

use std::fs;
use std::io;
use std::path::Path;

use crate::random::RandomSource;

/// The width and the height of each image, in pixels.
const IMAGE_SIZE_PIXELS: u8 = 4;

/// Writes `count` PNG files to the folder `dir` and returns their file names.
///
/// # Errors
///
/// Returns an error if the function cannot write the folder or a file.
pub(crate) fn write_random_png_files(
    dir: &Path,
    random: &mut RandomSource,
    count: usize,
) -> io::Result<Vec<String>> {
    fs::create_dir_all(dir)?;
    let mut file_names = Vec::with_capacity(count);
    for _ in 0..count {
        let bytes = random_png_bytes(random);
        let file_name = format!("{:016x}.png", compute_content_hash(&bytes));
        fs::write(dir.join(&file_name), &bytes)?;
        file_names.push(file_name);
    }
    Ok(file_names)
}

/// Returns a valid PNG file with random RGB pixels and no compression.
fn random_png_bytes(random: &mut RandomSource) -> Vec<u8> {
    let mut header = Vec::new();
    header.extend_from_slice(&u32::from(IMAGE_SIZE_PIXELS).to_be_bytes());
    header.extend_from_slice(&u32::from(IMAGE_SIZE_PIXELS).to_be_bytes());
    // The header bytes are: bit depth 8, colour type 2 (RGB), compression 0, filter 0,
    // and no interlace.
    header.extend_from_slice(&[8, 2, 0, 0, 0]);

    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    append_png_chunk(&mut png, b"IHDR", &header);
    let pixel_rows = random_pixel_rows(random);
    append_png_chunk(&mut png, b"IDAT", &wrap_in_stored_zlib_stream(&pixel_rows));
    append_png_chunk(&mut png, b"IEND", &[]);
    png
}

/// Returns the image rows.
///
/// Each row is a filter byte, then the RGB pixels. The filter byte 0 means "no filter".
fn random_pixel_rows(random: &mut RandomSource) -> Vec<u8> {
    let row_length = 1 + usize::from(IMAGE_SIZE_PIXELS) * 3;
    let mut rows = vec![0_u8; row_length * usize::from(IMAGE_SIZE_PIXELS)];
    for (index, byte) in rows.iter_mut().enumerate() {
        if index % row_length != 0 {
            *byte = random.next_u64().to_le_bytes()[0];
        }
    }
    rows
}

/// Returns a zlib stream with one deflate block that has no compression.
///
/// A PNG decoder accepts this block, thus the generator needs no compression library.
fn wrap_in_stored_zlib_stream(bytes: &[u8]) -> Vec<u8> {
    let length = u16::try_from(bytes.len()).expect("the image is smaller than 64 KiB");
    let mut stream = vec![0x78, 0x01, 0x01];
    stream.extend_from_slice(&length.to_le_bytes());
    stream.extend_from_slice(&(!length).to_le_bytes());
    stream.extend_from_slice(bytes);
    stream.extend_from_slice(&compute_adler32(bytes).to_be_bytes());
    stream
}

/// Appends one PNG chunk to `png`.
///
/// A chunk has its length, its type, its bytes, and the CRC of the type and the bytes.
fn append_png_chunk(png: &mut Vec<u8>, chunk_type: &[u8; 4], bytes: &[u8]) {
    let length = u32::try_from(bytes.len()).expect("the chunk is smaller than 4 GiB");
    png.extend_from_slice(&length.to_be_bytes());
    let start = png.len();
    png.extend_from_slice(chunk_type);
    png.extend_from_slice(bytes);
    let crc = compute_crc32(&png[start..]);
    png.extend_from_slice(&crc.to_be_bytes());
}

/// Returns the CRC-32 checksum that PNG chunks use.
fn compute_crc32(bytes: &[u8]) -> u32 {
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

/// Returns the Adler-32 checksum that a zlib stream ends with.
fn compute_adler32(bytes: &[u8]) -> u32 {
    let (mut low, mut high) = (1_u32, 0_u32);
    for &byte in bytes {
        low = (low + u32::from(byte)) % 65_521;
        high = (high + low) % 65_521;
    }
    (high << 16) | low
}

/// Returns the FNV-1a hash of 64 bits.
///
/// The hash replaces the content hash of the core until the contract selects one.
fn compute_content_hash(bytes: &[u8]) -> u64 {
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
        assert_eq!(compute_crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn adler32_gives_the_reference_value() {
        assert_eq!(compute_adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn iend_chunk_has_the_reference_crc() {
        let mut png = Vec::new();
        append_png_chunk(&mut png, b"IEND", &[]);
        assert_eq!(
            png,
            [0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]
        );
    }
}
