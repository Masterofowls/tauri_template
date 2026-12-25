//! Windows has no counter of its own, only a place for a small picture.

#[cfg(windows)]
use tauri::image::Image;

const SIZE: usize = 32;
const BACK: [u8; 3] = [0xc4, 0x2b, 0x1c];
/// Rows of three pixels, the left one is the highest bit.
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 2, 2],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];
const PLUS: [u8; 5] = [0, 2, 7, 2, 0];

#[cfg(windows)]
pub fn counter(count: u32) -> Image<'static> {
    Image::new_owned(draw(count), SIZE as u32, SIZE as u32)
}

fn draw(count: u32) -> Vec<u8> {
    let mut pixels = vec![0; SIZE * SIZE * 4];
    let middle = (SIZE as f32 - 1.0) / 2.0;
    for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((index % SIZE) as f32, (index / SIZE) as f32);
        // One pixel of a soft edge.
        let inside = SIZE as f32 / 2.0 - (x - middle).hypot(y - middle);
        pixel[..3].copy_from_slice(&BACK);
        pixel[3] = (inside.clamp(0.0, 1.0) * 255.0) as u8;
    }
    let signs = signs(count);
    let scale = [6, 4, 3, 2][signs.len()];
    let width = signs.len() * 3 * scale + (signs.len() - 1) * scale;
    let (left, top) = ((SIZE - width) / 2, (SIZE - 5 * scale) / 2);
    for (place, sign) in signs.iter().enumerate() {
        for y in 0..5 * scale {
            for x in 0..3 * scale {
                if sign[y / scale] & (4 >> (x / scale)) != 0 {
                    let x = left + place * 4 * scale + x;
                    let start = ((top + y) * SIZE + x) * 4;
                    pixels[start..start + 4].fill(255);
                }
            }
        }
    }
    pixels
}

fn signs(count: u32) -> Vec<[u8; 5]> {
    if count > 99 {
        return vec![DIGITS[9], DIGITS[9], PLUS];
    }
    count
        .to_string()
        .bytes()
        .map(|digit| DIGITS[usize::from(digit - b'0')])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_length_fits_into_the_circle() {
        for count in [1, 8, 10, 99, 100, 4_000_000] {
            let pixels = draw(count);
            let white: Vec<_> = (0..SIZE * SIZE)
                .filter(|index| pixels[index * 4..][..4] == [255; 4])
                .collect();
            assert!(!white.is_empty(), "{count}");
            let middle = (SIZE as f32 - 1.0) / 2.0;
            for index in white {
                let (x, y) = ((index % SIZE) as f32, (index / SIZE) as f32);
                assert!((x - middle).hypot(y - middle) < 15.5, "{count}: {x} {y}");
            }
        }
        assert_eq!(draw(100), draw(101));
        assert_ne!(draw(98), draw(99));
    }
}
