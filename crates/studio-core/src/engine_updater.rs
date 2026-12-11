use crate::bridge_client::{
    cleanup_stale_staged_runtime_processes, parse_semver_tuple, staged_runtime_version,
};
use flate2::read::DeflateDecoder;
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

/// Validates that a URL is HTTPS and belongs to an official TikTok / ByteDance release domain.
pub fn is_allowed_tiktok_release_url(url: &str) -> bool {
    let trimmed = url.trim();
    let Some(rest) = trimmed.strip_prefix("https://") else {
        return false;
    };
    let host_port = rest.split('/').next().unwrap_or("");
    let host = host_port
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host.is_empty() || host.contains('@') {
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

    if low == "locales/en-us.pak" || low == "resources/app/assets/icon.ico" {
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

/// Parses an inflated Unicode NSIS header into the filtered list of core engine files and exact
/// datablock byte spans.
pub fn parse_nsis_engine_manifest(
    inflated_hdr: &[u8],
    db_abs_base: u64,
    total_archive_len: u64,
    hdr_comp_len: u64,
) -> Result<NsisManifest, String> {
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
        let Some(temp_only) = classify_engine_file(&rel_path) else {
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

fn inflate_raw_deflate(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut dec = DeflateDecoder::new(bytes);
    let mut out = Vec::new();
    dec.read_to_end(&mut out)
        .map_err(|e| format!("Raw deflate decompression failed: {e}"))?;
    Ok(out)
}

#[cfg(target_os = "windows")]
mod winhttp_client {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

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
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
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
        let ua = to_wide("TikTok LIVE Studio/1.41.2");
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

        let host_w = to_wide(&host);
        let conn = unsafe {
            let h = WinHttpConnect(session.0, host_w.as_ptr(), port, 0);
            if h.is_null() {
                return Err(format!("WinHttpConnect failed for {host}:{port}"));
            }
            OwnedHandle(h)
        };

        let verb_w = to_wide("GET");
        let path_w = to_wide(&path);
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
            let hdr = to_wide(&format!("Range: bytes={start}-{end_inc}\r\n"));
            unsafe {
                let _ = WinHttpAddRequestHeaders(
                    req.0,
                    hdr.as_ptr(),
                    u32::MAX,
                    WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
                );
            }
        }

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
            if unsafe { WinHttpQueryDataAvailable(req.0, &mut avail) } == 0 {
                return Err("WinHttpQueryDataAvailable failed".into());
            }
            if avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(scratch.len()) as u32;
            let mut read_now: u32 = 0;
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
                        let update_available = match (
                            installed_version.as_deref().and_then(parse_semver_tuple),
                            parse_semver_tuple(&latest.version),
                        ) {
                            (Some(cur), Some(new_v)) => new_v > cur,
                            (None, Some(_)) => true,
                            _ => false,
                        };
                        return Ok(EngineUpdateCheck {
                            installed_version,
                            latest,
                            update_available,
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

    let mut downloaded_bytes: u64 = 0;
    let mut files_done: usize = 0;
    let mut temp_main_bundle: Option<PathBuf> = None;

    // 3. Stream coalesced HTTP Range batches and inflate only wanted core engine files
    for batch in &batches {
        if cancel.load(Ordering::SeqCst) {
            let _ = std::fs::remove_dir_all(&staging_dir);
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
            let _ = std::fs::remove_dir_all(&staging_dir);
            return Err(format!("TikTok CDN range download failed (HTTP {status})"));
        }

        for &fidx in &batch.file_indices {
            let f = &manifest.files[fidx];
            let entry_abs = manifest.db_abs_base + f.db_offset;
            let rel_off = (entry_abs - batch.abs_start) as usize;
            let raw_len = read_u32_le(&chunk, rel_off)
                .ok_or_else(|| format!("Truncated NSIS entry header for {}", f.rel_path))?;
            let compressed = (raw_len & 0x8000_0000) != 0;
            let payload_len = (raw_len & 0x7FFF_FFFF) as usize;
            let payload = chunk
                .get(rel_off + 4..rel_off + 4 + payload_len)
                .ok_or_else(|| format!("Truncated NSIS payload for {}", f.rel_path))?;
            let file_bytes = if compressed {
                inflate_raw_deflate(payload)
                    .map_err(|e| format!("Failed decompressing {}: {e}", f.rel_path))?
            } else {
                payload.to_vec()
            };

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

    for fname in ["bridge.js", "protocol_core.js"] {
        let src = project_root.join("bridge").join("app").join(fname);
        if !src.is_file() {
            let _ = std::fs::remove_dir_all(&staging_dir);
            return Err(format!("Missing bridge script: {}", src.display()));
        }
        std::fs::copy(&src, app_dst.join(fname))
            .map_err(|e| format!("Failed copying {fname}: {e}"))?;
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
    if old_dir.exists() {
        let _ = std::fs::remove_dir_all(&old_dir);
    }
    ensure_windows_start_menu_shortcut(project_root);

    Ok(release.version.clone())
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
}
