use flate2::read::DeflateDecoder;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

#[cfg(test)]
use flate2::{Compression, write::DeflateEncoder};
#[cfg(test)]
use std::io::Write;

pub const BUNDLE_MAGIC: &[u8; 4] = b"TTLB";

/// Validates that a relative path inside a bundle cannot escape the target install directory.
pub fn sanitize_rel_path(rel: &str) -> Result<PathBuf, String> {
    let trimmed = rel.trim().replace('\\', "/");
    if trimmed.is_empty() || trimmed.starts_with('/') {
        return Err(format!("Invalid bundle path: {rel:?}"));
    }
    let mut out = PathBuf::new();
    for comp in Path::new(&trimmed).components() {
        match comp {
            Component::Normal(seg) => out.push(seg),
            Component::CurDir => {}
            _ => return Err(format!("Unsafe bundle path: {rel:?}")),
        }
    }
    if out.as_os_str().is_empty() {
        return Err(format!("Empty normalized bundle path: {rel:?}"));
    }
    Ok(out)
}

/// Validates a user-chosen install directory (must be absolute and not a bare drive root).
pub fn validate_install_dir(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err("Please choose an installation folder.".into());
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err("Installation path must be an absolute folder path.".into());
    }
    let normal_count = path
        .components()
        .filter(|c| matches!(c, Component::Normal(_)))
        .count();
    if normal_count == 0 {
        return Err("Cannot install directly into a drive root. Choose a subfolder.".into());
    }
    Ok(path)
}

/// Encodes `(relative_path, bytes)` entries into a raw-deflate `TTLB` bundle.
#[cfg(test)]
pub fn pack_bundle(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    let mut raw = Vec::new();
    raw.extend_from_slice(BUNDLE_MAGIC);
    raw.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (rel, data) in entries {
        let _ = sanitize_rel_path(rel)?;
        let path_bytes = rel.as_bytes();
        raw.extend_from_slice(&(path_bytes.len() as u32).to_le_bytes());
        raw.extend_from_slice(path_bytes);
        raw.extend_from_slice(&(data.len() as u32).to_le_bytes());
        raw.extend_from_slice(data);
    }
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::best());
    enc.write_all(&raw)
        .map_err(|e| format!("Bundle compression failed: {e}"))?;
    enc.finish()
        .map_err(|e| format!("Bundle compression finish failed: {e}"))
}

fn read_u32(buf: &[u8], cursor: &mut usize) -> Result<u32, String> {
    let slice = buf
        .get(*cursor..*cursor + 4)
        .ok_or_else(|| "Truncated bundle header".to_string())?;
    *cursor += 4;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Inflates and extracts a raw-deflate `TTLB` bundle into `dest_dir`, calling `on_file(done, total)`
/// after each file.
pub fn extract_bundle(
    compressed: &[u8],
    dest_dir: &Path,
    mut on_file: impl FnMut(usize, usize),
) -> Result<usize, String> {
    let mut dec = DeflateDecoder::new(compressed);
    let mut raw = Vec::new();
    dec.read_to_end(&mut raw)
        .map_err(|e| format!("Failed decompressing installer payload: {e}"))?;

    if raw.len() < 8 || &raw[..4] != BUNDLE_MAGIC {
        return Err("Corrupt installer payload (invalid TTLB header)".into());
    }
    let mut cur = 4usize;
    let total = read_u32(&raw, &mut cur)? as usize;
    if total == 0 {
        return Err("Installer payload is empty (dev build without embedded app files)".into());
    }
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed creating {}: {e}", dest_dir.display()))?;

    for idx in 0..total {
        let path_len = read_u32(&raw, &mut cur)? as usize;
        let path_slice = raw
            .get(cur..cur + path_len)
            .ok_or_else(|| "Truncated bundle entry path".to_string())?;
        cur += path_len;
        let rel_str = std::str::from_utf8(path_slice)
            .map_err(|_| "Invalid UTF-8 path in installer payload".to_string())?;
        let rel_path = sanitize_rel_path(rel_str)?;

        let data_len = read_u32(&raw, &mut cur)? as usize;
        let data = raw
            .get(cur..cur + data_len)
            .ok_or_else(|| format!("Truncated payload bytes for {rel_str}"))?;
        cur += data_len;

        let dst = dest_dir.join(&rel_path);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
        }
        std::fs::write(&dst, data).map_err(|e| format!("Failed writing {}: {e}", dst.display()))?;
        on_file(idx + 1, total);
    }

    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_roundtrips_and_rejects_path_traversal() {
        assert!(sanitize_rel_path("../evil.exe").is_err());
        assert!(sanitize_rel_path("/abs/path").is_err());
        assert!(sanitize_rel_path("C:/abs/path").is_err());
        assert!(validate_install_dir("").is_err());
        assert!(validate_install_dir("relative/path").is_err());
        assert!(validate_install_dir(r"C:\").is_err());
        assert!(validate_install_dir(r"C:\Apps\TikTok LIVE Studio Lite").is_ok());

        let blob = pack_bundle(&[
            ("tiktok-studio-lite.exe", b"MZ_STUB"),
            ("bridge/app/bridge.js", b"console.log(1);"),
        ])
        .expect("pack bundle");

        let tmp = std::env::temp_dir().join(format!("ttl_bundle_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let mut last = (0, 0);
        let count = extract_bundle(&blob, &tmp, |d, t| last = (d, t)).expect("extract");
        assert_eq!(count, 2);
        assert_eq!(last, (2, 2));
        assert_eq!(
            std::fs::read(tmp.join("tiktok-studio-lite.exe")).unwrap(),
            b"MZ_STUB"
        );
        assert_eq!(
            std::fs::read(tmp.join("bridge").join("app").join("bridge.js")).unwrap(),
            b"console.log(1);"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
