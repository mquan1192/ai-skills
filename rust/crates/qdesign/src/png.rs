//! Reads and writes the PNG files of `q design shot` and of the browsers: 8 bits per channel, not interlaced. Inflate,
//! deflate and CRC come from `flate2`; pixels are kept as RGB, a transparent part is laid on white.

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use qlib::err::QErr;
use std::io::{Read, Write};

const MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
/// Pixels of one picture: a page of 1280 px may be 78,000 px long.
const MAX_PIXELS: usize = 100_000_000;
pub(crate) type Rgb = [u8; 3];

#[derive(Clone, Default, PartialEq)]
pub(crate) struct Image {
    pub width: usize,
    pub rows: Vec<Vec<Rgb>>,
}

impl Image {
    pub(crate) fn height(&self) -> usize {
        self.rows.len()
    }
}

fn be32(b: &[u8], at: usize) -> Option<usize> {
    b.get(at..at + 4)?.try_into().ok().map(u32::from_be_bytes).and_then(|n| usize::try_from(n).ok())
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (ia, ib, ic) = (i16::from(a), i16::from(b), i16::from(c));
    let p = ia + ib - ic;
    let (pa, pb, pc) = ((p - ia).abs(), (p - ib).abs(), (p - ic).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Undo the filter of one line; `size` = bytes of one pixel.
fn unfilter(kind: u8, line: &mut [u8], above: &[u8], size: usize) -> Option<()> {
    if kind > 4 {
        return None;
    }
    // the pixel to the left and the one above it, byte by byte
    let (mut left, mut corner) = (vec![0_u8; size], vec![0_u8; size]);
    for (part, up) in line.chunks_mut(size).zip(above.chunks(size)) {
        for (((x, l), c), u) in part.iter_mut().zip(&mut left).zip(&mut corner).zip(up) {
            let guess = match kind {
                0 => 0,
                1 => *l,
                2 => *u,
                3 => u8::try_from(u16::midpoint(u16::from(*l), u16::from(*u))).unwrap_or(0),
                _ => paeth(*l, *u, *c),
            };
            *x = x.wrapping_add(guess);
            (*l, *c) = (*x, *u);
        }
    }
    Some(())
}

fn on_white(c: u8, alpha: u8) -> u8 {
    let (c, a) = (u32::from(c), u32::from(alpha));
    u8::try_from((c * a + 255 * (255 - a) + 127) / 255).unwrap_or(255)
}

/// `Err` = why the file cannot be read, as the end of a sentence.
pub(crate) fn read(data: &[u8]) -> Result<Image, String> {
    let broken = || "is not a whole PNG file".to_owned();
    let mut at = MAGIC.len();
    if !data.starts_with(MAGIC) {
        return Err("is not a PNG file".to_owned());
    }
    let (mut head, mut packed, mut palette) = (None, Vec::new(), Vec::new());
    while let Some(len) = be32(data, at) {
        let kind = data.get(at + 4..at + 8).ok_or_else(broken)?;
        let body = data.get(at + 8..at + 8 + len).ok_or_else(broken)?;
        match kind {
            b"IHDR" => head = Some(body),
            b"PLTE" => palette = body.as_chunks::<3>().0.to_vec(),
            b"IDAT" => packed.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        at += len + 12;
    }
    let head = head.ok_or_else(broken)?;
    let (Some(width), Some(height), Some([depth, colour, _, _, interlace])) = (be32(head, 0), be32(head, 4), head.get(8..13)) else {
        return Err(broken());
    };
    let size = match colour {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return Err(broken()),
    };
    if *depth != 8 || *interlace != 0 {
        return Err("has 16 bits per colour, fewer than 8, or is interlaced; save it again as a plain PNG".to_owned());
    }
    if width == 0 || height == 0 || width.saturating_mul(height) > MAX_PIXELS {
        return Err("is empty or too large".to_owned());
    }
    let (line, mut raw) = (width * size, Vec::new());
    let whole = height * (line + 1);
    ZlibDecoder::new(packed.as_slice()).take(whole as u64).read_to_end(&mut raw).map_err(|_| broken())?;
    if raw.len() != whole {
        return Err(broken());
    }
    let (mut above, mut rows) = (vec![0; line], Vec::with_capacity(height));
    for full in raw.chunks_mut(line + 1) {
        let Some((kind, row)) = full.split_first_mut() else { return Err(broken()) };
        unfilter(*kind, row, &above, size).ok_or_else(broken)?;
        let pixel = |p: &[u8]| -> Rgb {
            match (p, *colour) {
                (&[i], 3) => palette.get(usize::from(i)).copied().unwrap_or([0; 3]),
                (&[g], _) => [g; 3],
                (&[g, a], _) => [on_white(g, a); 3],
                (&[r, g, b], _) => [r, g, b],
                (&[r, g, b, a], _) => [on_white(r, a), on_white(g, a), on_white(b, a)],
                _ => [0; 3],
            }
        };
        rows.push(row.chunks_exact(size).map(pixel).collect());
        above.copy_from_slice(row);
    }
    Ok(Image { width, rows })
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    let mut crc = flate2::Crc::new();
    crc.update(kind);
    crc.update(body);
    out.extend(u32::try_from(body.len()).unwrap_or(0).to_be_bytes());
    out.extend(kind);
    out.extend(body);
    out.extend(crc.sum().to_be_bytes());
}

/// The bytes of a PNG file. Every line is stored as the difference to the one above, which suits screens.
pub(crate) fn write(img: &Image) -> Result<Vec<u8>, QErr> {
    let side = |n: usize| u32::try_from(n).unwrap_or(0).to_be_bytes();
    let mut packer = ZlibEncoder::new(Vec::new(), Compression::fast());
    let mut above = vec![[0_u8; 3]; img.width];
    for row in &img.rows {
        let mut line = Vec::with_capacity(img.width * 3 + 1);
        line.push(2);
        line.extend(row.iter().flatten().zip(above.iter().flatten()).map(|(x, u)| x.wrapping_sub(*u)));
        packer.write_all(&line)?;
        above.clone_from(row);
    }
    let mut out = MAGIC.to_vec();
    chunk(&mut out, b"IHDR", &[&side(img.width)[..], &side(img.height())[..], &[8, 2, 0, 0, 0]].concat());
    chunk(&mut out, b"IDAT", &packer.finish()?);
    chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG of raw lines (filter byte first) in the given colour type.
    fn png(width: u32, height: u32, tail: [u8; 5], raw: &[u8], palette: &[u8]) -> Result<Vec<u8>, QErr> {
        let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
        z.write_all(raw)?;
        let mut out = MAGIC.to_vec();
        chunk(&mut out, b"IHDR", &[&width.to_be_bytes()[..], &height.to_be_bytes()[..], &tail[..]].concat());
        chunk(&mut out, b"PLTE", palette);
        chunk(&mut out, b"IDAT", &z.finish()?);
        chunk(&mut out, b"IEND", &[]);
        Ok(out)
    }

    #[test]
    fn what_was_written_is_read_again() -> Result<(), QErr> {
        let shade = |x: usize, y: usize| [(x * 7) as u8, (y * 11) as u8, (x * y) as u8];
        let img = Image { width: 40, rows: (0..30).map(|y| (0..40).map(|x| shade(x, y)).collect()).collect() };
        let bytes = write(&img)?;
        assert!(read(&bytes).is_ok_and(|got| got == img));
        assert!(read(bytes.get(..bytes.len() / 2).unwrap_or(&[])).is_err());
        assert!(read(b"GIF89a").is_err());
        Ok(())
    }

    #[test]
    fn filters_colour_types_and_what_is_refused() -> Result<(), QErr> {
        // the five filters on lines of two grey pixels: 10 20
        let raw = [0, 10, 20, 1, 10, 10, 2, 0, 0, 3, 5, 5, 4, 0, 0];
        let got = read(&png(2, 5, [8, 0, 0, 0, 0], &raw, &[])?).unwrap_or_default();
        assert_eq!(got.rows, vec![vec![[10; 3], [20; 3]]; 5]);
        // half transparent black on white, and a palette
        let rgba = read(&png(1, 1, [8, 6, 0, 0, 0], &[0, 0, 0, 0, 128], &[])?).unwrap_or_default();
        assert_eq!(rgba.rows, [[[127_u8; 3]]]);
        let indexed = read(&png(2, 1, [8, 3, 0, 0, 0], &[0, 1, 0], &[1, 2, 3, 4, 5, 6])?).unwrap_or_default();
        assert_eq!(indexed.rows, [[[4_u8, 5, 6], [1, 2, 3]]]);
        for tail in [[16, 2, 0, 0, 0], [8, 2, 0, 0, 1], [8, 5, 0, 0, 0]] {
            assert!(read(&png(1, 1, tail, &[0, 0, 0, 0], &[])?).is_err());
        }
        assert!(read(&png(1, 1, [8, 0, 0, 0, 0], &[9, 0], &[])?).is_err(), "an unknown filter");
        Ok(())
    }
}
