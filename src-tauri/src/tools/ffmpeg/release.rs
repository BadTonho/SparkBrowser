//! The FFmpeg build Spark downloads: published by `.github/workflows/ffmpeg-tools.yml` in the
//! `tools-ffmpeg-<version>-<build>` release, with the hashes of its `SHA256SUMS` and the sizes of its
//! `SIZES` copied here (docs/en/contributing/ffmpeg-tools.md). Nothing is downloaded for a system
//! whose hashes are empty.

/// The FFmpeg version; also the name of the folder it is kept in.
pub const VERSION: &str = "9.1";
/// The build of that version, the last part of the release tag.
pub const BUILD: &str = "2";
const REPOSITORY: &str = "BadTonho/SparkBrowser";

pub struct Asset {
    /// File name in the release (gzip of the program).
    pub file: &'static str,
    /// SHA-256 of the compressed file, checked before it is unpacked.
    pub compressed_sha256: &'static str,
    /// Size of the compressed file in bytes.
    pub compressed_bytes: u64,
    /// SHA-256 of the program, checked when it is installed and before Spark first runs it.
    pub program_sha256: &'static str,
}

#[cfg(all(windows, target_arch = "x86_64"))]
const ASSET: Option<Asset> = Some(Asset {
    file: "ffmpeg-9.1-windows-x86_64.exe.gz",
    compressed_sha256: "d0a726ba6cb0861d6ed5e5a87d975a1d4ec681e8f2e33df6f4ac8207acd54c45",
    compressed_bytes: 2_411_916,
    program_sha256: "c45107c783b97953aa33660191fc3a74934d57d1757d4033e5d0f4eab0c06f20",
});
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const ASSET: Option<Asset> = Some(Asset {
    file: "ffmpeg-9.1-linux-x86_64.gz",
    compressed_sha256: "297f462386acfa3c88b24d268bdb56e75fb0ad0fc41ecfa8898ffe76814dfa1d",
    compressed_bytes: 2_499_962,
    program_sha256: "133df1811107d22efa1835255b06ceb220028900bf9d114e8d78ac41429ce2cb",
});
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
const ASSET: Option<Asset> = None;

/// The build for this system, when one has been published and its hashes recorded.
pub fn asset() -> Option<&'static Asset> {
    ASSET.as_ref().filter(|asset| {
        asset.compressed_sha256.len() == 64
            && asset.program_sha256.len() == 64
            && asset.compressed_bytes > 0
    })
}

pub fn url(asset: &Asset) -> String {
    format!(
        "https://github.com/{REPOSITORY}/releases/download/tools-ffmpeg-{VERSION}-{BUILD}/{}",
        asset.file
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_address_names_the_tagged_release() {
        let asset = super::Asset {
            file: "ffmpeg-9.1-linux-x86_64.gz",
            compressed_sha256: "",
            compressed_bytes: 0,
            program_sha256: "",
        };
        assert_eq!(
            super::url(&asset),
            "https://github.com/BadTonho/SparkBrowser/releases/download/tools-ffmpeg-9.1-2/ffmpeg-9.1-linux-x86_64.gz"
        );
    }
}
