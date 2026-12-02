//! Bounded previews for formats outside the platform image decoders.
mod tools;

use image::{DynamicImage, ImageFormat, ImageReader, Limits};
use pelite::PeFile;
use std::{
    cmp::Reverse,
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

pub(super) const MAX_PNG: usize = 64 * 1024;
const MAX_EXE: u64 = 128 * 1024 * 1024;
const MAX_ICON: usize = 512 * 1024;
const WEBP_MAX_SIDE: u32 = 16_384;
pub(super) type Preview = Result<Option<Vec<u8>>, &'static str>;

pub(super) fn thumbnail(file: File, size: u64, root: &Path, path: &Path, header: &[u8]) -> Preview {
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    if header.starts_with(b"MZ") && extension.eq_ignore_ascii_case("exe") {
        return if size <= MAX_EXE {
            exe_icon(&read_bounded(file, MAX_EXE)?)
        } else {
            Ok(None)
        };
    }
    if header.starts_with(b"RIFF") && header.get(8..12) == Some(b"WEBP") {
        return if size <= super::MAX_FILE {
            decode(
                &read_bounded(file, super::MAX_FILE)?,
                ImageFormat::WebP,
                WEBP_MAX_SIDE,
            )
            .and_then(encode)
            .map(Some)
            .ok_or("Download preview could not decode WebP")
        } else {
            Ok(None)
        };
    }
    let Some(tool) = tools::Converter::detect(header, extension) else {
        return Ok(None);
    };
    tools::thumbnail(tool, file, size, root)
}

pub(super) fn read_bounded(file: File, limit: u64) -> Result<Vec<u8>, &'static str> {
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Download preview could not read the file")?;
    if bytes.len() as u64 > limit {
        return Err("Download preview input grew beyond the size limit");
    }
    Ok(bytes)
}

fn exe_icon(bytes: &[u8]) -> Preview {
    let pe = PeFile::from_bytes(bytes).map_err(|_| "Download preview could not read PE headers")?;
    let resources = match pe.resources() {
        Ok(resources) => resources,
        Err(pelite::Error::Null) => return Ok(None),
        Err(_) => return Err("Download preview could not read PE resources"),
    };
    let Some(group) = resources.icons().next() else {
        return Ok(None);
    };
    let (_, group) = group.map_err(|_| "Download preview could not read the PE icon group")?;
    // A zero width or height denotes 256 pixels in the icon resource.
    let dimension = |value: u8| if value == 0 { 256 } else { u32::from(value) };
    let mut entries = group.entries().iter().collect::<Vec<_>>();
    entries.sort_by_key(|entry| {
        let side = dimension(entry.bWidth).max(dimension(entry.bHeight));
        (
            side < super::THUMBNAIL_SIDE,
            side.abs_diff(super::THUMBNAIL_SIDE),
            Reverse(entry.wBitCount),
        )
    });
    for entry in entries.into_iter().take(16) {
        let Ok(data) = group.image(entry.nId) else {
            continue;
        };
        if data.len() > MAX_ICON || data.len() != entry.bytes_in_resource() as usize {
            continue;
        }
        // Wrap a single RT_ICON in a one-image ICO directory. ICO supports both PNG and DIB.
        let mut icon = vec![
            0,
            0,
            1,
            0,
            1,
            0,
            entry.bWidth,
            entry.bHeight,
            entry.bColorCount,
            0,
        ];
        icon.extend_from_slice(&entry.wPlanes.to_le_bytes());
        icon.extend_from_slice(&entry.wBitCount.to_le_bytes());
        icon.extend_from_slice(&(data.len() as u32).to_le_bytes());
        icon.extend_from_slice(&22u32.to_le_bytes());
        icon.extend_from_slice(data);
        if let Some(png) = decode(&icon, ImageFormat::Ico, 256).and_then(encode) {
            return Ok(Some(png));
        }
    }
    Err("Download preview could not decode an embedded PE icon")
}

fn decode(bytes: &[u8], format: ImageFormat, max_side: u32) -> Option<DynamicImage> {
    let (width, height) = ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .ok()?;
    super::thumbnail_size(width, height)?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(max_side);
    limits.max_image_height = Some(max_side);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().ok()
}

fn encode(image: DynamicImage) -> Option<Vec<u8>> {
    let (width, height) = super::thumbnail_size(image.width(), image.height())?;
    let mut png = Cursor::new(Vec::new());
    image
        .thumbnail_exact(width, height)
        .write_to(&mut png, ImageFormat::Png)
        .ok()?;
    let png = png.into_inner();
    (png.len() <= MAX_PNG).then_some(png)
}
