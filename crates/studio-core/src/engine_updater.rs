use crate::bridge_client::{
    cleanup_stale_staged_runtime_processes, is_supported_runtime_version, parse_semver_tuple,
    staged_runtime_version, validate_runtime_version,
};
use flate2::read::DeflateDecoder;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

const SETTINGS_HOSTS: &[&str] = &[
    "https://webcast.tiktokv.com",
    "https://api16-normal-c-alisg.tiktokv.com",
];

const ALLOWED_DOWNLOAD_HOST_SUFFIXES: &[&str] = &[
    ".tiktok.com",
    ".tiktokv.com",
    ".tiktokcdn.com",
    ".bytelemon.com",
];

const NSIS_SIG: &[u8; 16] = b"\xef\xbe\xad\xdeNullsoftInst";

const EXCLUDED_TOP_LEVEL: &[&str] = &[
    "lynx.dll",
    "lynx_core.js",
    "app_shell_updater.exe",
    "dump_reporter.exe",
    "elevation_service.exe",
    "parfait_crash_handler.exe",
    "tt_crash_reporter.exe",
    "tt_crash_reporter_config.dat",
    "tiktok live studio uninstaller.exe",
    "tiktok live studio launcher.backup",
    "licenses.chromium.html",
    "open source notice",
    "md5.json",
    "graph.json",
    "startup.zip",
];

const EXCLUDED_TOP_EXT: &[&str] = &[".pdb", ".log", ".backup", ".zip", ".html", ".txt"];

const EXCLUDED_MEDIASDK_PLUGINS: &[&str] = &[
    "effect_universal_canvas_filter.dll",
    "effect_universal_visual_filter.dll",
    "browser_visual_source.dll",
    "graffiti_visual_source.dll",
];

/// Non-executable static assets omitted from TikTok's own `md5.json` in v1.41.2.
/// Every other extracted file MUST be present in `md5.json` and pass MD5 verification.
const MD5_ALLOWLIST_MISSING: &[&str] = &[
    "locales/en-us.pak",
    "resources/app/assets/icon.ico",
    "resources/app/static/sound/coins.wav",
    "resources/app/static/sound/ding.wav",
];

/// Upper bound on a single decompressed NSIS file (512 MiB) to guard against corrupt streams.
const MAX_NSIS_INFLATED_FILE_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Md5Manifest {
    files: HashMap<String, String>,
}

impl Md5Manifest {
    /// Parses TikTok's `md5.json` (`{"criticalFiles": [...], "files": {"rel\\path": "<32-hex>"}}`)
    /// into a normalized lowercase-slash lookup table.
    pub fn parse(raw_json: &[u8]) -> Result<Self, String> {
        let root: Value = serde_json::from_slice(raw_json)
            .map_err(|e| format!("Invalid md5.json in TikTok package: {e}"))?;
        let files_obj = root
            .get("files")
            .and_then(Value::as_object)
            .ok_or_else(|| "md5.json is missing required 'files' object".to_string())?;
        if files_obj.is_empty() {
            return Err("md5.json 'files' map is empty".into());
        }
        let mut files = HashMap::with_capacity(files_obj.len());
        for (raw_path, val) in files_obj {
            let Some(raw_hash) = val.as_str() else {
                return Err(format!(
                    "md5.json entry '{raw_path}' has non-string hash value"
                ));
            };
            let hash = raw_hash.trim().to_ascii_lowercase();
            if hash.len() != 32 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!(
                    "md5.json entry '{raw_path}' has invalid MD5 digest '{raw_hash}'"
                ));
            }
            let norm = normalize_manifest_rel_path(raw_path);
            files.insert(norm, hash);
        }
        Ok(Self { files })
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Verifies `bytes` against `md5.json` (fail-closed).
    /// Only the 2 explicitly allowlisted non-executable static assets may be absent from `md5.json`.
    pub fn verify_file_bytes(&self, rel_path: &str, bytes: &[u8]) -> Result<(), String> {
        let norm = normalize_manifest_rel_path(rel_path);
        let Some(expected) = self.files.get(&norm) else {
            if MD5_ALLOWLIST_MISSING.contains(&norm.as_str()) {
                return Ok(());
            }
            return Err(format!(
                "Integrity check failed: '{rel_path}' is missing from TikTok md5.json"
            ));
        };
        let digest = Md5::digest(bytes);
        let mut actual = String::with_capacity(32);
        for b in digest {
            use std::fmt::Write;
            let _ = write!(&mut actual, "{b:02x}");
        }
        if actual != *expected {
            return Err(format!(
                "Integrity check failed: MD5 mismatch for '{rel_path}' (expected {expected}, got {actual})"
            ));
        }
        Ok(())
    }
}

fn normalize_manifest_rel_path(rel_path: &str) -> String {
    rel_path
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_lowercase()
}

/// RAII guard that removes a temporary staging directory on any early error return,
/// ensuring fail-closed installs never leave partial files behind.
struct StagingDirGuard {
    path: PathBuf,
    committed: bool,
}

impl StagingDirGuard {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            committed: false,
        }
    }

    fn mark_committed(&mut self) {
        self.committed = true;
    }
}

