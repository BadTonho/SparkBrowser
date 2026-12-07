//! Wallpaper Engine textures (`.tex`), turned into something the new tab's scene player can upload
//! to WebGL: raw RGBA pixels for the formats Wallpaper Engine packs itself (plain, DXT1/3/5, RG88,
//! R8, LZ4 compressed or not), or the picture or video file a texture carries as it is.
//!
//! The layout, all little endian:
//! - `TEXV0005\0`, `TEXI0001\0`, then format, flags, texture width and height (padded), image width
//!   and height (the part that is used), and one more number;
//! - `TEXB000n\0` and the image count; `TEXB0003` adds a FreeImage format (`-1` for raw pixels) and
//!   `TEXB0004` that and a video flag;
//! - each image: its mipmap count, and each mipmap: width, height, (from `TEXB0002`) whether it is LZ4
//!   compressed and its size once decompressed, then its byte count and bytes;
//! - with the sprite flag, `TEXS000n\0`, the frame count, (`TEXS0003`) the sheet size, and per frame
//!   the image, its time and its rectangle.
use serde_json::{json, Value};

/// Textures larger than this (once decompressed) are refused.
const MAX_PIXELS: u64 = 8192 * 8192;
const MAX_IMAGES: i32 = 64;
const MAX_MIPMAPS: i32 = 32;
const MAX_FRAMES: i32 = 4096;
/// Flag: the texture is a sprite sheet with frames.
const FLAG_SPRITE: u32 = 4;

#[derive(Debug, PartialEq)]
pub(super) enum Body {
    /// Width × height × 4 bytes, rows top to bottom.
    Rgba(Vec<u8>),
    /// A picture or video file carried as it is.
    File { mime: &'static str, bytes: Vec<u8> },
}

#[derive(Debug)]
pub(super) struct Texture {
    /// What the page needs besides the pixels: sizes, format, flags and sprite frames.
    pub meta: Value,
    pub width: u32,
    pub height: u32,
    pub body: Body,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(len)
            .filter(|end| *end <= self.bytes.len());
        let end = end.ok_or_else(|| format!("the texture ends early (at byte {})", self.at))?;
        let part = &self.bytes[self.at..end];
        self.at = end;
        Ok(part)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| "short number")?,
        ))
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(self.u32()? as i32)
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_bits(self.u32()?))
    }
    /// A name ended by a zero byte, at most 16 bytes long.
    fn name(&mut self) -> Result<String, String> {
        let rest = &self.bytes[self.at..];
        let end = rest
            .iter()
            .take(17)
            .position(|b| *b == 0)
            .ok_or("a texture section name has no end")?;
        let name = String::from_utf8_lossy(&rest[..end]).into_owned();
        self.at += end + 1;
        Ok(name)
    }
}

struct Mipmap<'a> {
    width: u32,
    height: u32,
    lz4: Option<usize>,
    bytes: &'a [u8],
}

pub(super) fn decode(bytes: &[u8]) -> Result<Texture, String> {
    let mut r = Reader { bytes, at: 0 };
    let magic = r.name()?;
    if !magic.starts_with("TEXV") {
        return Err(format!("not a Wallpaper Engine texture ({magic:?})"));
    }
    r.name()?;
    let format = r.u32()?;
    let flags = r.u32()?;
    let (texture_width, texture_height) = (r.u32()?, r.u32()?);
    let (image_width, image_height) = (r.u32()?, r.u32()?);
    r.u32()?;
    let container = r.name()?;
    let count = r.i32()?;
    if !(1..=MAX_IMAGES).contains(&count) {
        return Err(format!("the texture says it has {count} images"));
    }
    let mut file_format = -1;
    match container.as_str() {
        "TEXB0001" | "TEXB0002" => {}
        "TEXB0003" => file_format = r.i32()?,
        "TEXB0004" => {
            file_format = r.i32()?;
            r.u32()?;
        }
        other => return Err(format!("unknown texture container {other:?}")),
    }
    let mut first: Option<Mipmap> = None;
    for image in 0..count {
        let mipmaps = r.i32()?;
        if !(1..=MAX_MIPMAPS).contains(&mipmaps) {
            return Err(format!("image {image} says it has {mipmaps} mipmaps"));
        }
        for level in 0..mipmaps {
            let (width, height) = (r.u32()?, r.u32()?);
            let lz4 = if container == "TEXB0001" {
                None
            } else {
                let compressed = r.u32()? == 1;
                let size = r.u32()? as usize;
                compressed.then_some(size)
            };
            let len = r.u32()? as usize;
            let data = r.take(len)?;
            if image == 0 && level == 0 {
                first = Some(Mipmap {
                    width,
                    height,
                    lz4,
                    bytes: data,
                });
            }
        }
    }
    let frames = if flags & FLAG_SPRITE != 0 {
        sprite_frames(&mut r)?
    } else {
        json!(null)
    };
    let first = first.ok_or("the texture has no image")?;
    let data = match first.lz4 {
        Some(size) => lz4_block(first.bytes, size)?,
        None => first.bytes.to_vec(),
    };
    let meta = json!({
        "format": format,
        "flags": flags,
        "textureWidth": texture_width,
        "textureHeight": texture_height,
        "imageWidth": image_width,
        "imageHeight": image_height,
        "sprite": frames,
    });
    // A picture or video file inside the texture (the FreeImage format says which, or the bytes do).
    if let Some(mime) = file_mime(file_format, &data) {
        return Ok(Texture {
            meta,
            width: first.width,
            height: first.height,
            body: Body::File { mime, bytes: data },
        });
    }
    let (width, height) = (first.width, first.height);
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(format!("the texture is {width}×{height}"));
    }
    let rgba = match format {
        0 => expand(&data, width, height, 4, |p| [p[0], p[1], p[2], p[3]])?,
        8 => expand(&data, width, height, 2, |p| [p[0], p[1], 0, 255])?,
        9 => expand(&data, width, height, 1, |p| [p[0], 0, 0, 255])?,
        7 => dxt(&data, width, height, Dxt::One)?,
        6 => dxt(&data, width, height, Dxt::Three)?,
        4 => dxt(&data, width, height, Dxt::Five)?,
        other => return Err(format!("unknown texture format {other}")),
    };
    Ok(Texture {
        meta,
        width,
        height,
        body: Body::Rgba(rgba),
    })
}

