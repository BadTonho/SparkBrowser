//! Icons of the menu entries. A jump list takes icon files only, so each site icon is written as an
//! `.ico` holding a PNG, in a folder of the profile that keeps just the ones in use.
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io::Cursor,
    path::{Path, PathBuf},
};

pub const FOLDER: &str = "jump-list-icons";
const SIZE: u32 = 32;

/// Wraps a square PNG no larger than 256 pixels in the icon file format.
fn container(png: &[u8], size: u32) -> Vec<u8> {
    // In the format, 0 stands for 256.
    let side = u8::try_from(size).unwrap_or(0);
    let mut ico = vec![0, 0, 1, 0, 1, 0, side, side, 0, 0, 1, 0, 32, 0];
    ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend_from_slice(png);
    ico
}

fn to_ico(png: &[u8]) -> Result<Vec<u8>, String> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?
        .resize_exact(SIZE, SIZE, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let mut encoded = Cursor::new(Vec::new());
    image
        .write_to(&mut encoded, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(container(&encoded.into_inner(), SIZE))
}

/// The icon file of a site icon, written if it is not there yet.
pub fn write(folder: &Path, png: &[u8]) -> Result<PathBuf, String> {
    let name: String = Sha256::digest(png)
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let path = folder.join(format!("{name}.ico"));
    if !path.is_file() {
        let ico = to_ico(png)?;
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        std::fs::write(&path, ico).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

/// Removes the icons of sites no longer listed, so the folder keeps no trace of them.
pub fn keep_only(folder: &Path, used: &HashSet<PathBuf>) {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => {
            crate::error_log::ignored::<(), _>(Err(error));
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !used.contains(&path) {
            crate::error_log::ignored(std::fs::remove_file(path));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png() -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(64, 64, image::Rgba([10, 20, 30, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn a_site_icon_becomes_an_icon_file_and_unused_ones_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), &png()).unwrap();
        let ico = std::fs::read(&path).unwrap();
        assert_eq!(&ico[..8], &[0, 0, 1, 0, 1, 0, 32, 32]);
        let length = u32::from_le_bytes(ico[14..18].try_into().unwrap()) as usize;
        assert_eq!(ico.len(), 22 + length);
        assert_eq!(&ico[22..26], b"\x89PNG");
        assert!(write(dir.path(), b"not a png").is_err());
        keep_only(dir.path(), &HashSet::from([path.clone()]));
        assert!(path.exists());
        keep_only(dir.path(), &HashSet::new());
        assert!(!path.exists());
    }
}