impl Drop for StagingDirGuard {
    fn drop(&mut self) {
        if !self.committed && self.path.exists() {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineReleaseInfo {
    pub version: String,
    pub url: String,
    pub md5: String,
    pub pack_size_mb: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineUpdateCheck {
    pub installed_version: Option<String>,
    pub latest: EngineReleaseInfo,
    pub update_available: bool,
    pub supported: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineDownloadProgress {
    pub stage: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub files_done: usize,
    pub files_total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsisEngineFile {
    pub rel_path: String,
    pub db_offset: u64,
    pub comp_span: u64,
    pub temp_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsisManifest {
    pub db_abs_base: u64,
    pub files: Vec<NsisEngineFile>,
    pub total_download_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeBatch {
    pub abs_start: u64,
    pub abs_end_inclusive: u64,
    pub file_indices: Vec<usize>,
}

/// Validates that a URL is HTTPS, has a non-empty path, and belongs to an official TikTok / ByteDance release domain.
pub fn is_allowed_tiktok_release_url(url: &str) -> bool {
    let trimmed = url.trim();
    let Some(rest) = trimmed.strip_prefix("https://") else {
        return false;
    };
    let Some(slash_idx) = rest.find('/') else {
        return false;
    };
    let authority = &rest[..slash_idx];
    if authority.contains('?') || authority.contains('#') || authority.contains('@') {
        return false;
    }
    let path = &rest[slash_idx..];
    if path.len() <= 1 {
        return false;
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host.is_empty() {
        return false;
    }
    ALLOWED_DOWNLOAD_HOST_SUFFIXES
        .iter()
        .any(|suf| host.ends_with(suf) || host == suf[1..])
}

/// Parses TikTok's official `/service/settings/v3/` JSON response into an `EngineReleaseInfo`.
pub fn parse_tiktok_settings_release(raw_json: &str) -> Result<EngineReleaseInfo, String> {
    let root: Value =
        serde_json::from_str(raw_json).map_err(|e| format!("Invalid TikTok settings JSON: {e}"))?;
    let settings = root
        .get("data")
        .and_then(|d| d.get("settings"))
        .ok_or_else(|| "Missing data.settings in TikTok update response".to_string())?;

    for key in [
        "live_studio_upgrade_windows",
        "live_studio_downloader_windows",
    ] {
        let Some(entry) = settings.get(key) else {
            continue;
        };
        let enabled = entry.get("enable").and_then(Value::as_bool).unwrap_or(true);
        let version = entry
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let url = entry
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if enabled && parse_semver_tuple(&version).is_some() && is_allowed_tiktok_release_url(&url)
        {
            let md5 = entry
                .get("md5")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let pack_size_mb = entry.get("pack_size").and_then(Value::as_u64).unwrap_or(0);
            return Ok(EngineReleaseInfo {
                version,
                url,
                md5,
                pack_size_mb,
            });
        }
    }
    Err("No valid Windows TikTok LIVE Studio release found in server response".into())
}

/// Decides whether a relative path inside the TikTok LIVE Studio installer is needed for the
/// lean headless standalone engine (`Some(temp_only)` -> `true` for `main-bundle.js` which is
/// deleted immediately after extracting `mediasdk_proto.json`).
pub fn classify_engine_file(rel_slash: &str) -> Option<bool> {
    let clean = rel_slash.trim_start_matches('/');
    if clean.is_empty() || clean.contains("..") {
        return None;
    }
    let low = clean.to_ascii_lowercase();
    let (dir_low, base_low) = match low.rsplit_once('/') {
        Some((d, b)) => (d, b),
        None => ("", low.as_str()),
    };

    if dir_low.is_empty() {
        if EXCLUDED_TOP_LEVEL.contains(&base_low) || base_low.starts_with("license.") {
            return None;
        }
        if EXCLUDED_TOP_EXT.iter().any(|ext| base_low.ends_with(ext)) {
            return None;
        }
        return Some(false);
    }

    if low == "locales/en-us.pak"
        || low == "resources/app/assets/icon.ico"
        || low == "resources/app/static/sound/coins.wav"
        || low == "resources/app/static/sound/ding.wav"
    {
        return Some(false);
    }
    if low == "resources/app/electron/main-bundle.js" {
        return Some(true);
    }
    if low.starts_with("data/") {
        return Some(false);
    }
    if let Some(sub) = low.strip_prefix("resources/app/electron/sdk/lib/") {
        if !sub.contains('/') {
            return Some(false);
        }
        if sub.starts_with("ttlh_module/")
            || sub.starts_with("camera/")
            || sub.starts_with("mediasdk_v2/rtcsdk_res/")
        {
            return Some(false);
        }
        if let Some(v2_sub) = sub.strip_prefix("mediasdk_v2/") {
            if !v2_sub.contains('/') {
                return Some(false);
            }
            if let Some(plug_sub) = v2_sub.strip_prefix("plugins/")
                && !plug_sub.contains('/')
                && !EXCLUDED_MEDIASDK_PLUGINS.contains(&base_low)
            {
                return Some(false);
            }
        }
    }
    None
}

fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    let slice = buf.get(off..off + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u16_le(buf: &[u8], off: usize) -> Option<u16> {
    let slice = buf.get(off..off + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

/// Locates the NSIS `firstheader` inside the initial PE prefix and returns
/// `(hdr_abs_off, hdr_comp_len, hdr_is_compressed, db_abs_base, total_archive_len)`.
pub fn find_nsis_firstheader(prefix: &[u8]) -> Result<(u64, u64, bool, u64, u64), String> {
    let sig_pos = prefix
        .windows(NSIS_SIG.len())
        .position(|w| w == NSIS_SIG)
        .ok_or_else(|| "NSIS NullsoftInst signature not found in installer prefix".to_string())?;
    if sig_pos < 4 {
        return Err("NSIS header offset underflow".into());
    }
    let firstheader_off = sig_pos - 4;
    let total_len = read_u32_le(prefix, firstheader_off + 24)
        .ok_or_else(|| "Truncated NSIS firstheader".to_string())? as u64;
    let raw_hdr_len = read_u32_le(prefix, firstheader_off + 28)
        .ok_or_else(|| "Truncated NSIS header size prefix".to_string())?;
    let hdr_is_compressed = (raw_hdr_len & 0x8000_0000) != 0;
    let hdr_comp_len = (raw_hdr_len & 0x7FFF_FFFF) as u64;
    if !(64..=16 * 1024 * 1024).contains(&hdr_comp_len) {
        return Err(format!("Unexpected NSIS header size: {hdr_comp_len}"));
    }
    let hdr_abs_off = (firstheader_off + 32) as u64;
    let db_abs_base = hdr_abs_off + hdr_comp_len;
    Ok((
        hdr_abs_off,
        hdr_comp_len,
        hdr_is_compressed,
        db_abs_base,
        total_len,
    ))
}

fn decode_nsis_utf16_string(str_buf: &[u8], idx: u32) -> String {
    let mut p = (idx as usize).saturating_mul(2);
    let mut out = String::new();
    while let Some(ch) = read_u16_le(str_buf, p) {
        p += 2;
        if ch == 0 {
            break;
        }
        if (1..=4).contains(&ch) {
            if let Some(v) = read_u16_le(str_buf, p) {
                p += 2;
                out.push_str(&format!("<V{ch}:{v:x}>"));
            }
            continue;
        }
        if let Some(c) = char::from_u32(ch as u32) {
            out.push(c);
        }
    }
    out
}

/// Returns `true` for the optional TikTok iOS & Android Mobile Casting pack (~6.5 MB compressed):
/// wired USB drivers/libusb/OpenSSL (`sdk/lib/wired/*`) plus ByteLink/AirPlay/CastMate DLLs.
pub fn classify_mobile_casting_file(rel_slash: &str) -> bool {
    let clean = rel_slash.trim_start_matches('/');
    if clean.is_empty() || clean.contains("..") {
        return false;
    }
    let low = clean.to_ascii_lowercase();
    let Some(sub) = low.strip_prefix("resources/app/electron/sdk/lib/") else {
        return false;
    };
    if sub.starts_with("wired/") {
        return true;
    }
    matches!(
        sub,
        "acast.dll"
            | "castmate.dll"
            | "qcast.dll"
            | "mdnsresponderdll.dll"
            | "camera/castmateappvirtualcamera.dll"
            | "mediasdk_v2/plugins/bytelink_visual_source.dll"
    )
}

/// Returns `true` when the optional iOS & Android Mobile Casting pack is installed inside `.runtime`.
pub fn is_mobile_casting_installed(project_root: &Path) -> bool {
    let rt = project_root.join(".runtime");
    let sdk_lib = rt
        .join("resources")
        .join("app")
        .join("electron")
        .join("sdk")
        .join("lib");
    rt.join(".mobile_cast_installed").is_file()
        && sdk_lib.join("wired").join("libusb-1.0.dll").is_file()
        && sdk_lib.join("acast.dll").is_file()
        && sdk_lib
            .join("MediaSDK_V2")
            .join("plugins")
            .join("bytelink_visual_source.dll")
            .is_file()
}

/// Parses an inflated Unicode NSIS header into a filtered list of files and exact datablock spans.
pub fn parse_nsis_manifest_with_filter<F>(
    inflated_hdr: &[u8],
    db_abs_base: u64,
    total_archive_len: u64,
    hdr_comp_len: u64,
    mut classify: F,
) -> Result<NsisManifest, String>
where
    F: FnMut(&str) -> Option<bool>,
{
    if inflated_hdr.len() < 68 {
        return Err("Inflated NSIS header is too small".into());
    }
    let entries_off = read_u32_le(inflated_hdr, 4 + 2 * 8).unwrap_or(0) as usize;
    let entries_num = read_u32_le(inflated_hdr, 8 + 2 * 8).unwrap_or(0) as usize;
    let strings_off = read_u32_le(inflated_hdr, 4 + 3 * 8).unwrap_or(0) as usize;
    let lang_off = read_u32_le(inflated_hdr, 4 + 4 * 8)
        .map(|v| v as usize)
        .filter(|&v| v > strings_off && v <= inflated_hdr.len())
        .unwrap_or(inflated_hdr.len());

    if entries_off
        .checked_add(entries_num.saturating_mul(28))
        .is_none_or(|end| end > inflated_hdr.len())
    {
        return Err("NSIS entries block exceeds header bounds".into());
    }
    if strings_off >= lang_off {
        return Err("NSIS strings block is empty or invalid".into());
    }
    let str_buf = &inflated_hdr[strings_off..lang_off];

    // First pass: detect saved base-dir variable tag (e.g. `<V3:809f>`) used by SetOutPath sub-blocks
    let mut sub_var_counts: HashMap<String, usize> = HashMap::new();
    for i in 0..entries_num {
        let base = entries_off + i * 28;
        let op = read_u32_le(inflated_hdr, base).unwrap_or(0);
        let p0 = read_u32_le(inflated_hdr, base + 4).unwrap_or(0);
        let p1 = read_u32_le(inflated_hdr, base + 8).unwrap_or(0);
        if op == 11 && p1 == 1 {
            let s = decode_nsis_utf16_string(str_buf, p0);
            if s.starts_with("<V3:")
                && let Some(end) = s.find('>')
            {
                let token = &s[..=end];
                if s[end + 1..].contains("\\sdk\\lib") {
                    *sub_var_counts.entry(token.to_string()).or_insert(0) += 1;
                }
            }
        }
    }
    let saved_base_var = sub_var_counts
        .into_iter()
        .max_by_key(|(_, c)| *c)
        .map(|(k, _)| k);

    // Second pass: walk EW_CREATEDIR (11) and EW_EXTRACTFILE (20) to reconstruct all extracted files
    let mut base_dir = String::new();
    let mut cur_dir = String::new();
    let mut raw_files: Vec<(String, String, u64)> = Vec::new();
    let mut unique_offsets = BTreeSet::new();

    for i in 0..entries_num {
        let base = entries_off + i * 28;
        let op = read_u32_le(inflated_hdr, base).unwrap_or(0);
        let p0 = read_u32_le(inflated_hdr, base + 4).unwrap_or(0);
        let p1 = read_u32_le(inflated_hdr, base + 8).unwrap_or(0);
        let p2 = read_u32_le(inflated_hdr, base + 12).unwrap_or(0) as u64;
        if op == 11 && p1 == 1 {
            let raw = decode_nsis_utf16_string(str_buf, p0);
            if let Some(ref var_tok) = saved_base_var
                && let Some(rest) = raw.strip_prefix(var_tok.as_str())
            {
                cur_dir = format!("{base_dir}{rest}");
            } else {
                base_dir = raw.clone();
                cur_dir = raw;
            }
        } else if op == 20 {
            let name = decode_nsis_utf16_string(str_buf, p1);
            if !name.is_empty() && !name.contains("<V") {
                unique_offsets.insert(p2);
                raw_files.push((cur_dir.clone(), name, p2));
            }
        }
    }

    let root_prefix = raw_files
        .iter()
        .find(|(_, name, _)| name.eq_ignore_ascii_case("TikTok LIVE Studio.exe"))
        .map(|(dir, _, _)| dir.clone())
        .ok_or_else(|| "TikTok LIVE Studio.exe entry not found in NSIS manifest".to_string())?;

    let sorted_offs: Vec<u64> = unique_offsets.into_iter().collect();
    let total_db_len = total_archive_len.saturating_sub(28 + 4 + hdr_comp_len);
    let mut span_by_off: HashMap<u64, u64> = HashMap::with_capacity(sorted_offs.len());
    for (idx, &off) in sorted_offs.iter().enumerate() {
        let next = sorted_offs.get(idx + 1).copied().unwrap_or(total_db_len);
        if next > off {
            span_by_off.insert(off, next - off);
        }
    }

    let mut files = Vec::new();
    let mut seen_paths = HashMap::<String, usize>::new();
    for (dir, name, db_offset) in raw_files {
        let Some(after_root) = dir.strip_prefix(root_prefix.as_str()) else {
            continue;
        };
        let rel_dir = after_root.trim_start_matches(['\\', '/']);
        let rel_path = if rel_dir.is_empty() {
            name
        } else {
            format!("{rel_dir}/{name}").replace('\\', "/")
        };
        let Some(temp_only) = classify(&rel_path) else {
            continue;
        };
        let Some(&comp_span) = span_by_off.get(&db_offset) else {
            continue;
        };
        if comp_span < 4 {
            continue;
        }
        let key = rel_path.to_ascii_lowercase();
        if let Some(&prev_idx) = seen_paths.get(&key) {
            files[prev_idx] = NsisEngineFile {
                rel_path,
                db_offset,
                comp_span,
                temp_only,
            };
        } else {
            seen_paths.insert(key, files.len());
            files.push(NsisEngineFile {
                rel_path,
                db_offset,
                comp_span,
                temp_only,
            });
        }
    }

    files.sort_by_key(|f| f.db_offset);
    let total_download_bytes: u64 = files.iter().map(|f| f.comp_span).sum();
    if files.is_empty() {
        return Err("Filtered NSIS manifest contained zero engine files".into());
    }

    Ok(NsisManifest {
        db_abs_base,
        files,
        total_download_bytes,
    })
}

/// Parses an inflated Unicode NSIS header into the filtered list of core engine files and exact
/// datablock byte spans.
pub fn parse_nsis_engine_manifest(
    inflated_hdr: &[u8],
    db_abs_base: u64,
    total_archive_len: u64,
    hdr_comp_len: u64,
) -> Result<NsisManifest, String> {
    parse_nsis_manifest_with_filter(
        inflated_hdr,
        db_abs_base,
        total_archive_len,
        hdr_comp_len,
        classify_engine_file,
    )
}

/// Coalesces nearby wanted NSIS files into bounded HTTP Range batches so we avoid hundreds of tiny
/// round-trips while still skipping hundreds of megabytes of unused TikTok UI/AI/AR bloat.
pub fn coalesce_range_batches(
    manifest: &NsisManifest,
    max_gap_bytes: u64,
    max_batch_bytes: u64,
) -> Vec<RangeBatch> {
    let mut batches: Vec<RangeBatch> = Vec::new();
    for (idx, file) in manifest.files.iter().enumerate() {
        let start = manifest.db_abs_base + file.db_offset;
        let end_inc = start + file.comp_span - 1;
        if let Some(last) = batches.last_mut() {
            let gap = start.saturating_sub(last.abs_end_inclusive + 1);
            let next_span = (end_inc.max(last.abs_end_inclusive) - last.abs_start) + 1;
            if gap <= max_gap_bytes && next_span <= max_batch_bytes {
                last.abs_end_inclusive = last.abs_end_inclusive.max(end_inc);
                last.file_indices.push(idx);
                continue;
            }
        }
        batches.push(RangeBatch {
            abs_start: start,
            abs_end_inclusive: end_inc,
            file_indices: vec![idx],
        });
    }
    batches
}

fn inflate_raw_deflate_bounded(bytes: &[u8], max_bytes: u64) -> Result<Vec<u8>, String> {
    let mut dec = DeflateDecoder::new(bytes).take(max_bytes.saturating_add(1));
    let mut out = Vec::new();
    dec.read_to_end(&mut out)
        .map_err(|e| format!("Raw deflate decompression failed: {e}"))?;
    if out.len() as u64 > max_bytes {
        return Err(format!(
            "Decompressed NSIS entry exceeded safety limit ({max_bytes} bytes)"
        ));
    }
    Ok(out)
}

fn inflate_raw_deflate(bytes: &[u8]) -> Result<Vec<u8>, String> {
    inflate_raw_deflate_bounded(bytes, MAX_NSIS_INFLATED_FILE_BYTES)
}

/// Extracts a single NSIS datablock entry and validates its size against NSIS block metadata:
/// - `4 + payload_len <= comp_span` (fits within the NSIS manifest span; gaps can exist when
///   non-`EW_EXTRACTFILE` datablock entries such as uninstaller/plugin blobs sit between files)
/// - uncompressed entries have `out.len() == payload_len`
/// - compressed entries inflate cleanly within `MAX_NSIS_INFLATED_FILE_BYTES`.
pub fn extract_and_verify_nsis_entry(
    chunk: &[u8],
    rel_off: usize,
    comp_span: u64,
    rel_path: &str,
) -> Result<Vec<u8>, String> {
    let raw_len = read_u32_le(chunk, rel_off)
        .ok_or_else(|| format!("Truncated NSIS entry header for {rel_path}"))?;
    let compressed = (raw_len & 0x8000_0000) != 0;
    let payload_len = (raw_len & 0x7FFF_FFFF) as u64;
    let declared_span = 4u64
        .checked_add(payload_len)
        .ok_or_else(|| format!("NSIS entry length overflow for {rel_path}"))?;
    if declared_span > comp_span {
        return Err(format!(
            "NSIS size check failed for '{rel_path}': block header declares {declared_span} bytes (4 + {payload_len}), exceeding manifest span of {comp_span} bytes"
        ));
    }
    let payload_end = rel_off
        .checked_add(4)
        .and_then(|s| s.checked_add(payload_len as usize))
        .ok_or_else(|| format!("NSIS slice offset overflow for {rel_path}"))?;
    let payload = chunk
        .get(rel_off + 4..payload_end)
        .ok_or_else(|| format!("Truncated NSIS payload for {rel_path}"))?;
    if compressed {
        inflate_raw_deflate_bounded(payload, MAX_NSIS_INFLATED_FILE_BYTES)
            .map_err(|e| format!("Failed decompressing {rel_path}: {e}"))
    } else {
        if payload.len() as u64 != payload_len {
            return Err(format!(
                "NSIS uncompressed size mismatch for '{rel_path}': expected {payload_len} bytes, got {}",
                payload.len()
            ));
        }
        Ok(payload.to_vec())
    }
}

/// Fetches and parses `md5.json` from the NSIS archive over HTTP Range before any engine files
/// are staged. `md5.json` is kept only in memory and never written to the staged runtime.
fn fetch_nsis_md5_manifest(
    release_url: &str,
    inflated_hdr: &[u8],
    db_abs_base: u64,
    total_archive_len: u64,
    hdr_comp_len: u64,
    cancel: &AtomicBool,
) -> Result<Md5Manifest, String> {
    let md5_only = parse_nsis_manifest_with_filter(
        inflated_hdr,
        db_abs_base,
        total_archive_len,
        hdr_comp_len,
        |p| p.eq_ignore_ascii_case("md5.json").then_some(true),
    )
    .map_err(|e| format!("Integrity check failed: md5.json not found in TikTok package ({e})"))?;

    let md5_file = md5_only
        .files
        .first()
        .ok_or_else(|| "Integrity check failed: md5.json entry missing in manifest".to_string())?;
    let start = md5_only.db_abs_base + md5_file.db_offset;
    let end_inc = start + md5_file.comp_span - 1;
    let (status, chunk) =
        winhttp_client::https_get_bytes(release_url, Some((start, end_inc)), Some(cancel), |_| {})?;
    if status != 206 && status != 200 {
        return Err(format!(
            "Integrity check failed: unable to download md5.json (HTTP {status})"
        ));
    }
    let raw_json =
        extract_and_verify_nsis_entry(&chunk, 0, md5_file.comp_span, &md5_file.rel_path)?;
    Md5Manifest::parse(&raw_json)
}

#[cfg(target_os = "windows")]
mod winhttp_client {
    use crate::win32_util::wide_null_str;
    use std::ffi::c_void;

    type HInternet = *mut c_void;
    type Bool = i32;
    type Dword = u32;

    const WINHTTP_ACCESS_TYPE_DEFAULT_PROXY: Dword = 0;
    const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: Dword = 4;
    const WINHTTP_FLAG_SECURE: Dword = 0x0080_0000;
    const WINHTTP_ADDREQ_FLAG_ADD: Dword = 0x2000_0000;
    const WINHTTP_ADDREQ_FLAG_REPLACE: Dword = 0x8000_0000;
    const WINHTTP_QUERY_STATUS_CODE: Dword = 19;
    const WINHTTP_QUERY_FLAG_NUMBER: Dword = 0x2000_0000;

    #[link(name = "winhttp")]
    unsafe extern "system" {
        fn WinHttpOpen(
            psz_agent_w: *const u16,
            dw_access_type: Dword,
            psz_proxy_w: *const u16,
            psz_proxy_bypass_w: *const u16,
            dw_flags: Dword,
        ) -> HInternet;
        fn WinHttpSetTimeouts(
            h_internet: HInternet,
            n_resolve_timeout: i32,
            n_connect_timeout: i32,
            n_send_timeout: i32,
            n_receive_timeout: i32,
        ) -> Bool;
        fn WinHttpConnect(
            h_session: HInternet,
            pswz_server_name: *const u16,
            n_server_port: u16,
            dw_reserved: Dword,
        ) -> HInternet;
        fn WinHttpOpenRequest(
            h_connect: HInternet,
            pwsz_verb: *const u16,
            pwsz_object_name: *const u16,
            pwsz_version: *const u16,
            pwsz_referrer: *const u16,
            ppwsz_accept_types: *const *const u16,
            dw_flags: Dword,
        ) -> HInternet;
        fn WinHttpAddRequestHeaders(
            h_request: HInternet,
            lpsz_headers: *const u16,
            dw_headers_length: Dword,
            dw_modifiers: Dword,
        ) -> Bool;
        fn WinHttpSendRequest(
            h_request: HInternet,
            lpsz_headers: *const u16,
            dw_headers_length: Dword,
            lp_optional: *const c_void,
            dw_optional_length: Dword,
            dw_total_length: Dword,
            dw_context: usize,
        ) -> Bool;
        fn WinHttpReceiveResponse(h_request: HInternet, lp_reserved: *mut c_void) -> Bool;
        fn WinHttpQueryHeaders(
            h_request: HInternet,
            dw_info_level: Dword,
            pwsz_name: *const u16,
            lp_buffer: *mut c_void,
            lpdw_buffer_length: *mut Dword,
            lpdw_index: *mut Dword,
        ) -> Bool;
        fn WinHttpQueryDataAvailable(
            h_request: HInternet,
            lpdw_number_of_bytes: *mut Dword,
        ) -> Bool;
        fn WinHttpReadData(
            h_request: HInternet,
            lp_buffer: *mut c_void,
            dw_number_of_bytes_to_read: Dword,
            lpdw_number_of_bytes_read: *mut Dword,
        ) -> Bool;
        fn WinHttpCloseHandle(h_internet: HInternet) -> Bool;
    }

    struct OwnedHandle(HInternet);
    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is a valid non-null WinHTTP handle (`WinHttpOpen`,
                // `WinHttpConnect`, or `WinHttpOpenRequest`) exclusively owned by `OwnedHandle`
                // and closed exactly once on drop in reverse acquisition order.
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn parse_https_url(url: &str) -> Result<(String, u16, String), String> {
        let rest = url
            .trim()
            .strip_prefix("https://")
            .ok_or_else(|| format!("Only HTTPS URLs are supported: {url}"))?;
        let (host_port, path) = match rest.find('/') {
            Some(pos) => (&rest[..pos], &rest[pos..]),
            None => (rest, "/"),
        };
        let (host, port) = match host_port.rsplit_once(':') {
            Some((h, p)) => (
                h.to_string(),
                p.parse::<u16>()
                    .map_err(|_| format!("Invalid port in URL: {url}"))?,
            ),
            None => (host_port.to_string(), 443),
        };
        if host.is_empty() {
            return Err(format!("Empty host in URL: {url}"));
        }
        Ok((host, port, path.to_string()))
    }

    pub fn https_get_bytes(
        url: &str,
        range: Option<(u64, u64)>,
        cancel: Option<&std::sync::atomic::AtomicBool>,
        mut on_chunk: impl FnMut(usize),
    ) -> Result<(u32, Vec<u8>), String> {
        let (host, port, path) = parse_https_url(url)?;
        let ua = wide_null_str("TikTok LIVE Studio/1.41.2");
        // SAFETY: `ua` is a valid NUL-terminated UTF-16 string; null proxy strings are permitted
        // by `WinHttpOpen` for `AUTOMATIC_PROXY`/`DEFAULT_PROXY`; returned handle is checked for
        // null before `WinHttpSetTimeouts` and wrapped in `OwnedHandle`.
        let session = unsafe {
            let mut h = WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            );
            if h.is_null() {
                h = WinHttpOpen(
                    ua.as_ptr(),
                    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                    std::ptr::null(),
                    std::ptr::null(),
                    0,
                );
            }
            if h.is_null() {
                return Err("WinHttpOpen failed".into());
            }
            let _ = WinHttpSetTimeouts(h, 15_000, 15_000, 20_000, 60_000);
            OwnedHandle(h)
        };

        let host_w = wide_null_str(&host);
        // SAFETY: `session.0` is a live WinHTTP session handle and `host_w` is NUL-terminated
        // UTF-16; returned connection handle is checked for null and owned by `OwnedHandle`.
        let conn = unsafe {
            let h = WinHttpConnect(session.0, host_w.as_ptr(), port, 0);
            if h.is_null() {
                return Err(format!("WinHttpConnect failed for {host}:{port}"));
            }
            OwnedHandle(h)
        };

        let verb_w = wide_null_str("GET");
        let path_w = wide_null_str(&path);
        // SAFETY: `conn.0` is a live WinHTTP connection handle (outliving `req` due to drop order),
        // `verb_w` and `path_w` are NUL-terminated UTF-16, and optional version/referrer/accept
        // pointers are null as allowed by `WinHttpOpenRequest`.
        let req = unsafe {
            let h = WinHttpOpenRequest(
                conn.0,
                verb_w.as_ptr(),
                path_w.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            );
            if h.is_null() {
                return Err(format!("WinHttpOpenRequest failed for {path}"));
            }
            OwnedHandle(h)
        };

        if let Some((start, end_inc)) = range {
            let hdr = wide_null_str(&format!("Range: bytes={start}-{end_inc}\r\n"));
            // SAFETY: `req.0` is a valid open request handle, `hdr` is NUL-terminated UTF-16, and
            // `u32::MAX` tells `WinHttpAddRequestHeaders` to measure length to the NUL terminator.
            unsafe {
                let _ = WinHttpAddRequestHeaders(
                    req.0,
                    hdr.as_ptr(),
                    u32::MAX,
                    WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
                );
            }
        }

        // SAFETY: `req.0` is a valid open request handle; null/zero optional body pointers are
        // valid for GET requests with no request body.
        unsafe {
            if WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) == 0 {
                return Err(format!("WinHttpSendRequest failed for {host}"));
            }
            if WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0 {
                return Err(format!("WinHttpReceiveResponse failed for {host}"));
            }
        }

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        // SAFETY: `WINHTTP_QUERY_FLAG_NUMBER` writes a 4-byte `DWORD` into `status`, and
        // `status_len` matches `size_of::<u32>()`.
        unsafe {
            let _ = WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                (&mut status as *mut u32).cast::<c_void>(),
                &mut status_len,
                std::ptr::null_mut(),
            );
        }

        let expected = range
            .map(|(s, e)| (e.saturating_sub(s) + 1).min(32 * 1024 * 1024) as usize)
            .unwrap_or(4096);
        let mut body = Vec::with_capacity(expected);
        let mut scratch = vec![0u8; 64 * 1024];

        loop {
            if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::SeqCst)) {
                return Err("Download cancelled".into());
            }
            let mut avail: u32 = 0;
            // SAFETY: `req.0` has received response headers and `&mut avail` is a valid `u32` out-param.
            if unsafe { WinHttpQueryDataAvailable(req.0, &mut avail) } == 0 {
                return Err("WinHttpQueryDataAvailable failed".into());
            }
            if avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(scratch.len()) as u32;
            let mut read_now: u32 = 0;
            // SAFETY: `to_read <= scratch.len()` guarantees `scratch` has sufficient writable
            // capacity for `WinHttpReadData`, and `&mut read_now` is a valid `u32` out-param.
            if unsafe {
                WinHttpReadData(
                    req.0,
                    scratch.as_mut_ptr().cast::<c_void>(),
                    to_read,
                    &mut read_now,
                )
            } == 0
            {
                return Err("WinHttpReadData failed".into());
            }
            if read_now == 0 {
                break;
            }
            body.extend_from_slice(&scratch[..read_now as usize]);
            on_chunk(read_now as usize);
        }

        Ok((status, body))
    }
}

#[cfg(not(target_os = "windows"))]
mod winhttp_client {
    pub fn https_get_bytes(
        _url: &str,
        _range: Option<(u64, u64)>,
        _cancel: Option<&std::sync::atomic::AtomicBool>,
        _on_chunk: impl FnMut(usize),
    ) -> Result<(u32, Vec<u8>), String> {
        Err("WinHTTP engine updater is only supported on Windows".into())
    }
}

/// Checks TikTok's official public release settings API for the latest Windows engine version.
pub fn check_latest_tiktok_engine(project_root: &Path) -> Result<EngineUpdateCheck, String> {
    let installed_version = staged_runtime_version(project_root);
    let query_ver = installed_version.as_deref().unwrap_or("1.40.0");
    let mut last_err = String::new();

    for host in SETTINGS_HOSTS {
        let url = format!(
            "{host}/service/settings/v3/?caller_name=live_studio_upgrade_windows&aid=8311&device_platform=win&version_code={query_ver}"
        );
        match winhttp_client::https_get_bytes(&url, None, None, |_| {}) {
            Ok((200, bytes)) => {
                let text = String::from_utf8_lossy(&bytes);
                match parse_tiktok_settings_release(&text) {
                    Ok(latest) => {
                        let supported = is_supported_runtime_version(&latest.version);
                        let newer = match (
                            installed_version.as_deref().and_then(parse_semver_tuple),
                            parse_semver_tuple(&latest.version),
                        ) {
                            (Some(cur), Some(new_v)) => new_v > cur,
                            (None, Some(_)) => true,
                            _ => false,
                        };
                        // Never mark an unsupported TikTok version as an available auto-update
                        let update_available = supported && newer;
                        return Ok(EngineUpdateCheck {
                            installed_version,
                            latest,
                            update_available,
                            supported,
                        });
                    }
                    Err(e) => last_err = e,
                }
            }
            Ok((status, _)) => last_err = format!("HTTP {status} from {host}"),
            Err(e) => last_err = e,
        }
    }

    Err(format!("Failed to check TikTok engine updates: {last_err}"))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("Failed creating {}: {e}", dst.display()))?;
    let entries =
        std::fs::read_dir(src).map_err(|e| format!("Failed reading {}: {e}", src.display()))?;
    for entry in entries.flatten() {
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            std::fs::copy(&src_path, &dst_path).map_err(|e| {
                format!(
                    "Failed copying {} -> {}: {e}",
                    src_path.display(),
                    dst_path.display()
                )
            })?;
        }
    }
    Ok(())
}

/// Creates or refreshes both the Windows Start Menu shortcut (so pressing the Windows key and
/// searching "TikTok LIVE Studio Lite" finds the app with its official icon) and the local
/// shortcut in `project_root`. Uses a stamp file so subsequent launches take <0.1 ms with zero
/// PowerShell spawn unless the exe moved or the Start Menu shortcut was deleted.
pub fn ensure_windows_start_menu_shortcut(project_root: &Path) {
    #[cfg(target_os = "windows")]
    {
        let target_exe = std::env::current_exe()
            .ok()
            .filter(|p| {
                p.is_file()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.eq_ignore_ascii_case("tiktok-studio-lite.exe"))
            })
            .unwrap_or_else(|| {
                let root_exe = project_root.join("tiktok-studio-lite.exe");
                if root_exe.is_file() {
                    root_exe
                } else {
                    project_root
                        .join("target")
                        .join("release")
                        .join("tiktok-studio-lite.exe")
                }
            });
        if !target_exe.is_file() {
            return;
        }
        let icon = project_root
            .join(".runtime")
            .join("resources")
            .join("app")
            .join("assets")
            .join("icon.ico");
        let local_lnk = project_root.join("TikTok LIVE Studio Lite.lnk");
        let start_menu_lnk = std::env::var_os("APPDATA").map(|appdata| {
            PathBuf::from(appdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("TikTok LIVE Studio Lite.lnk")
        });

        let stamp_path = project_root.join(".runtime").join(".shortcut_stamp");
        let expected_stamp = format!(
            "{}|{}|{}|{}",
            target_exe.display(),
            icon.is_file(),
            local_lnk.display(),
            start_menu_lnk
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        );
        let start_menu_ok = start_menu_lnk.as_ref().is_none_or(|p| p.is_file());
        if start_menu_ok
            && local_lnk.is_file()
            && std::fs::read_to_string(&stamp_path)
                .map(|s| s.trim() == expected_stamp)
                .unwrap_or(false)
        {
            return;
        }

        let esc = |p: &Path| p.to_string_lossy().replace('\'', "''");
        let mut ps = format!(
            "$Wsh = New-Object -ComObject WScript.Shell; \
             $make = {{ param($p) \
               $d = Split-Path -Parent $p; \
               if ($d -and -not (Test-Path $d)) {{ New-Item -ItemType Directory -Force -Path $d | Out-Null }}; \
               $L = $Wsh.CreateShortcut($p); \
               $L.TargetPath = '{}'; \
               $L.WorkingDirectory = '{}'; \
               $L.Description = 'TikTok LIVE Studio Lite'; \
               if (Test-Path '{}') {{ $L.IconLocation = '{},0' }}; \
               $L.Save() \
             }}; \
             & $make '{}'",
            esc(&target_exe),
            esc(project_root),
            esc(&icon),
            esc(&icon),
            esc(&local_lnk),
        );
        if let Some(sm) = &start_menu_lnk {
            ps.push_str(&format!("; & $make '{}'", esc(sm)));
        }
        let mut cmd = Command::new("powershell");
        crate::hide_console_window(&mut cmd);
        if let Ok(st) = cmd
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            && st.success()
        {
            let _ = std::fs::write(&stamp_path, expected_stamp);
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = project_root;
}

/// Downloads ONLY the lean core engine files (~279 MB vs 823 MB installer) straight from TikTok's
/// official CDN using HTTP Range on the non-solid NSIS archive, inflates them into a staged
/// `.runtime_staging` directory, extracts `mediasdk_proto.json`, removes `main-bundle.js`, and
/// atomically swaps `.runtime` so the app runs 100% standalone with zero bloat.
pub fn install_or_update_engine_from_cdn(
    project_root: &Path,
    release: &EngineReleaseInfo,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(EngineDownloadProgress),
) -> Result<String, String> {
    if !is_allowed_tiktok_release_url(&release.url) {
        return Err(format!("Refused non-TikTok release URL: {}", release.url));
    }
    validate_runtime_version(Some(&release.version))?;

    on_progress(EngineDownloadProgress {
        stage: format!("Reading TikTok LIVE v{} manifest...", release.version),
        downloaded_bytes: 0,
        total_bytes: 0,
        files_done: 0,
        files_total: 0,
    });

    // 1. Fetch initial 256 KB prefix to locate NSIS firstheader
    let (st_pre, prefix) =
        winhttp_client::https_get_bytes(&release.url, Some((0, 262_143)), Some(cancel), |_| {})?;
    if st_pre != 206 && st_pre != 200 {
        return Err(format!("TikTok CDN prefix probe failed (HTTP {st_pre})"));
    }
    let (hdr_abs_off, hdr_comp_len, hdr_compressed, db_abs_base, total_archive_len) =
        find_nsis_firstheader(&prefix)?;

    // 2. Fetch ONLY the ~104 KB NSIS header and parse the full engine file table
    let (st_hdr, raw_hdr) = winhttp_client::https_get_bytes(
        &release.url,
        Some((hdr_abs_off, hdr_abs_off + hdr_comp_len - 1)),
        Some(cancel),
        |_| {},
    )?;
    if st_hdr != 206 && st_hdr != 200 {
        return Err(format!("TikTok CDN header fetch failed (HTTP {st_hdr})"));
    }
    let inflated_hdr = if hdr_compressed {
        inflate_raw_deflate(&raw_hdr)?
    } else {
        raw_hdr
    };
    let manifest =
        parse_nsis_engine_manifest(&inflated_hdr, db_abs_base, total_archive_len, hdr_comp_len)?;

    on_progress(EngineDownloadProgress {
        stage: format!(
            "Fetching TikTok LIVE v{} integrity manifest...",
            release.version
        ),
        downloaded_bytes: 0,
        total_bytes: 0,
        files_done: 0,
        files_total: manifest.files.len(),
    });
    let md5_manifest = fetch_nsis_md5_manifest(
        &release.url,
        &inflated_hdr,
        db_abs_base,
        total_archive_len,
        hdr_comp_len,
        cancel,
    )?;

    let batches = coalesce_range_batches(&manifest, 192 * 1024, 12 * 1024 * 1024);
    let total_batch_bytes: u64 = batches
        .iter()
        .map(|b| (b.abs_end_inclusive - b.abs_start) + 1)
        .sum();
    let files_total = manifest.files.len();

    let staging_dir = project_root.join(".runtime_staging");
    if staging_dir.exists() {
        let _ = std::fs::remove_dir_all(&staging_dir);
    }
    std::fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Failed creating .runtime_staging: {e}"))?;
    let mut staging_guard = StagingDirGuard::new(staging_dir.clone());

    let mut downloaded_bytes: u64 = 0;
    let mut files_done: usize = 0;
    let mut temp_main_bundle: Option<PathBuf> = None;

    // 3. Stream coalesced HTTP Range batches and inflate only wanted core engine files
    for batch in &batches {
        if cancel.load(Ordering::SeqCst) {
            return Err("Engine download cancelled".into());
        }
        let batch_stage = format!(
            "Downloading TikTok engine v{} ({:.1} / {:.1} MB)...",
            release.version,
            downloaded_bytes as f64 / (1024.0 * 1024.0),
            total_batch_bytes as f64 / (1024.0 * 1024.0)
        );
        let mut batch_progress_accum: u64 = 0;
        let (status, chunk) = winhttp_client::https_get_bytes(
            &release.url,
            Some((batch.abs_start, batch.abs_end_inclusive)),
            Some(cancel),
            |n| {
                downloaded_bytes += n as u64;
                batch_progress_accum += n as u64;
                if batch_progress_accum >= 256 * 1024 {
                    batch_progress_accum = 0;
                    on_progress(EngineDownloadProgress {
                        stage: format!(
                            "Downloading TikTok engine v{} ({:.1} / {:.1} MB)...",
                            release.version,
                            downloaded_bytes as f64 / (1024.0 * 1024.0),
                            total_batch_bytes as f64 / (1024.0 * 1024.0)
                        ),
                        downloaded_bytes,
                        total_bytes: total_batch_bytes,
                        files_done,
                        files_total,
                    });
                }
            },
        )?;
        if status != 206 && status != 200 {
            return Err(format!("TikTok CDN range download failed (HTTP {status})"));
        }

        for &fidx in &batch.file_indices {
            let f = &manifest.files[fidx];
            let entry_abs = manifest.db_abs_base + f.db_offset;
            let rel_off = (entry_abs - batch.abs_start) as usize;
            let file_bytes =
                extract_and_verify_nsis_entry(&chunk, rel_off, f.comp_span, &f.rel_path)?;
            // MD5 against the in-archive `md5.json` catches transport/decompression corruption,
            // NOT publisher forgery (an attacker controlling the archive can regenerate `md5.json`).
            // Cryptographic authenticity of all staged `.exe`/`.dll` binaries is enforced via
            // Windows Authenticode right after extraction, BEFORE any binary is executed or committed.
            md5_manifest.verify_file_bytes(&f.rel_path, &file_bytes)?;

            let dst = if f.temp_only {
                let tmp = staging_dir.join("_tmp_main_bundle.js");
                temp_main_bundle = Some(tmp.clone());
                tmp
            } else {
                staging_dir.join(f.rel_path.replace('/', std::path::MAIN_SEPARATOR_STR))
            };
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
            }
            std::fs::write(&dst, &file_bytes)
                .map_err(|e| format!("Failed writing {}: {e}", dst.display()))?;
            files_done += 1;
        }

        on_progress(EngineDownloadProgress {
            stage: batch_stage,
            downloaded_bytes,
            total_bytes: total_batch_bytes,
            files_done,
            files_total,
        });
    }

    // 3b. Verify Windows Authenticode signatures fail-closed on EVERY staged `.exe` and `.dll`
    // BEFORE running `TikTok LIVE Studio.exe` to extract the protobuf schema or committing into
    // `.runtime`. On any failure, `staging_guard` deletes `.runtime_staging` automatically and
    // leaves the existing valid `.runtime` untouched.
    on_progress(EngineDownloadProgress {
        stage: "Verifying digital signatures (Authenticode)...".into(),
        downloaded_bytes: total_batch_bytes,
        total_bytes: total_batch_bytes,
        files_done,
        files_total,
    });
    crate::authenticode::verify_staged_directory_authenticode(&staging_dir, true)?;

    // 4. Populate headless bridge app & extract MediaSDK protobuf schema from temp main-bundle.js
    on_progress(EngineDownloadProgress {
        stage: "Extracting MediaSDK protocol schema...".into(),
        downloaded_bytes: total_batch_bytes,
        total_bytes: total_batch_bytes,
        files_done,
        files_total,
    });

    let app_dst = staging_dir.join("resources").join("app");
    let proto_dst_dir = app_dst.join("proto");
    std::fs::create_dir_all(&proto_dst_dir)
        .map_err(|e| format!("Failed creating app/proto dir: {e}"))?;

    let runtime_pkg = serde_json::to_string_pretty(&json!({
        "name": "TikTok LIVE Studio",
        "version": release.version,
        "private": true,
        "main": "bridge.js"
    }))
    .unwrap_or_default();
    std::fs::write(app_dst.join("package.json"), runtime_pkg)
        .map_err(|e| format!("Failed writing runtime package.json: {e}"))?;

    for fname in ["bridge.js", "protocol_core.js", "browser_source_preload.js"] {
        let src = project_root.join("bridge").join("app").join(fname);
        if !src.is_file() {
            let _ = std::fs::remove_dir_all(&staging_dir);
            return Err(format!("Missing bridge script: {}", src.display()));
        }
        std::fs::copy(&src, app_dst.join(fname))
            .map_err(|e| format!("Failed copying {fname}: {e}"))?;
    }
    let rpc_src = project_root.join("bridge").join("app").join("rpc");
    if rpc_src.is_dir() {
        copy_dir_recursive(&rpc_src, &app_dst.join("rpc"))?;
    }
    let node_modules_src = project_root.join("bridge").join("app").join("node_modules");
    if node_modules_src.is_dir() {
        copy_dir_recursive(&node_modules_src, &app_dst.join("node_modules"))?;
    }

    let proto_cache_dir = project_root.join("bridge").join("proto");
    let _ = std::fs::create_dir_all(&proto_cache_dir);
    let proto_cache_file = proto_cache_dir.join("mediasdk_proto.json");
    let proto_runtime_file = proto_dst_dir.join("mediasdk_proto.json");

    if let Some(mb_path) = temp_main_bundle {
        let extractor = project_root
            .join("scripts")
            .join("extract_mediasdk_proto.js");
        let staged_exe = staging_dir.join("TikTok LIVE Studio.exe");
        let mut cmd = Command::new(&staged_exe);
        crate::hide_console_window(&mut cmd);
        let cur_path = std::env::var("PATH").unwrap_or_default();
        let output = cmd
            .args([
                extractor.to_string_lossy().as_ref(),
                mb_path.to_string_lossy().as_ref(),
                proto_runtime_file.to_string_lossy().as_ref(),
            ])
            .env("ELECTRON_RUN_AS_NODE", "1")
            .env("__COMPAT_LAYER", "RunAsInvoker")
            .env("PATH", format!("{};{cur_path}", staging_dir.display()))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("Failed running schema extractor: {e}"))?;
        // Remove temporary main-bundle.js immediately so zero OG bundle bloat remains on disk
        let _ = std::fs::remove_file(&mb_path);
        if !output.status.success() || !proto_runtime_file.is_file() {
            let _ = std::fs::remove_dir_all(&staging_dir);
            let stderr_snip = String::from_utf8_lossy(&output.stderr)
                .trim()
                .chars()
                .take(180)
                .collect::<String>();
            let code_desc = output
                .status
                .code()
                .map(|c| format!("0x{:08X}", c as u32))
                .unwrap_or_else(|| "unknown".into());
            let detail = if stderr_snip.is_empty() {
                format!("exit={code_desc}")
            } else {
                format!("exit={code_desc}: {stderr_snip}")
            };
            return Err(format!(
                "Failed extracting MediaSDK protobuf schema ({detail})"
            ));
        }
        let _ = std::fs::copy(&proto_runtime_file, &proto_cache_file);
    } else if proto_cache_file.is_file() {
        let _ = std::fs::copy(&proto_cache_file, &proto_runtime_file);
    } else {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err("main-bundle.js was missing from manifest and no cached schema exists".into());
    }

    let marker = serde_json::to_string_pretty(&json!({
        "sourceDir": format!("cdn:{}", release.url),
        "version": release.version,
        "md5": release.md5,
        "standalone": true
    }))
    .unwrap_or_default();
    std::fs::write(staging_dir.join(".staged_source.json"), marker)
        .map_err(|e| format!("Failed writing .staged_source.json: {e}"))?;

    // 5. Atomically swap `.runtime_staging` into `.runtime`
    on_progress(EngineDownloadProgress {
        stage: "Finalizing standalone engine...".into(),
        downloaded_bytes: total_batch_bytes,
        total_bytes: total_batch_bytes,
        files_done,
        files_total,
    });

    cleanup_stale_staged_runtime_processes(project_root);
    let runtime_dir = project_root.join(".runtime");
    let old_dir = project_root.join(".runtime_old");
    if old_dir.exists() {
        let _ = std::fs::remove_dir_all(&old_dir);
    }
    if runtime_dir.exists() {
        std::fs::rename(&runtime_dir, &old_dir)
            .map_err(|e| format!("Close running engine before updating (.runtime locked): {e}"))?;
    }
    if let Err(e) = std::fs::rename(&staging_dir, &runtime_dir) {
        if old_dir.exists() {
            let _ = std::fs::rename(&old_dir, &runtime_dir);
        }
        return Err(format!("Failed activating new .runtime: {e}"));
    }
    staging_guard.mark_committed();
    if old_dir.exists() {
        let _ = std::fs::remove_dir_all(&old_dir);
    }
    ensure_windows_start_menu_shortcut(project_root);

    Ok(release.version.clone())
}

/// Downloads ONLY the optional iOS & Android Mobile Casting pack (~6.5 MB compressed) from
/// TikTok's official CDN directly into `.runtime` using HTTP Range, without touching the rest of
/// the base engine.
pub fn install_mobile_casting_from_cdn(
    project_root: &Path,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(EngineDownloadProgress),
) -> Result<usize, String> {
    let runtime_dir = project_root.join(".runtime");
    if !runtime_dir.is_dir() {
        return Err("Install core TikTok LIVE engine first before adding Mobile Casting.".into());
    }

    on_progress(EngineDownloadProgress {
        stage: "Checking Mobile Casting pack...".into(),
        downloaded_bytes: 0,
        total_bytes: 0,
        files_done: 0,
        files_total: 0,
    });
    let check = check_latest_tiktok_engine(project_root)?;
    let release = check.latest;
    if !is_allowed_tiktok_release_url(&release.url) {
        return Err(format!("Refused non-TikTok release URL: {}", release.url));
    }
    validate_runtime_version(Some(&release.version))?;

    let (st_pre, prefix) =
        winhttp_client::https_get_bytes(&release.url, Some((0, 262_143)), Some(cancel), |_| {})?;
    if st_pre != 206 && st_pre != 200 {
        return Err(format!("TikTok CDN prefix probe failed (HTTP {st_pre})"));
    }
    let (hdr_abs_off, hdr_comp_len, hdr_compressed, db_abs_base, total_archive_len) =
        find_nsis_firstheader(&prefix)?;

    let (st_hdr, raw_hdr) = winhttp_client::https_get_bytes(
        &release.url,
        Some((hdr_abs_off, hdr_abs_off + hdr_comp_len - 1)),
        Some(cancel),
        |_| {},
    )?;
    if st_hdr != 206 && st_hdr != 200 {
        return Err(format!("TikTok CDN header fetch failed (HTTP {st_hdr})"));
    }
    let inflated_hdr = if hdr_compressed {
        inflate_raw_deflate(&raw_hdr)?
    } else {
        raw_hdr
    };
    let manifest = parse_nsis_manifest_with_filter(
        &inflated_hdr,
        db_abs_base,
        total_archive_len,
        hdr_comp_len,
        |p| classify_mobile_casting_file(p).then_some(false),
    )?;
    let md5_manifest = fetch_nsis_md5_manifest(
        &release.url,
        &inflated_hdr,
        db_abs_base,
        total_archive_len,
        hdr_comp_len,
        cancel,
    )?;

    let batches = coalesce_range_batches(&manifest, 192 * 1024, 12 * 1024 * 1024);
    let total_batch_bytes: u64 = batches
        .iter()
        .map(|b| (b.abs_end_inclusive - b.abs_start) + 1)
        .sum();
    let files_total = manifest.files.len();
    let mut downloaded_bytes: u64 = 0;
    let mut files_done: usize = 0;
    let mut verified_files: Vec<(String, Vec<u8>)> = Vec::with_capacity(files_total);

    for batch in &batches {
        if cancel.load(Ordering::SeqCst) {
            return Err("Mobile Casting download cancelled".into());
        }
        let mut accum: u64 = 0;
        let (status, chunk) = winhttp_client::https_get_bytes(
            &release.url,
            Some((batch.abs_start, batch.abs_end_inclusive)),
            Some(cancel),
            |n| {
                downloaded_bytes += n as u64;
                accum += n as u64;
                if accum >= 128 * 1024 {
                    accum = 0;
                    on_progress(EngineDownloadProgress {
                        stage: format!(
                            "Downloading Mobile Casting ({:.1} / {:.1} MB)...",
                            downloaded_bytes as f64 / (1024.0 * 1024.0),
                            total_batch_bytes as f64 / (1024.0 * 1024.0)
                        ),
                        downloaded_bytes,
                        total_bytes: total_batch_bytes,
                        files_done,
                        files_total,
                    });
                }
            },
        )?;
        if status != 206 && status != 200 {
            return Err(format!(
                "TikTok CDN mobile casting download failed (HTTP {status})"
            ));
        }

        for &fidx in &batch.file_indices {
            let f = &manifest.files[fidx];
            let entry_abs = manifest.db_abs_base + f.db_offset;
            let rel_off = (entry_abs - batch.abs_start) as usize;
            let file_bytes =
                extract_and_verify_nsis_entry(&chunk, rel_off, f.comp_span, &f.rel_path)?;
            // MD5 against the in-archive `md5.json` catches transport/decompression corruption,
            // NOT publisher forgery (an attacker controlling the archive can regenerate `md5.json`).
            // Cryptographic authenticity of all staged `.exe`/`.dll` binaries is enforced via
            // Windows Authenticode right after extraction, BEFORE any binary is executed or committed.
            md5_manifest.verify_file_bytes(&f.rel_path, &file_bytes)?;
            verified_files.push((f.rel_path.clone(), file_bytes));
            files_done += 1;
        }
    }

    // Verify Windows Authenticode signatures fail-closed on EVERY `.exe` and `.dll` in the
    // Mobile Casting payload BEFORE committing any file into `.runtime`.
    on_progress(EngineDownloadProgress {
        stage: "Verifying Mobile Casting digital signatures...".into(),
        downloaded_bytes: total_batch_bytes,
        total_bytes: total_batch_bytes,
        files_done,
        files_total,
    });
    let usb_driver_signer = verify_mobile_cast_binaries_authenticode(&verified_files)?;

    // All Mobile Casting files passed NSIS size + MD5 + Authenticode verification; commit
    // atomically via `*.tmp` and verify MD5 of any locked existing DLL before allowing it to stay.
    commit_verified_mobile_cast_files(&runtime_dir, &verified_files, &md5_manifest)?;

    // Record per-file MD5 hashes and the already-verified USB driver Authenticode signer thumbprint
    // before parking zadig*.exe as `.disabled`, so on-demand driver launches verify offline without
    // re-fetching from the network.
    let mut file_hashes = serde_json::Map::with_capacity(verified_files.len());
    let mut usb_driver_rel_path: Option<String> = None;
    for (rel_path, file_bytes) in &verified_files {
        let norm = normalize_manifest_rel_path(rel_path);
        let hash = compute_md5_hex(file_bytes);
        if norm.starts_with("resources/app/electron/sdk/lib/wired/")
            && norm.contains("zadig")
            && norm.ends_with(".exe")
        {
            usb_driver_rel_path = Some(norm.clone());
        }
        file_hashes.insert(norm, Value::String(hash));
    }

    // Park zadig*.exe as `.disabled` so castmate.dll does not prompt Windows UAC on every launch.
    // Users can run the USB driver installer once on demand via `run_mobile_cast_usb_driver_once`.
    suppress_mobile_cast_auto_uac(project_root);

    let marker = serde_json::to_string_pretty(&json!({
        "version": release.version,
        "files": files_done,
        "protocols": ["ios_wireless", "ios_wired", "android_wireless", "android_wired"],
        "file_hashes": Value::Object(file_hashes),
        "usb_driver_rel_path": usb_driver_rel_path,
        "usb_driver_signer": usb_driver_signer
    }))
    .unwrap_or_default();
    std::fs::write(runtime_dir.join(".mobile_cast_installed"), marker)
        .map_err(|e| format!("Failed writing .mobile_cast_installed: {e}"))?;

    on_progress(EngineDownloadProgress {
        stage: "Mobile Casting (iOS & Android) ready".into(),
        downloaded_bytes: total_batch_bytes,
        total_bytes: total_batch_bytes,
        files_done,
        files_total,
    });
    Ok(files_done)
}

/// Verifies Windows Authenticode signatures fail-closed on every `.exe` and `.dll` in a
/// downloaded Mobile Casting payload before committing any file into `.runtime`.
///
/// Why MD5 alone is not enough: `md5.json` comes from the same NSIS installer archive, so MD5 only
/// detects accidental corruption. Authenticode proves cryptographic publisher trust via Windows
/// `WinVerifyTrust`. Non-`wired/` binaries (`acast.dll`, `castmate.dll`,
/// `bytelink_visual_source.dll`) must additionally match the TikTok/ByteDance/Microsoft publisher
/// allowlist; third-party USB helpers under `sdk/lib/wired/` (such as `zadig*.exe`) must pass full
/// Windows Authenticode verification, and `zadig*.exe`'s verified leaf thumbprint is returned for
/// offline pinning in `.mobile_cast_installed`.
pub fn verify_mobile_cast_binaries_authenticode(
    verified_files: &[(String, Vec<u8>)],
) -> Result<Option<String>, String> {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let temp_dir =
        std::env::temp_dir().join(format!("ttl_mc_auth_{}_{}", std::process::id(), unique));
    std::fs::create_dir_all(&temp_dir)
        .map_err(|e| format!("Failed creating Mobile Casting Authenticode temp dir: {e}"))?;
    let _guard = StagingDirGuard::new(temp_dir.clone());

    let mut checked = 0usize;
    let mut zadig_thumbprint: Option<String> = None;

    for (rel_path, file_bytes) in verified_files {
        let norm = normalize_manifest_rel_path(rel_path);
        let rel_as_path = Path::new(&norm);
        if !crate::authenticode::is_authenticode_target_binary(rel_as_path) {
            continue;
        }
        let tmp_file = temp_dir.join(norm.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = tmp_file.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating temp dir for '{norm}': {e}"))?;
        }
        std::fs::write(&tmp_file, file_bytes)
            .map_err(|e| format!("Failed staging '{norm}' for Authenticode check: {e}"))?;

        let info = crate::authenticode::verify_file_authenticode(&tmp_file)
            .map_err(|e| format!("Mobile Casting Authenticode check failed for '{norm}': {e}"))?;

        let is_wired_helper = norm.starts_with("resources/app/electron/sdk/lib/wired/");
        if !is_wired_helper && !crate::authenticode::is_trusted_engine_signer(&info.subject) {
            return Err(format!(
                "Mobile Casting Authenticode check rejected untrusted publisher for '{norm}': '{}'",
                info.subject
            ));
        }
        if is_wired_helper && norm.contains("zadig") && norm.ends_with(".exe") {
            zadig_thumbprint = Some(info.thumbprint);
        }
        checked += 1;
    }

    if checked == 0 {
        return Err(
            "Mobile Casting Authenticode check failed: payload contains no .exe/.dll binaries"
                .into(),
        );
    }
    Ok(zadig_thumbprint)
}

/// Commits verified Mobile Casting files atomically into `runtime_dir`:
/// 1. Writes every file to `<dst>.tmp` first (RAII guard cleans up all `.tmp` files on error).
/// 2. Pre-checks every existing target file: if a file is locked by the running bridge/stream,
///    reads the on-disk file and verifies its MD5 against `md5_manifest`.
///    - Matching MD5 -> keep existing locked file untouched.
///    - Mismatched or unreadable -> fail closed BEFORE renaming any file, instructing the user
///      to stop the stream/bridge first.
/// 3. Renames every staged `.tmp` file into place so a mid-loop failure never leaves a mixed
///    set of old and new files.
pub fn commit_verified_mobile_cast_files(
    runtime_dir: &Path,
    verified_files: &[(String, Vec<u8>)],
    md5_manifest: &Md5Manifest,
) -> Result<(), String> {
    struct TempFilesGuard(Vec<PathBuf>);
    impl Drop for TempFilesGuard {
        fn drop(&mut self) {
            for p in &self.0 {
                if p.exists() {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
    }

    let mut staged: Vec<(&str, PathBuf, PathBuf, bool)> = Vec::with_capacity(verified_files.len());
    let mut tmp_guard = TempFilesGuard(Vec::with_capacity(verified_files.len()));

    // Phase 1: pre-check locked existing files & write all new payloads to `*.tmp`
    for (rel_path, file_bytes) in verified_files {
        let dst = runtime_dir.join(rel_path.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
        }

        let mut skip_locked_valid = false;
        if dst.is_file() {
            // Probe whether the existing file is locked by the running bridge/stream
            if std::fs::OpenOptions::new().write(true).open(&dst).is_err() {
                let existing = std::fs::read(&dst).map_err(|e| {
                    format!(
                        "File '{rel_path}' is locked by the running bridge/stream and could not be read ({e}). Stop the stream and close TikTok LIVE Studio Lite before updating Mobile Casting."
                    )
                })?;
                md5_manifest.verify_file_bytes(rel_path, &existing).map_err(|_| {
                    format!(
                        "File '{rel_path}' is locked by the running bridge/stream and its MD5 does not match the new package. Stop the stream and close TikTok LIVE Studio Lite before updating Mobile Casting."
                    )
                })?;
                skip_locked_valid = true;
            }
        }

        let mut tmp_os = dst.as_os_str().to_os_string();
        tmp_os.push(".tmp");
        let tmp_path = PathBuf::from(tmp_os);
        if !skip_locked_valid {
            std::fs::write(&tmp_path, file_bytes)
                .map_err(|e| format!("Failed writing {}: {e}", tmp_path.display()))?;
            tmp_guard.0.push(tmp_path.clone());
        }
        staged.push((rel_path.as_str(), dst, tmp_path, skip_locked_valid));
    }

    // Phase 2: atomically rename all staged `*.tmp` files into place.
    // On Windows, `std::fs::rename` uses `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`,
    // so replacing an existing destination is atomic and leaves the old `dst` intact if rename fails.
    for (rel_path, dst, tmp_path, skip_locked_valid) in staged {
        if skip_locked_valid {
            continue;
        }
        if let Err(err) = std::fs::rename(&tmp_path, &dst) {
            if dst.is_file() {
                let existing = std::fs::read(&dst).map_err(|e| {
                    format!(
                        "File '{rel_path}' became locked during update and could not be read ({e}). Stop the stream and close TikTok LIVE Studio Lite before retrying."
                    )
                })?;
                md5_manifest.verify_file_bytes(rel_path, &existing).map_err(|_| {
                    format!(
                        "File '{rel_path}' is locked by the running bridge/stream and its MD5 does not match the new package. Stop the stream and close TikTok LIVE Studio Lite before retrying."
                    )
                })?;
                let _ = std::fs::remove_file(&tmp_path);
            } else {
                return Err(format!(
                    "Failed committing {} -> {}: {err}",
                    tmp_path.display(),
                    dst.display()
                ));
            }
        }
    }

    Ok(())
}

/// Parks `sdk/lib/wired/*zadig*.exe` as `<name>.disabled` so `castmate.dll`'s `start_zadig...`
/// hook does not trigger a Windows UAC administrator prompt on every app launch.
/// Once the WinUSB driver is installed on Windows, `libusb-1.0.dll` and `CastMate` work without
/// relaunching `zadig.exe`.
pub fn suppress_mobile_cast_auto_uac(project_root: &Path) {
    let wired_dir = project_root
        .join(".runtime")
        .join("resources")
        .join("app")
        .join("electron")
        .join("sdk")
        .join("lib")
        .join("wired");
    let Ok(entries) = std::fs::read_dir(&wired_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let name_low = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name_low.contains("zadig") && name_low.ends_with(".exe") {
            let mut disabled_os = p.as_os_str().to_os_string();
            disabled_os.push(".disabled");
            let disabled = PathBuf::from(disabled_os);
            if disabled.exists() {
                let _ = std::fs::remove_file(&disabled);
            }
            let _ = std::fs::rename(&p, &disabled);
        }
    }
}

const USB_DRIVER_INTEGRITY_ERR: &str =
    "USB driver installer failed integrity check, reinstall Mobile Casting";

fn compute_md5_hex(bytes: &[u8]) -> String {
    let digest = Md5::digest(bytes);
    let mut out = String::with_capacity(32);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Resolves Windows PowerShell via its absolute system path
/// (`%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`) instead of relying on `PATH`.
pub fn windows_powershell_exe() -> PathBuf {
    let sys_root = std::env::var_os("SystemRoot")
        .or_else(|| std::env::var_os("WINDIR"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    sys_root
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe")
}

/// Verifies the Windows Authenticode signature of `exe_path` natively via `WinVerifyTrust` and
/// returns its uppercase SHA-1 signer certificate thumbprint only when cryptographically valid.
#[cfg(target_os = "windows")]
fn query_authenticode_signer_thumbprint(exe_path: &Path) -> Result<String, String> {
    let info = crate::authenticode::verify_file_authenticode(exe_path)
        .map_err(|_| USB_DRIVER_INTEGRITY_ERR.to_string())?;
    let thumb = info.thumbprint.trim().to_ascii_uppercase();
    if thumb.len() < 32 || !thumb.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(USB_DRIVER_INTEGRITY_ERR.into());
    }
    Ok(thumb)
}

#[cfg(not(target_os = "windows"))]
fn query_authenticode_signer_thumbprint(_exe_path: &Path) -> Result<String, String> {
    Err(USB_DRIVER_INTEGRITY_ERR.into())
}

/// Verifies `exe_bytes` offline against the per-file MD5 hash recorded in `.mobile_cast_installed`.
/// Returns the recorded Authenticode signer thumbprint (if present) on MD5 match, or
/// `USB_DRIVER_INTEGRITY_ERR` if the marker is missing hashes, missing the entry, or mismatched.
pub fn verify_usb_driver_against_marker(
    marker_json: &[u8],
    rel_path: &str,
    exe_bytes: &[u8],
) -> Result<Option<String>, String> {
    let val: Value =
        serde_json::from_slice(marker_json).map_err(|_| USB_DRIVER_INTEGRITY_ERR.to_string())?;
    let hashes = val
        .get("file_hashes")
        .and_then(Value::as_object)
        .ok_or_else(|| USB_DRIVER_INTEGRITY_ERR.to_string())?;
    let norm = normalize_manifest_rel_path(rel_path);
    let expected = hashes
        .get(&norm)
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|h| h.len() == 32 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| USB_DRIVER_INTEGRITY_ERR.to_string())?;
    let actual = compute_md5_hex(exe_bytes);
    if actual != expected {
        return Err(USB_DRIVER_INTEGRITY_ERR.into());
    }
    let signer = val
        .get("usb_driver_signer")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty());
    Ok(signer)
}

/// Runs the Mobile Casting USB driver installer (`zadig*.exe`) once on demand with a single
/// Windows UAC prompt after verifying both its recorded MD5 hash (from `.mobile_cast_installed`)
/// and its Windows Authenticode signature (`Status == Valid` + recorded signer thumbprint).
/// If either check fails, the binary is deleted and never executed.
pub fn run_mobile_cast_usb_driver_once(project_root: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let runtime_dir = project_root.join(".runtime");
        let wired_dir = runtime_dir
            .join("resources")
            .join("app")
            .join("electron")
            .join("sdk")
            .join("lib")
            .join("wired");
        let entries = std::fs::read_dir(&wired_dir)
            .map_err(|_| "Mobile Casting pack is not installed yet.".to_string())?;
        let mut target_disabled: Option<PathBuf> = None;
        let mut target_active: Option<PathBuf> = None;
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let name_low = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name_low.contains("zadig") && name_low.ends_with(".exe.disabled") {
                target_disabled = Some(p);
                break;
            }
            if name_low.contains("zadig") && name_low.ends_with(".exe") {
                target_active = Some(p);
            }
        }

        let (current_path, exe_path, park_path, was_disabled) = if let Some(dis) = target_disabled {
            let s = dis.to_string_lossy();
            let active = PathBuf::from(s.trim_end_matches(".disabled"));
            (dis.clone(), active, dis, true)
        } else if let Some(act) = target_active {
            let mut dis_os = act.as_os_str().to_os_string();
            dis_os.push(".disabled");
            (act.clone(), act, PathBuf::from(dis_os), false)
        } else {
            return Err("USB driver installer not found in Mobile Casting pack.".into());
        };

        let exe_name = exe_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("zadig.exe");
        let rel_path = format!("resources/app/electron/sdk/lib/wired/{exe_name}");

        let fail_and_delete = |paths: &[&Path]| -> String {
            for p in paths {
                if p.exists() {
                    let _ = std::fs::remove_file(p);
                }
            }
            USB_DRIVER_INTEGRITY_ERR.to_string()
        };

        // 1. Offline MD5 verification against `.mobile_cast_installed` before renaming or elevating
        let marker_bytes = match std::fs::read(runtime_dir.join(".mobile_cast_installed")) {
            Ok(b) => b,
            Err(_) => return Err(fail_and_delete(&[&current_path, &exe_path, &park_path])),
        };
        let exe_bytes = match std::fs::read(&current_path) {
            Ok(b) => b,
            Err(_) => return Err(fail_and_delete(&[&current_path, &exe_path, &park_path])),
        };
        let expected_signer =
            match verify_usb_driver_against_marker(&marker_bytes, &rel_path, &exe_bytes) {
                Ok(s) => s,
                Err(_) => return Err(fail_and_delete(&[&current_path, &exe_path, &park_path])),
            };

        // Temporarily restore `.exe` extension so Windows Authenticode SIP & Start-Process work,
        // with RAII guard re-parking it to `.disabled` when done.
        if was_disabled {
            std::fs::rename(&park_path, &exe_path)
                .map_err(|e| format!("Could not prepare USB driver installer: {e}"))?;
        }

        struct ReParkGuard {
            active: PathBuf,
            disabled: PathBuf,
        }
        impl Drop for ReParkGuard {
            fn drop(&mut self) {
                if self.active.is_file() {
                    let _ = std::fs::rename(&self.active, &self.disabled);
                }
            }
        }
        let _guard = ReParkGuard {
            active: exe_path.clone(),
            disabled: park_path.clone(),
        };

        // 2. Authenticode signature verification (Valid status + matches signer recorded at install)
        let Some(recorded_thumb) = expected_signer else {
            return Err(fail_and_delete(&[&exe_path, &park_path]));
        };
        let actual_thumb = match query_authenticode_signer_thumbprint(&exe_path) {
            Ok(t) => t,
            Err(_) => return Err(fail_and_delete(&[&exe_path, &park_path])),
        };
        if actual_thumb != recorded_thumb {
            return Err(fail_and_delete(&[&exe_path, &park_path]));
        }

        // 3. Invoke PowerShell via absolute system path (never bare `powershell`)
        let esc = exe_path.to_string_lossy().replace('\'', "''");
        let ps = format!("Start-Process -FilePath '{esc}' -Verb RunAs -Wait");
        let mut cmd = Command::new(windows_powershell_exe());
        crate::hide_console_window(&mut cmd);
        let status = cmd
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("Failed launching USB driver installer: {e}"))?;
        if !status.success() {
            return Err("USB driver installation was cancelled or did not complete.".into());
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = project_root;
        Err("USB driver installation is only supported on Windows.".into())
    }
}

/// Removes the optional Mobile Casting wired USB pack and marker from `.runtime`.
pub fn uninstall_mobile_casting(project_root: &Path) -> Result<(), String> {
    let rt = project_root.join(".runtime");
    let wired_dir = rt
        .join("resources")
        .join("app")
        .join("electron")
        .join("sdk")
        .join("lib")
        .join("wired");
    if wired_dir.exists() {
        std::fs::remove_dir_all(&wired_dir)
            .map_err(|e| format!("Failed removing wired cast drivers: {e}"))?;
    }
    let marker = rt.join(".mobile_cast_installed");
    if marker.exists() {
        let _ = std::fs::remove_file(marker);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_official_tiktok_settings_release_and_rejects_untrusted_hosts() {
        let sample = r#"{
            "data": {
                "settings": {
                    "live_studio_downloader_windows": {
                        "enable": true,
                        "pack_size": 820,
                        "md5": "c31a4353dbf7b41cd6d630b54106cbd5",
                        "url": "https://www.tiktok.com/tos-live-studio/releases/979472295/1.41.2/win32-x64/tiktok_live_studio-1.41.2-x64.exe",
                        "version": "1.41.2"
                    }
                }
            }
        }"#;
        let rel = parse_tiktok_settings_release(sample).expect("parse valid release");
        assert_eq!(rel.version, "1.41.2");
        assert_eq!(rel.pack_size_mb, 820);
        assert!(is_allowed_tiktok_release_url(&rel.url));
        assert!(!is_allowed_tiktok_release_url(
            "http://www.tiktok.com/a.exe"
        ));
        assert!(!is_allowed_tiktok_release_url("https://evil.example/a.exe"));
    }

    #[test]
    fn engine_file_classifier_keeps_core_standalone_files_and_strips_all_bloat() {
        assert_eq!(classify_engine_file("TikTok LIVE Studio.exe"), Some(false));
        assert_eq!(
            classify_engine_file("tt_crash_reporter_dylib.dll"),
            Some(false)
        );
        assert_eq!(classify_engine_file("ttnet.json"), Some(false));
        assert_eq!(classify_engine_file("locales/en-US.pak"), Some(false));
        assert_eq!(classify_engine_file("data/icudtl.dat"), Some(false));
        assert_eq!(
            classify_engine_file("resources/app/assets/icon.ico"),
            Some(false)
        );
        assert_eq!(
            classify_engine_file("resources/app/electron/main-bundle.js"),
            Some(true)
        );
        assert_eq!(
            classify_engine_file("resources/app/electron/sdk/lib/MediaSDK_V2/MediaSDK_Server.exe"),
            Some(false)
        );
        assert_eq!(
            classify_engine_file("resources/app/electron/sdk/lib/ttlh_module/ttlh.dll"),
            Some(false)
        );
        assert_eq!(
            classify_engine_file("resources/app/electron/sdk/lib/camera/cam.dll"),
            Some(false)
        );
        assert_eq!(
            classify_engine_file("resources/app/electron/sdk/lib/MediaSDK_V2/RTCSDK_RES/a.bin"),
            Some(false)
        );
        assert_eq!(
            classify_engine_file(
                "resources/app/electron/sdk/lib/MediaSDK_V2/plugins/win_capture.dll"
            ),
            Some(false)
        );

        // Bloat must be excluded
        assert_eq!(classify_engine_file("lynx.dll"), None);
        assert_eq!(classify_engine_file("tt_crash_reporter.exe"), None);
        assert_eq!(classify_engine_file("locales/fr.pak"), None);
        assert_eq!(
            classify_engine_file("resources/app/static/js/main.js"),
            None
        );
        assert_eq!(
            classify_engine_file("resources/app/electron/aisdk/a.dll"),
            None
        );
        assert_eq!(
            classify_engine_file("resources/app/electron/sdk/lib/MediaSDK_V2/libeffect/effect.dll"),
            None
        );
        assert_eq!(
            classify_engine_file(
                "resources/app/electron/sdk/lib/MediaSDK_V2/plugins/effect_universal_canvas_filter.dll"
            ),
            None
        );

        // Optional Mobile Casting pack classifier
        assert!(classify_mobile_casting_file(
            "resources/app/electron/sdk/lib/wired/libusb-1.0.dll"
        ));
        assert!(classify_mobile_casting_file(
            "resources/app/electron/sdk/lib/wired/zadig.exe"
        ));
        assert!(classify_mobile_casting_file(
            "resources/app/electron/sdk/lib/acast.dll"
        ));
        assert!(classify_mobile_casting_file(
            "resources/app/electron/sdk/lib/MediaSDK_V2/plugins/bytelink_visual_source.dll"
        ));
        assert!(!classify_mobile_casting_file("lynx.dll"));
        assert!(!classify_mobile_casting_file(
            "resources/app/static/image/ios.png"
        ));
    }

    #[test]
    fn range_coalescer_batches_adjacent_files_and_skips_large_bloat_gaps() {
        let manifest = NsisManifest {
            db_abs_base: 1000,
            files: vec![
                NsisEngineFile {
                    rel_path: "a.dll".into(),
                    db_offset: 0,
                    comp_span: 1000,
                    temp_only: false,
                },
                NsisEngineFile {
                    rel_path: "b.dll".into(),
                    db_offset: 5000, // 4 KB gap -> coalesced
                    comp_span: 2000,
                    temp_only: false,
                },
                NsisEngineFile {
                    rel_path: "c.dll".into(),
                    db_offset: 5_000_000, // ~5 MB bloat gap -> new batch
                    comp_span: 3000,
                    temp_only: false,
                },
            ],
            total_download_bytes: 6000,
        };
        let batches = coalesce_range_batches(&manifest, 192 * 1024, 12 * 1024 * 1024);
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].abs_start, 1000);
        assert_eq!(batches[0].abs_end_inclusive, 1000 + 7000 - 1);
        assert_eq!(batches[0].file_indices, vec![0, 1]);
        assert_eq!(batches[1].abs_start, 1000 + 5_000_000);
        assert_eq!(batches[1].file_indices, vec![2]);
    }

    #[test]
    fn md5_manifest_verifies_matching_files_rejects_mismatch_and_fails_closed_on_missing() {
        // MD5("hello engine") = 5d0217b7e51d20b67e79a26d437c6677 (computed dynamically to avoid typos)
        let exe_bytes = b"fake-tiktok-live-studio-binary";
        let dll_bytes = b"fake-mediasdk-plugin-bytes";
        let hex_md5 = |data: &[u8]| -> String {
            let mut s = String::with_capacity(32);
            for b in Md5::digest(data) {
                use std::fmt::Write;
                let _ = write!(&mut s, "{b:02x}");
            }
            s
        };
        let exe_hash = hex_md5(exe_bytes);
        let dll_hash = hex_md5(dll_bytes);

        let raw = format!(
            r#"{{
                "criticalFiles": ["TikTok LIVE Studio.exe"],
                "files": {{
                    "TikTok LIVE Studio.exe": "{exe_hash}",
                    "resources\\app\\electron\\sdk\\lib\\MediaSDK_Server.exe": "{}"
                }}
            }}"#,
            dll_hash.to_ascii_uppercase()
        );
        let manifest = Md5Manifest::parse(raw.as_bytes()).expect("parse valid md5.json");
        assert_eq!(manifest.len(), 2);

        // 1. Exact match (both root and Windows-backslash nested path, case-insensitive)
        assert!(
            manifest
                .verify_file_bytes("TikTok LIVE Studio.exe", exe_bytes)
                .is_ok()
        );
        assert!(
            manifest
                .verify_file_bytes(
                    "resources/app/electron/sdk/lib/MediaSDK_Server.exe",
                    dll_bytes
                )
                .is_ok()
        );

        // 2. Hash mismatch -> fail closed
        let mut tampered = exe_bytes.to_vec();
        tampered[0] ^= 0xFF;
        let mismatch_err = manifest
            .verify_file_bytes("TikTok LIVE Studio.exe", &tampered)
            .expect_err("tampered bytes must fail MD5 verification");
        assert!(
            mismatch_err.contains("MD5 mismatch"),
            "unexpected error: {mismatch_err}"
        );

        // 3. Missing entry -> fail closed for normal binaries/DLLs
        let missing_err = manifest
            .verify_file_bytes("resources/app/electron/sdk/lib/evil.dll", b"payload")
            .expect_err("missing non-allowlisted entry must fail closed");
        assert!(
            missing_err.contains("missing from TikTok md5.json"),
            "unexpected error: {missing_err}"
        );

        // 4. Explicitly allowlisted non-executable static assets omitted by TikTok's md5.json
        assert!(
            manifest
                .verify_file_bytes("locales/en-US.pak", b"pak-data")
                .is_ok()
        );
        assert!(
            manifest
                .verify_file_bytes("resources/app/assets/icon.ico", b"ico-data")
                .is_ok()
        );

        // 5. Malformed or empty md5.json must be rejected
        assert!(Md5Manifest::parse(br#"{"files": {}}"#).is_err());
        assert!(Md5Manifest::parse(br#"{"files": {"a.dll": "not-a-valid-md5"}}"#).is_err());
    }

    #[test]
    fn nsis_entry_extraction_verifies_compressed_and_uncompressed_sizes() {
        use flate2::Compression;
        use flate2::write::DeflateEncoder;
        use std::io::Write;

        let plain = b"TikTok LIVE Studio NSIS payload check 1234567890";

        // Uncompressed NSIS block: 4-byte length (bit 31 = 0) + raw payload
        let mut stored_block = Vec::new();
        stored_block.extend_from_slice(&(plain.len() as u32).to_le_bytes());
        stored_block.extend_from_slice(plain);
        let out = extract_and_verify_nsis_entry(
            &stored_block,
            0,
            stored_block.len() as u64,
            "stored.bin",
        )
        .expect("uncompressed entry with matching span");
        assert_eq!(out, plain);

        // Compressed NSIS block: 4-byte length (bit 31 = 1) + raw deflate payload
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        enc.write_all(plain).unwrap();
        let deflated = enc.finish().unwrap();
        let mut comp_block = Vec::new();
        let raw_hdr = (deflated.len() as u32) | 0x8000_0000;
        comp_block.extend_from_slice(&raw_hdr.to_le_bytes());
        comp_block.extend_from_slice(&deflated);
        let out_comp = extract_and_verify_nsis_entry(
            &comp_block,
            0,
            comp_block.len() as u64,
            "compressed.bin",
        )
        .expect("compressed entry with matching span");
        assert_eq!(out_comp, plain);

        // Larger manifest span (e.g. non-file NSIS datablock entries like uninstaller/plugins
        // sitting between two EW_EXTRACTFILE entries, as seen after vulkan-1.dll) is valid
        let out_with_gap = extract_and_verify_nsis_entry(
            &comp_block,
            0,
            (comp_block.len() + 1024) as u64,
            "vulkan-1.dll",
        )
        .expect("entry followed by non-file NSIS datablock gap must succeed");
        assert_eq!(out_with_gap, plain);

        // Header declaring more bytes than the manifest span must fail closed
        let span_err = extract_and_verify_nsis_entry(
            &comp_block,
            0,
            (comp_block.len() - 1) as u64,
            "compressed.bin",
        )
        .expect_err("declared span exceeding manifest span must fail");
        assert!(span_err.contains("NSIS size check failed"), "{span_err}");

        // Truncated chunk must fail closed
        let trunc_err = extract_and_verify_nsis_entry(
            &comp_block[..comp_block.len() - 3],
            0,
            comp_block.len() as u64,
            "compressed.bin",
        )
        .expect_err("truncated payload must fail");
        assert!(trunc_err.contains("Truncated NSIS payload"), "{trunc_err}");
    }

    #[test]
    fn staging_dir_guard_cleans_up_on_failure_and_keeps_on_commit() {
        let base =
            std::env::temp_dir().join(format!("ttl_staging_guard_test_{}", std::process::id()));
        let fail_dir = base.join("fail_stage");
        let ok_dir = base.join("ok_stage");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&fail_dir).unwrap();
        std::fs::write(fail_dir.join("partial.dll"), b"bad").unwrap();
        {
            let _guard = StagingDirGuard::new(fail_dir.clone());
        }
        assert!(
            !fail_dir.exists(),
            "uncommitted staging dir must be deleted on drop"
        );

        std::fs::create_dir_all(&ok_dir).unwrap();
        std::fs::write(ok_dir.join("good.dll"), b"ok").unwrap();
        {
            let mut guard = StagingDirGuard::new(ok_dir.clone());
            guard.mark_committed();
        }
        assert!(
            ok_dir.join("good.dll").is_file(),
            "committed staging dir must not be deleted"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn updater_refuses_unsupported_runtime_version_before_download() {
        let rel = EngineReleaseInfo {
            version: "1.99.0".into(),
            url: "https://www.tiktok.com/tos-live-studio/releases/1.99.0/tiktok.exe".into(),
            md5: "00000000000000000000000000000000".into(),
            pack_size_mb: 800,
        };
        let cancel = AtomicBool::new(false);
        let err = install_or_update_engine_from_cdn(Path::new("."), &rel, &cancel, |_| {})
            .expect_err("unsupported runtime version must be refused");
        assert!(err.contains("1.99.0") && err.contains("1.41.2"), "{err}");
    }

    #[test]
    fn mobile_cast_atomic_commit_handles_locked_file_matching_and_mismatched_hash() {
        let hex_md5 = |data: &[u8]| -> String {
            let mut s = String::with_capacity(32);
            for b in Md5::digest(data) {
                use std::fmt::Write;
                let _ = write!(&mut s, "{b:02x}");
            }
            s
        };

        let dll_a = b"valid-acast-dll-v1412";
        let dll_b = b"valid-castmate-dll-v1412";
        let manifest_json = format!(
            r#"{{
                "criticalFiles": [],
                "files": {{
                    "resources\\app\\electron\\sdk\\lib\\acast.dll": "{}",
                    "resources\\app\\electron\\sdk\\lib\\castmate.dll": "{}"
                }}
            }}"#,
            hex_md5(dll_a),
            hex_md5(dll_b)
        );
        let md5_manifest = Md5Manifest::parse(manifest_json.as_bytes()).unwrap();
        let verified = vec![
            (
                "resources/app/electron/sdk/lib/acast.dll".to_string(),
                dll_a.to_vec(),
            ),
            (
                "resources/app/electron/sdk/lib/castmate.dll".to_string(),
                dll_b.to_vec(),
            ),
        ];

        let base = std::env::temp_dir().join(format!(
            "ttl_mobile_cast_atomic_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let sdk_lib = base
            .join("resources")
            .join("app")
            .join("electron")
            .join("sdk")
            .join("lib");
        std::fs::create_dir_all(&sdk_lib).unwrap();

        let acast_path = sdk_lib.join("acast.dll");
        let castmate_path = sdk_lib.join("castmate.dll");

        // Helper: lock a file so reads still succeed (FILE_SHARE_READ) while writes/renames fail
        #[cfg(target_os = "windows")]
        let open_read_only_lock = |p: &Path| -> std::fs::File {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_SHARE_READ: u32 = 0x0000_0001;
            std::fs::OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ)
                .open(p)
                .expect("open with FILE_SHARE_READ lock")
        };

        // Case 1: Locked existing file with MATCHING MD5 -> succeeds and commits sibling file
        std::fs::write(&acast_path, dll_a).unwrap();
        #[cfg(target_os = "windows")]
        {
            let _lock = open_read_only_lock(&acast_path);
            commit_verified_mobile_cast_files(&base, &verified, &md5_manifest)
                .expect("locked file with matching MD5 should succeed");
            assert_eq!(std::fs::read(&castmate_path).unwrap(), dll_b);
            assert!(!sdk_lib.join("acast.dll.tmp").exists());
            assert!(!sdk_lib.join("castmate.dll.tmp").exists());
        }

        // Case 2: Locked existing file with MISMATCHED MD5 -> fails closed before modifying sibling
        let old_castmate = b"old-castmate-must-stay-untouched";
        std::fs::write(&acast_path, b"stale-corrupted-acast-dll").unwrap();
        std::fs::write(&castmate_path, old_castmate).unwrap();
        #[cfg(target_os = "windows")]
        {
            let _lock = open_read_only_lock(&acast_path);
            let err = commit_verified_mobile_cast_files(&base, &verified, &md5_manifest)
                .expect_err("locked file with mismatched MD5 must fail closed");
            assert!(
                err.contains("Stop the stream") && err.contains("MD5"),
                "unexpected error: {err}"
            );
            // Sibling file must NOT have been partially updated, and zero `.tmp` files remain
            assert_eq!(std::fs::read(&castmate_path).unwrap(), old_castmate);
            assert!(!sdk_lib.join("acast.dll.tmp").exists());
            assert!(!sdk_lib.join("castmate.dll.tmp").exists());
        }

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn mobile_cast_suppresses_zadig_auto_uac_without_breaking_install_check() {
        let base =
            std::env::temp_dir().join(format!("ttl_zadig_suppress_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let rt = base.join(".runtime");
        let sdk_lib = rt
            .join("resources")
            .join("app")
            .join("electron")
            .join("sdk")
            .join("lib");
        let wired = sdk_lib.join("wired");
        let plugins = sdk_lib.join("MediaSDK_V2").join("plugins");
        std::fs::create_dir_all(&wired).unwrap();
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::write(rt.join(".mobile_cast_installed"), "{}").unwrap();
        std::fs::write(wired.join("libusb-1.0.dll"), b"dll").unwrap();
        std::fs::write(wired.join("zadig.exe"), b"exe").unwrap();
        std::fs::write(sdk_lib.join("acast.dll"), b"dll").unwrap();
        std::fs::write(plugins.join("bytelink_visual_source.dll"), b"dll").unwrap();

        suppress_mobile_cast_auto_uac(&base);
        assert!(
            !wired.join("zadig.exe").exists(),
            "zadig.exe must be parked to stop per-launch UAC prompts"
        );
        assert!(
            wired.join("zadig.exe.disabled").is_file(),
            "zadig.exe.disabled must be kept for on-demand 1x driver setup"
        );
        assert!(
            is_mobile_casting_installed(&base),
            "parking zadig.exe must not break is_mobile_casting_installed"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn usb_driver_integrity_checks_match_mismatch_missing_hash_and_deletes_on_failure() {
        let zadig_bytes = b"fake-zadig-installer-binary-payload";
        let zadig_hash = compute_md5_hex(zadig_bytes);
        let rel = "resources/app/electron/sdk/lib/wired/zadig.exe";
        let signer_thumb = "AABBCCDD00112233445566778899AABBCCDDEEFF";

        // 1. Matching MD5 in marker -> succeeds and returns recorded signer thumbprint
        let good_marker = json!({
            "version": "1.41.2",
            "file_hashes": {
                rel: zadig_hash,
            },
            "usb_driver_signer": signer_thumb,
        })
        .to_string();
        let signer = verify_usb_driver_against_marker(good_marker.as_bytes(), rel, zadig_bytes)
            .expect("matching MD5 must pass");
        assert_eq!(signer.as_deref(), Some(signer_thumb));

        // 2. Mismatched MD5 -> fails with exact required error message
        let mut tampered = zadig_bytes.to_vec();
        tampered[0] ^= 0xFF;
        let mismatch_err = verify_usb_driver_against_marker(good_marker.as_bytes(), rel, &tampered)
            .expect_err("tampered binary must fail MD5 verification");
        assert_eq!(mismatch_err, USB_DRIVER_INTEGRITY_ERR);

        // 3. Marker without `file_hashes` -> fails with exact required error message
        let legacy_marker = json!({
            "version": "1.41.2",
            "files": 13,
        })
        .to_string();
        let no_hash_err =
            verify_usb_driver_against_marker(legacy_marker.as_bytes(), rel, zadig_bytes)
                .expect_err("marker without file_hashes must fail closed");
        assert_eq!(no_hash_err, USB_DRIVER_INTEGRITY_ERR);

        // 4. End-to-end `run_mobile_cast_usb_driver_once` on tampered file MUST NOT execute it,
        // MUST delete the file, and MUST return the exact integrity error
        let base = std::env::temp_dir().join(format!(
            "ttl_usb_driver_failclosed_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let rt = base.join(".runtime");
        let wired = rt
            .join("resources")
            .join("app")
            .join("electron")
            .join("sdk")
            .join("lib")
            .join("wired");
        std::fs::create_dir_all(&wired).unwrap();
        let disabled_exe = wired.join("zadig.exe.disabled");
        std::fs::write(&disabled_exe, &tampered).unwrap();
        std::fs::write(rt.join(".mobile_cast_installed"), &good_marker).unwrap();

        let err = run_mobile_cast_usb_driver_once(&base)
            .expect_err("tampered zadig must be rejected and deleted");
        assert_eq!(err, USB_DRIVER_INTEGRITY_ERR);
        assert!(
            !disabled_exe.exists() && !wired.join("zadig.exe").exists(),
            "failed integrity check must delete the unverified driver binary"
        );

        // Also test marker without `file_hashes` deletes the binary
        std::fs::write(&disabled_exe, zadig_bytes).unwrap();
        std::fs::write(rt.join(".mobile_cast_installed"), &legacy_marker).unwrap();
        let err2 = run_mobile_cast_usb_driver_once(&base)
            .expect_err("marker without file_hashes must reject and delete zadig");
        assert_eq!(err2, USB_DRIVER_INTEGRITY_ERR);
        assert!(!disabled_exe.exists() && !wired.join("zadig.exe").exists());

        // Absolute PowerShell path check
        let ps = windows_powershell_exe();
        assert!(ps.is_absolute());
        assert!(
            ps.to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(r"system32\windowspowershell\v1.0\powershell.exe")
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn mobile_cast_authenticode_accepts_signed_windows_binary_and_fails_closed_on_unsigned() {
        let sys_root = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let kernel32_bytes = std::fs::read(sys_root.join("System32").join("kernel32.dll"))
            .expect("read Windows kernel32.dll");

        // 1. Valid Microsoft-signed binary passes Authenticode + publisher allowlist
        let good_payload = vec![(
            "resources/app/electron/sdk/lib/acast.dll".to_string(),
            kernel32_bytes.clone(),
        )];
        let thumb = verify_mobile_cast_binaries_authenticode(&good_payload)
            .expect("valid signed binary should pass Mobile Casting Authenticode check");
        assert!(thumb.is_none());

        // 2. Signed wired zadig.exe records its verified thumbprint
        let zadig_payload = vec![(
            "resources/app/electron/sdk/lib/wired/zadig.exe".to_string(),
            kernel32_bytes,
        )];
        let zadig_thumb = verify_mobile_cast_binaries_authenticode(&zadig_payload)
            .expect("signed wired exe should return verified thumbprint");
        assert_eq!(zadig_thumb.as_deref().map(str::len), Some(40));

        // 3. Unsigned or tampered DLL fails closed before commit
        let bad_payload = vec![(
            "resources/app/electron/sdk/lib/acast.dll".to_string(),
            b"MZ-unsigned-trojan-dll".to_vec(),
        )];
        let err = verify_mobile_cast_binaries_authenticode(&bad_payload)
            .expect_err("unsigned DLL must fail closed");
        assert!(err.contains("Authenticode check failed"), "{err}");

        // 4. Empty payload with no PE binaries fails closed
        let empty_err = verify_mobile_cast_binaries_authenticode(&[(
            "resources/app/readme.txt".to_string(),
            b"hello".to_vec(),
        )])
        .expect_err("payload without binaries must fail closed");
        assert!(empty_err.contains("no .exe/.dll"), "{empty_err}");
    }

    #[test]
    fn engine_updater_failure_paths_reject_corrupt_manifest_spoofed_host_and_truncated_archive() {
        // 1. Host allowlist & pre-download guard refuse spoofed / non-allowlisted hosts
        for bad_url in [
            "https://www.tiktok.com.evil.example/release.exe",
            "https://evil-tiktok.com/release.exe",
            "https://evil.example?bypass=.tiktok.com/release.exe",
            "https://evil.example#bypass=.tiktok.com/release.exe",
            "https://www.tiktok.com@evil.example/release.exe",
            "https://127.0.0.1/release.exe",
            "http://www.tiktok.com/release.exe",
            "https://www.tiktok.com",
            "https://www.tiktok.com/",
            "ftp://www.tiktok.com/release.exe",
        ] {
            assert!(
                !is_allowed_tiktok_release_url(bad_url),
                "expected untrusted URL to be rejected: {bad_url}"
            );
        }
        let spoofed_rel = EngineReleaseInfo {
            version: "1.41.2".into(),
            url: "https://www.tiktok.com.evil.example/tiktok.exe".into(),
            md5: "00000000000000000000000000000000".into(),
            pack_size_mb: 800,
        };
        let cancel = AtomicBool::new(false);
        let host_err =
            install_or_update_engine_from_cdn(Path::new("."), &spoofed_rel, &cancel, |_| {})
                .expect_err("spoofed CDN host must be refused before any network request");
        assert!(
            host_err.contains("Refused non-TikTok release URL"),
            "{host_err}"
        );

        // 2. Malformed / disabled / incomplete settings JSON must fail closed
        assert!(parse_tiktok_settings_release("not json {{{").is_err());
        assert!(parse_tiktok_settings_release(r#"{"data":{"settings":{}}}"#).is_err());
        assert!(
            parse_tiktok_settings_release(
                r#"{"data":{"settings":{"live_studio_downloader_windows":{"enable":false,"url":"https://www.tiktok.com/a.exe","version":"1.41.2"}}}}"#
            )
            .is_err()
        );
        assert!(
            parse_tiktok_settings_release(
                r#"{"data":{"settings":{"live_studio_downloader_windows":{"enable":true,"url":"","version":"1.41.2"}}}}"#
            )
            .is_err()
        );

        // 3. Corrupted / truncated NSIS archive & manifest headers fail closed
        assert!(find_nsis_firstheader(b"too short").is_err());
        assert!(find_nsis_firstheader(&vec![0xAA; 4096]).is_err());
        assert!(inflate_raw_deflate(&[0xFF, 0xFF, 0x00, 0x01]).is_err());
        assert!(parse_nsis_engine_manifest(&[0u8; 16], 1024, 4096, 512).is_err());
        assert!(parse_nsis_engine_manifest(&vec![0u8; 512], 1024, 4096, 512).is_err());
        // Truncated NSIS block header (< 4 bytes remaining) fails closed
        assert!(extract_and_verify_nsis_entry(&[0x01, 0x02], 0, 10, "a.dll").is_err());
        // Corrupt compressed NSIS block payload fails deflate cleanly
        let bad_deflate_hdr = (6u32 | 0x8000_0000).to_le_bytes();
        let mut corrupt_comp = Vec::new();
        corrupt_comp.extend_from_slice(&bad_deflate_hdr);
        corrupt_comp.extend_from_slice(&[0xFF, 0xFE, 0xFD, 0xFC, 0xFB, 0xFA]);
        assert!(
            extract_and_verify_nsis_entry(&corrupt_comp, 0, corrupt_comp.len() as u64, "bad.dll")
                .is_err()
        );
    }
}