/// The frames of a sprite sheet: `[[image, seconds, x, y, width, widthY, heightX, height], …]` with
/// the sheet's size when the texture gives it.
fn sprite_frames(r: &mut Reader) -> Result<Value, String> {
    let version = r.name()?;
    let count = r.i32()?;
    if !(0..=MAX_FRAMES).contains(&count) {
        return Err(format!("the sprite says it has {count} frames"));
    }
    let sheet = if version == "TEXS0003" {
        Some((r.u32()?, r.u32()?))
    } else {
        None
    };
    let mut frames = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let image = r.i32()?;
        let time = r.f32()?;
        let mut rect = [0f32; 6];
        for value in &mut rect {
            *value = if version == "TEXS0001" {
                r.i32()? as f32
            } else {
                r.f32()?
            };
        }
        frames.push(json!([
            image, time, rect[0], rect[1], rect[2], rect[3], rect[4], rect[5]
        ]));
    }
    Ok(json!({ "sheet": sheet.map(|(w, h)| json!([w, h])), "frames": frames }))
}

fn file_mime(file_format: i32, data: &[u8]) -> Option<&'static str> {
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        return Some("video/mp4");
    }
    if let Some((mime, _)) = super::protocol::sniff_bytes(&data[..data.len().min(16)]) {
        return Some(mime);
    }
    // FreeImage: 2 JPEG, 13 PNG, 25 GIF; any other known one is not something the page can open.
    match file_format {
        2 => Some("image/jpeg"),
        13 => Some("image/png"),
        25 => Some("image/gif"),
        _ => None,
    }
}

fn expand(
    data: &[u8],
    width: u32,
    height: u32,
    size: usize,
    pixel: impl Fn(&[u8]) -> [u8; 4],
) -> Result<Vec<u8>, String> {
    let count = width as usize * height as usize;
    if data.len() < count * size {
        return Err(format!(
            "the texture has {} bytes for {width}×{height}",
            data.len()
        ));
    }
    let mut out = Vec::with_capacity(count * 4);
    for chunk in data.chunks_exact(size).take(count) {
        out.extend_from_slice(&pixel(chunk));
    }
    Ok(out)
}

/// LZ4 block decompression (no frame header), into exactly `size` bytes.
pub(super) fn lz4_block(input: &[u8], size: usize) -> Result<Vec<u8>, String> {
    if size as u64 > MAX_PIXELS * 4 {
        return Err(format!("the texture would be {size} bytes"));
    }
    let mut out: Vec<u8> = Vec::with_capacity(size);
    let mut at = 0;
    let broken = || "the compressed texture is damaged".to_string();
    let length = |at: &mut usize, mut value: usize| -> Result<usize, String> {
        if value == 15 {
            loop {
                let byte = *input.get(*at).ok_or_else(broken)?;
                *at += 1;
                value += byte as usize;
                if byte != 255 {
                    break;
                }
            }
        }
        Ok(value)
    };
    while at < input.len() {
        let token = input[at];
        at += 1;
        let literals = length(&mut at, (token >> 4) as usize)?;
        let end = at.checked_add(literals).filter(|end| *end <= input.len());
        let end = end.ok_or_else(broken)?;
        out.extend_from_slice(&input[at..end]);
        at = end;
        if at >= input.len() {
            break;
        }
        let offset = u16::from_le_bytes([
            *input.get(at).ok_or_else(broken)?,
            *input.get(at + 1).ok_or_else(broken)?,
        ]) as usize;
        at += 2;
        let matched = length(&mut at, (token & 15) as usize)? + 4;
        if offset == 0 || offset > out.len() || out.len() + matched > size {
            return Err(broken());
        }
        let start = out.len() - offset;
        for i in 0..matched {
            let byte = out[start + i];
            out.push(byte);
        }
    }
    if out.len() != size {
        return Err(format!(
            "the compressed texture gave {} bytes instead of {size}",
            out.len()
        ));
    }
    Ok(out)
}

#[derive(Clone, Copy)]
enum Dxt {
    One,
    Three,
    Five,
}

fn rgb565(value: u16) -> [u8; 3] {
    let r = (value >> 11) & 31;
    let g = (value >> 5) & 63;
    let b = value & 31;
    [
        ((r << 3) | (r >> 2)) as u8,
        ((g << 2) | (g >> 4)) as u8,
        ((b << 3) | (b >> 2)) as u8,
    ]
}

/// DXT1, DXT3 or DXT5 blocks to RGBA.
fn dxt(data: &[u8], width: u32, height: u32, kind: Dxt) -> Result<Vec<u8>, String> {
    let (w, h) = (width as usize, height as usize);
    let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
    let block = if matches!(kind, Dxt::One) { 8 } else { 16 };
    if data.len() < bw * bh * block {
        return Err(format!(
            "the texture has {} bytes for {width}×{height} in DXT",
            data.len()
        ));
    }
    let mut out = vec![0u8; w * h * 4];
    for by in 0..bh {
        for bx in 0..bw {
            let b = &data[(by * bw + bx) * block..][..block];
            let (alpha, colour) = match kind {
                Dxt::One => (None, b),
                _ => (Some(&b[..8]), &b[8..]),
            };
            let c0 = u16::from_le_bytes([colour[0], colour[1]]);
            let c1 = u16::from_le_bytes([colour[2], colour[3]]);
            let (p0, p1) = (rgb565(c0), rgb565(c1));
            let mix = |a: u8, b: u8, wa: u16, wb: u16| {
                ((a as u16 * wa + b as u16 * wb) / (wa + wb)) as u8
            };
            let mut palette = [[0u8; 4]; 4];
            palette[0] = [p0[0], p0[1], p0[2], 255];
            palette[1] = [p1[0], p1[1], p1[2], 255];
            if c0 > c1 || !matches!(kind, Dxt::One) {
                palette[2] = [
                    mix(p0[0], p1[0], 2, 1),
                    mix(p0[1], p1[1], 2, 1),
                    mix(p0[2], p1[2], 2, 1),
                    255,
                ];
                palette[3] = [
                    mix(p0[0], p1[0], 1, 2),
                    mix(p0[1], p1[1], 1, 2),
                    mix(p0[2], p1[2], 1, 2),
                    255,
                ];
            } else {
                palette[2] = [
                    mix(p0[0], p1[0], 1, 1),
                    mix(p0[1], p1[1], 1, 1),
                    mix(p0[2], p1[2], 1, 1),
                    255,
                ];
                palette[3] = [0, 0, 0, 0];
            }
            let indices = u32::from_le_bytes([colour[4], colour[5], colour[6], colour[7]]);
            let alphas = alpha.map(|a| block_alpha(a, kind));
            for py in 0..4 {
                for px in 0..4 {
                    let (x, y) = (bx * 4 + px, by * 4 + py);
                    if x >= w || y >= h {
                        continue;
                    }
                    let i = py * 4 + px;
                    let mut pixel = palette[((indices >> (2 * i)) & 3) as usize];
                    if let Some(alphas) = &alphas {
                        pixel[3] = alphas[i];
                    }
                    out[(y * w + x) * 4..][..4].copy_from_slice(&pixel);
                }
            }
        }
    }
    Ok(out)
}

/// The 16 alpha values of a DXT3 or DXT5 block.
fn block_alpha(a: &[u8], kind: Dxt) -> [u8; 16] {
    let mut out = [0u8; 16];
    if matches!(kind, Dxt::Three) {
        for (i, value) in out.iter_mut().enumerate() {
            let nibble = (a[i / 2] >> ((i % 2) * 4)) & 15;
            *value = nibble * 17;
        }
        return out;
    }
    let (a0, a1) = (a[0] as u16, a[1] as u16);
    let mut table = [0u16; 8];
    table[0] = a0;
    table[1] = a1;
    if a0 > a1 {
        for i in 1..7 {
            table[i + 1] = ((7 - i as u16) * a0 + i as u16 * a1) / 7;
        }
    } else {
        for i in 1..5 {
            table[i + 1] = ((5 - i as u16) * a0 + i as u16 * a1) / 5;
        }
        table[6] = 0;
        table[7] = 255;
    }
    let bits = a[2..8]
        .iter()
        .enumerate()
        .fold(0u64, |acc, (i, b)| acc | ((*b as u64) << (8 * i)));
    for (i, value) in out.iter_mut().enumerate() {
        *value = table[((bits >> (3 * i)) & 7) as usize] as u8;
    }
    out
}
