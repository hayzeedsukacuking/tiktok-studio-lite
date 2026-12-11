use crate::obs_model::{
    HardwareCatalog, LayerKind, ObsLayer, SourceCandidate, browser_frame_latest_path,
    is_self_studio_window,
};
use eframe::egui::{Color32, ColorImage};
use image::RgbaImage;
use image::imageops::FilterType;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use studio_core::bridge_client::{DEFAULT_TIKTOK_BASE_DIRS, resolve_tiktok_install_dir};

pub const MAX_PREVIEW_DIM: f32 = 1920.0;
const MAX_ICO_BYTES: u64 = 4 * 1024 * 1024;
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

#[derive(Debug, Clone)]
pub struct OfficialBrandIcon {
    pub ico_path: PathBuf,
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub fn enable_per_monitor_dpi_awareness() {
    #[cfg(target_os = "windows")]
    win32_gdi::enable_process_dpi_awareness();
}

pub fn attach_parent_console_if_needed() {
    #[cfg(target_os = "windows")]
    win32_gdi::attach_parent_console_if_needed();
}

/// Advises Windows to trim unused pages from this process working set after dropping preview buffers.
pub fn trim_process_working_set() {
    #[cfg(target_os = "windows")]
    win32_gdi::trim_process_working_set();
}

/// Keeps Windows multimedia scheduler at 1ms resolution for low-jitter audio & frame pacing.
/// Automatically restores the default timer period on Drop.
pub struct WinMultimediaTimerGuard {
    #[cfg(target_os = "windows")]
    active: bool,
}

impl WinMultimediaTimerGuard {
    pub fn acquire_1ms() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self {
                active: win32_gdi::begin_1ms_timer_period(),
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            Self {}
        }
    }

    #[cfg(test)]
    pub fn is_active(&self) -> bool {
        #[cfg(target_os = "windows")]
        {
            self.active
        }
        #[cfg(not(target_os = "windows"))]
        {
            false
        }
    }
}

impl Drop for WinMultimediaTimerGuard {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        if self.active {
            win32_gdi::end_1ms_timer_period();
            self.active = false;
        }
    }
}

/// Disables Windows 11 Efficiency Mode (EcoQoS) and background timer throttling on this process
/// so multi-monitor streaming UI & audio stay smooth on Intel hybrid P/E-core CPUs when unfocused.
pub fn disable_current_process_eco_qos() -> bool {
    #[cfg(target_os = "windows")]
    {
        win32_gdi::disable_current_process_eco_qos()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Disables Windows 11 EcoQoS and elevates scheduling priority to AboveNormal on owned child
/// media processes (headless bridge & MediaSDK_Server.exe). Returns count of updated PIDs.
pub fn optimize_media_child_processes(pids: &[u32]) -> usize {
    #[cfg(target_os = "windows")]
    {
        win32_gdi::optimize_media_child_processes(pids)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = pids;
        0
    }
}

/// Lowers the calling background preview worker thread below Normal so local UI preview
/// capture never competes with MediaSDK audio/NVENC or an active 3D game.
pub fn set_current_thread_below_normal() {
    #[cfg(target_os = "windows")]
    win32_gdi::set_current_thread_below_normal();
}

/// Augments MediaSDK's enumerated Game & Window lists with direct Win32 `EnumWindows`
/// discovery (matching OBS Studio) so newly opened, minimized, borderless, or non-whitelisted
/// games and apps are always selectable.
pub fn augment_catalog_with_win32_windows(cat: &mut HardwareCatalog) {
    #[cfg(target_os = "windows")]
    {
        let discovered = win32_gdi::enumerate_live_desktop_windows();
        let mut seen_game_hwnds: HashSet<String> = cat
            .games
            .iter()
            .filter_map(|c| {
                c.payload["hwnd"]
                    .as_str()
                    .map(str::to_string)
                    .or_else(|| c.payload["hwnd"].as_u64().map(|n| n.to_string()))
            })
            .collect();
        let mut seen_win_hwnds: HashSet<String> = cat
            .windows
            .iter()
            .filter_map(|c| {
                c.payload["hwnd"]
                    .as_str()
                    .map(str::to_string)
                    .or_else(|| c.payload["hwnd"].as_u64().map(|n| n.to_string()))
            })
            .collect();

        for w in discovered {
            if is_self_studio_window(&w.title, &w.exe_name) {
                continue;
            }
            let hwnd_str = w.hwnd.to_string();
            let label = if w.exe_name.is_empty() {
                w.title.clone()
            } else {
                format!("[{}] {}", w.exe_name, w.title)
            };
            let payload = json!({
                "hwnd": hwnd_str,
                "titleName": w.title,
                "executeName": w.exe_name,
                "className": w.class_name,
                "pid": w.pid,
                "processId": w.pid,
                "windowSize": { "x": w.width, "y": w.height },
            });
            if seen_win_hwnds.insert(hwnd_str.clone()) {
                cat.windows.push(SourceCandidate {
                    kind: LayerKind::Window,
                    key: format!("win_{hwnd_str}"),
                    label: label.clone(),
                    source_width: (w.width as f32).max(64.0),
                    source_height: (w.height as f32).max(64.0),
                    payload: payload.clone(),
                });
            }
            if seen_game_hwnds.insert(hwnd_str.clone()) {
                cat.games.push(SourceCandidate {
                    kind: LayerKind::Game,
                    key: format!("game_{hwnd_str}"),
                    label,
                    source_width: (w.width as f32).max(64.0),
                    source_height: (w.height as f32).max(64.0),
                    payload,
                });
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = cat;
    }
}

/// Decodes the highest-resolution PNG entry from a Windows .ico container.
pub fn decode_ico_best_rgba(ico_bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    if ico_bytes.len() < 6 {
        return None;
    }
    let reserved = u16::from_le_bytes([ico_bytes[0], ico_bytes[1]]);
    let icon_type = u16::from_le_bytes([ico_bytes[2], ico_bytes[3]]);
    let count = u16::from_le_bytes([ico_bytes[4], ico_bytes[5]]) as usize;
    if reserved != 0 || icon_type != 1 || count == 0 {
        return None;
    }
    let capped = count.min(64);
    let mut best: Option<(u32, u16, &[u8])> = None;
    for i in 0..capped {
        let off = 6 + i * 16;
        let Some(entry) = ico_bytes.get(off..off + 16) else {
            break;
        };
        let w = if entry[0] == 0 { 256 } else { entry[0] as u32 };
        let h = if entry[1] == 0 { 256 } else { entry[1] as u32 };
        let bpp = u16::from_le_bytes([entry[6], entry[7]]);
        let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let data_off = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        if size < PNG_SIGNATURE.len() {
            continue;
        }
        let Some(end) = data_off.checked_add(size) else {
            continue;
        };
        let Some(slice) = ico_bytes.get(data_off..end) else {
            continue;
        };
        if slice.get(..8) != Some(&PNG_SIGNATURE) {
            continue;
        }
        let rank = (w.max(h), bpp);
        let replace = best.is_none_or(|(bw, bbpp, _)| rank > (bw, bbpp));
        if replace {
            best = Some((rank.0, rank.1, slice));
        }
    }
    let (_, _, png_slice) = best?;
    let rgba = image::load_from_memory(png_slice).ok()?.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    if w == 0 || h == 0 || w > 1024 || h > 1024 {
        return None;
    }
    Some((rgba.into_raw(), w, h))
}

pub fn resolve_official_tiktok_icon_path(project_root: &Path) -> Option<PathBuf> {
    let rel = Path::new("resources")
        .join("app")
        .join("assets")
        .join("icon.ico");
    let mut candidates = Vec::new();
    candidates.push(project_root.join(".runtime").join(&rel));
    if let Ok(install_dir) = resolve_tiktok_install_dir() {
        candidates.push(install_dir.join(&rel));
    }

    for base in DEFAULT_TIKTOK_BASE_DIRS {
        if let Ok(entries) = std::fs::read_dir(base) {
            let mut versions: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            versions.sort();
            versions.reverse();
            for dir in versions {
                candidates.push(dir.join(&rel));
            }
        }
    }

    candidates.into_iter().find(|p| p.is_file())
}

pub fn load_official_tiktok_icon(project_root: &Path) -> Option<OfficialBrandIcon> {
    let ico_path = resolve_official_tiktok_icon_path(project_root)?;
    let meta = std::fs::metadata(&ico_path).ok()?;
    if meta.len() == 0 || meta.len() > MAX_ICO_BYTES {
        return None;
    }
    let bytes = std::fs::read(&ico_path).ok()?;
    let (rgba, width, height) = decode_ico_best_rgba(&bytes)?;
    Some(OfficialBrandIcon {
        ico_path,
        rgba,
        width,
        height,
    })
}

pub struct OwnedWin32WindowIcons {
    #[cfg(target_os = "windows")]
    inner: win32_gdi::OwnedIconPair,
}

impl OwnedWin32WindowIcons {
    pub fn load_from_ico(ico_path: &Path) -> Option<Self> {
        #[cfg(target_os = "windows")]
        {
            let inner = win32_gdi::OwnedIconPair::load_from_ico(ico_path)?;
            Some(Self { inner })
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = ico_path;
            None
        }
    }

    pub fn apply_to_window_titled(&self, title: &str) -> bool {
        #[cfg(target_os = "windows")]
        {
            self.inner.apply_to_window_titled(title)
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = title;
            false
        }
    }
}

/// Unique dark obsidian RGB key color used when Pop-Out Live Feed "Clear BG" is enabled.
pub const POPOUT_COLORKEY_RGB: [u8; 3] = [8, 9, 12];

/// Applies or clears Win32 DWM layered window transparency (`WS_EX_LAYERED` + `LWA_ALPHA` /
/// `LWA_COLORKEY`) on a window of the current process matching `title`.
pub fn apply_window_transparency_titled(
    title: &str,
    enabled: bool,
    opacity_pct: u8,
    clear_bg: bool,
) -> bool {
    #[cfg(target_os = "windows")]
    {
        win32_gdi::apply_window_transparency_titled(title, enabled, opacity_pct, clear_bg)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (title, enabled, opacity_pct, clear_bg);
        false
    }
}

pub fn decode_image_bytes_to_color_image(bytes: &[u8]) -> Option<ColorImage> {
    let dyn_img = image::load_from_memory(bytes).ok()?;
    let rgba = dyn_img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

pub fn decode_avatar_bytes_to_color_image(bytes: &[u8]) -> Option<ColorImage> {
    let dyn_img = image::load_from_memory(bytes).ok()?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    if w == 0 || h == 0 {
        return None;
    }
    let side = w.min(h);
    let square = if w != h {
        let x0 = (w - side) / 2;
        let y0 = (h - side) / 2;
        image::imageops::crop_imm(&rgba, x0, y0, side, side).to_image()
    } else {
        rgba
    };
    let final_img = if square.width() > 64 {
        image::imageops::resize(&square, 64, 64, FilterType::Triangle)
    } else {
        square
    };
    let size = [final_img.width() as usize, final_img.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, final_img.as_raw()))
}

pub fn load_image_file_to_color_image(
    path: &Path,
    _target_phys_size: Option<(u32, u32)>,
) -> Option<ColorImage> {
    let bytes = std::fs::read(path).ok()?;
    let dyn_img = image::load_from_memory(&bytes).ok()?;
    let rgba = dyn_img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

pub fn rects_overlap_meaningfully(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    let left = a.0.max(b.0);
    let top = a.1.max(b.1);
    let right = a.2.min(b.2);
    let bottom = a.3.min(b.3);
    (right - left) >= 8 && (bottom - top) >= 8
}

pub fn map_source_rect_for_dc_dpi(
    src_rect: (i32, i32, i32, i32),
    dc_res: (i32, i32),
    desktop_res: (i32, i32),
) -> (i32, i32, i32, i32) {
    let (src_x, src_y, src_w, src_h) = src_rect;
    let (horz_res, vert_res) = dc_res;
    let (desktop_horz_res, desktop_vert_res) = desktop_res;
    if horz_res > 0
        && vert_res > 0
        && desktop_horz_res > 0
        && desktop_vert_res > 0
        && (horz_res != desktop_horz_res || vert_res != desktop_vert_res)
    {
        let sx = (horz_res as f64) / (desktop_horz_res as f64);
        let sy = (vert_res as f64) / (desktop_vert_res as f64);
        let mapped_x = ((src_x as f64) * sx).round() as i32;
        let mapped_y = ((src_y as f64) * sy).round() as i32;
        let mapped_w = (((src_w as f64) * sx).round() as i32).max(1);
        let mapped_h = (((src_h as f64) * sy).round() as i32).max(1);
        (mapped_x, mapped_y, mapped_w, mapped_h)
    } else {
        (src_x, src_y, src_w, src_h)
    }
}

pub fn compute_cropped_source_rect(
    buf_w: i32,
    buf_h: i32,
    layer_src_w: f32,
    layer_src_h: f32,
    crop: (f32, f32, f32, f32),
) -> (i32, i32, i32, i32) {
    let bw = buf_w.max(1);
    let bh = buf_h.max(1);
    let sx = if layer_src_w.is_finite() && layer_src_w > 1.0 {
        (bw as f32) / layer_src_w
    } else {
        1.0
    };
    let sy = if layer_src_h.is_finite() && layer_src_h > 1.0 {
        (bh as f32) / layer_src_h
    } else {
        1.0
    };
    let cl = (crop.0.max(0.0) * sx).round() as i32;
    let ct = (crop.1.max(0.0) * sy).round() as i32;
    let cr = (crop.2.max(0.0) * sx).round() as i32;
    let cb = (crop.3.max(0.0) * sy).round() as i32;
    let x = cl.clamp(0, bw - 1);
    let y = ct.clamp(0, bh - 1);
    let w = (bw - x - cr.max(0)).max(1).min(bw - x);
    let h = (bh - y - cb.max(0)).max(1).min(bh - y);
    (x, y, w, h)
}

pub fn is_valid_print_window_bgra(bgra: &[u8], width: usize, height: usize) -> bool {
    let Some(expected_len) = width.checked_mul(height).and_then(|px| px.checked_mul(4)) else {
        return false;
    };
    if width == 0 || height == 0 || bgra.len() < expected_len {
        return false;
    }
    if !bgra[..expected_len].iter().any(|&b| b != 0) {
        return false;
    }

    let x_start = (width * 15 / 100).min(width.saturating_sub(1));
    let x_end = (width * 85 / 100).max(x_start + 1).min(width);
    let y_start = (height * 15 / 100).min(height.saturating_sub(1));
    let y_end = (height * 85 / 100).max(y_start + 1).min(height);

    let step_x = ((x_end - x_start) / 48).max(1);
    let step_y = ((y_end - y_start) / 48).max(1);

    let mut total_sampled = 0usize;
    let mut white_sampled = 0usize;
    let mut y = y_start;
    while y < y_end {
        let row_offset = y * width;
        let mut x = x_start;
        while x < x_end {
            let idx = (row_offset + x) * 4;
            let b = bgra[idx];
            let g = bgra[idx + 1];
            let r = bgra[idx + 2];
            total_sampled += 1;
            if r >= 252 && g >= 252 && b >= 252 {
                white_sampled += 1;
            }
            x += step_x;
        }
        y += step_y;
    }

    !(total_sampled > 0 && (white_sampled as f64) / (total_sampled as f64) > 0.97)
}

pub struct LocalPreviewResult {
    pub image: ColorImage,
    pub needs_mediasdk_fallback: bool,
}

type ResizedImageKey = (String, u32, u32, (i32, i32, i32, i32));
pub type CachedAlphaBounds = (u32, u32, u32, u32, u32, u32);

#[derive(Default)]
pub struct PreviewImageCache {
    originals: HashMap<String, RgbaImage>,
    file_meta: HashMap<String, (Option<std::time::SystemTime>, u64)>,
    content_bounds: HashMap<String, Option<CachedAlphaBounds>>,
    resized: HashMap<ResizedImageKey, RgbaImage>,
    #[cfg(target_os = "windows")]
    gdi_primary: win32_gdi::GdiScratchDib,
    #[cfg(target_os = "windows")]
    gdi_window_full: win32_gdi::GdiScratchDib,
}

/// Computes the tight non-transparent bounding box `(min_x, min_y, max_x_excl, max_y_excl)` of an
/// RGBA image, ignoring pixels whose alpha is below `min_alpha`.
pub fn compute_image_alpha_bounds(img: &RgbaImage, min_alpha: u8) -> Option<(u32, u32, u32, u32)> {
    let w = img.width();
    let h = img.height();
    if w < 32 || h < 32 {
        return None;
    }
    let raw = img.as_raw();
    let stride = (w as usize) * 4;
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;

    for (y, row) in raw.chunks_exact(stride).enumerate() {
        let mut row_min_x = w;
        let mut row_max_x = 0u32;
        for (x, px) in row.as_chunks::<4>().0.iter().enumerate() {
            if px[3] >= min_alpha {
                let xu = x as u32;
                if xu < row_min_x {
                    row_min_x = xu;
                }
                row_max_x = xu + 1;
            }
        }
        if row_max_x > row_min_x {
            let yu = y as u32;
            if yu < min_y {
                min_y = yu;
            }
            max_y = yu + 1;
            if row_min_x < min_x {
                min_x = row_min_x;
            }
            if row_max_x > max_x {
                max_x = row_max_x;
            }
        }
    }

    if max_x > min_x && max_y > min_y {
        Some((min_x, min_y, max_x, max_y))
    } else {
        None
    }
}

impl PreviewImageCache {
    #[cfg(test)]
    pub fn put_original(&mut self, key: String, image: RgbaImage) {
        self.resized.retain(|(k, _, _, _), _| k != &key);
        self.file_meta.remove(&key);
        self.content_bounds.remove(&key);
        self.originals.insert(key, image);
    }

    pub fn invalidate_path(&mut self, path: &str) {
        self.originals.remove(path);
        self.file_meta.remove(path);
        self.content_bounds.remove(path);
        self.resized.retain(|(k, _, _, _), _| k != path);
    }

    /// Drops cached decoded images and reusable GDI scratch surfaces to reclaim RAM immediately.
    pub fn trim_memory(&mut self) {
        self.originals.clear();
        self.originals.shrink_to_fit();
        self.file_meta.clear();
        self.content_bounds.clear();
        self.content_bounds.shrink_to_fit();
        self.resized.clear();
        self.resized.shrink_to_fit();
        #[cfg(target_os = "windows")]
        {
            self.gdi_primary.release();
            self.gdi_window_full.release();
        }
    }

    fn ensure_original_loaded(&mut self, path: &str) -> bool {
        if path.is_empty() {
            return false;
        }
        // Reload automatically when dynamic frame files (e.g. Browser Source latest PNG) change on disk.
        if let Ok(meta) = std::fs::metadata(path) {
            let sig = (meta.modified().ok(), meta.len());
            if self.file_meta.get(path) != Some(&sig) {
                self.originals.remove(path);
                self.content_bounds.remove(path);
                self.resized.retain(|(k, _, _, _), _| k != path);
                self.file_meta.insert(path.to_string(), sig);
            }
        }
        if !self.originals.contains_key(path) {
            let Ok(bytes) = std::fs::read(path) else {
                return false;
            };
            let Ok(decoded) = image::load_from_memory(&bytes) else {
                return false;
            };
            if self.originals.len() >= 12 {
                self.originals.clear();
                self.content_bounds.clear();
            }
            self.originals.insert(path.to_string(), decoded.to_rgba8());
        }
        self.originals.contains_key(path)
    }

    /// Returns cached `(img_w, img_h, min_x, min_y, max_x, max_y)` for the visible non-transparent
    /// pixels of an image on disk, recomputing only when the file changes.
    pub fn visible_content_bounds(&mut self, path: &str) -> Option<CachedAlphaBounds> {
        if !self.ensure_original_loaded(path) {
            return None;
        }
        if !self.content_bounds.contains_key(path) {
            let computed = self.originals.get(path).and_then(|img| {
                compute_image_alpha_bounds(img, 12)
                    .map(|(x0, y0, x1, y1)| (img.width(), img.height(), x0, y0, x1, y1))
            });
            self.content_bounds.insert(path.to_string(), computed);
        }
        self.content_bounds.get(path).copied().flatten()
    }

    pub fn get_or_resize_filtered(
        &mut self,
        path: &str,
        dst_w: u32,
        dst_h: u32,
        layer_src: (f32, f32),
        crop: (f32, f32, f32, f32),
        fast_scale: bool,
    ) -> Option<&RgbaImage> {
        if path.is_empty() || dst_w == 0 || dst_h == 0 || !self.ensure_original_loaded(path) {
            return None;
        }
        let orig = self.originals.get(path)?;
        let src_rect = compute_cropped_source_rect(
            orig.width() as i32,
            orig.height() as i32,
            layer_src.0,
            layer_src.1,
            crop,
        );
        let cache_key = (path.to_string(), dst_w, dst_h, src_rect);
        if !self.resized.contains_key(&cache_key) {
            let filter = if fast_scale {
                FilterType::Triangle
            } else {
                FilterType::CatmullRom
            };
            let (cx, cy, cw, ch) = src_rect;
            let is_full =
                cx == 0 && cy == 0 && cw == orig.width() as i32 && ch == orig.height() as i32;
            let prepared = if is_full {
                if orig.width() == dst_w && orig.height() == dst_h {
                    orig.clone()
                } else {
                    image::imageops::resize(orig, dst_w, dst_h, filter)
                }
            } else {
                let cropped =
                    image::imageops::crop_imm(orig, cx as u32, cy as u32, cw as u32, ch as u32)
                        .to_image();
                if cropped.width() == dst_w && cropped.height() == dst_h {
                    cropped
                } else {
                    image::imageops::resize(&cropped, dst_w, dst_h, filter)
                }
            };
            if self.resized.len() >= 16 {
                self.resized.clear();
            }
            self.resized.insert(cache_key.clone(), prepared);
        }
        self.resized.get(&cache_key)
    }

    #[cfg(test)]
    pub fn resized_entry_count(&self) -> usize {
        self.resized.len()
    }
}

#[cfg(target_os = "windows")]
mod win32_gdi {
    use std::ffi::c_void;
    use std::ptr;

    type Hwnd = isize;
    type Hdc = isize;
    type Hbitmap = isize;
    type HgdioBJ = isize;
    type DpiContext = isize;
    type Bool = i32;

    const BI_RGB: u32 = 0;
    const DIB_RGB_COLORS: u32 = 0;
    const SRCCOPY: u32 = 0x00CC_0020;
    const COLORONCOLOR: i32 = 3;
    const HALFTONE: i32 = 4;
    const PROCESS_SET_INFORMATION: u32 = 0x0200;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
    const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
    const WS_EX_LAYERED: u32 = 0x0008_0000;
    const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
    const DWMWA_CLOAKED: u32 = 14;
    const GW_HWNDPREV: u32 = 3;
    const PROCESS_INFORMATION_CLASS_POWER_THROTTLING: i32 = 4;
    const PROCESS_POWER_THROTTLING_CURRENT_VERSION: u32 = 1;
    const PROCESS_POWER_THROTTLING_EXECUTION_SPEED: u32 = 0x0000_0001;
    const PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION: u32 = 0x0000_0004;
    const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;
    const TIMERR_NOERROR: u32 = 0;
    const HORZRES: i32 = 8;
    const VERTRES: i32 = 10;
    const DESKTOPVERTRES: i32 = 117;
    const DESKTOPHORZRES: i32 = 118;
    const PW_CLIENTONLY: u32 = 0x0000_0001;
    const PW_RENDERFULLCONTENT: u32 = 0x0000_0002;
    const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: DpiContext = -4;
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;
    const FILE_TYPE_UNKNOWN: u32 = 0;
    const IMAGE_ICON: u32 = 1;
    const LR_LOADFROMFILE: u32 = 0x0010;
    const WM_SETICON: u32 = 0x0080;
    const ICON_SMALL: usize = 0;
    const ICON_BIG: usize = 1;
    const SM_CXICON: i32 = 11;
    const SM_CYICON: i32 = 12;
    const SM_CXSMICON: i32 = 49;
    const SM_CYSMICON: i32 = 50;
    const GW_OWNER: u32 = 4;

    #[repr(C)]
    #[derive(Default)]
    struct WinRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct WinPoint {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        bmi_header: BitmapInfoHeader,
        bmi_colors: [u32; 1],
    }

    #[repr(C)]
    struct ProcessPowerThrottlingState {
        version: u32,
        control_mask: u32,
        state_mask: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(dw_process_id: u32) -> Bool;
        fn GetStdHandle(n_std_handle: u32) -> isize;
        fn GetFileType(h_file: isize) -> u32;
        fn GetCurrentProcessId() -> u32;
        fn GetCurrentProcess() -> isize;
        fn GetCurrentThread() -> isize;
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: Bool, dw_process_id: u32)
        -> isize;
        fn QueryFullProcessImageNameW(
            h_process: isize,
            dw_flags: u32,
            lp_exe_name: *mut u16,
            lpdw_size: *mut u32,
        ) -> Bool;
        fn SetPriorityClass(h_process: isize, dw_priority_class: u32) -> Bool;
        fn SetThreadPriority(h_thread: isize, n_priority: i32) -> Bool;
        fn SetProcessInformation(
            h_process: isize,
            process_information_class: i32,
            process_information: *const c_void,
            process_information_size: u32,
        ) -> Bool;
        fn SetProcessWorkingSetSizeEx(
            h_process: isize,
            dw_minimum_working_set_size: usize,
            dw_maximum_working_set_size: usize,
            flags: u32,
        ) -> Bool;
    }

    #[link(name = "winmm")]
    unsafe extern "system" {
        fn timeBeginPeriod(u_period: u32) -> u32;
        fn timeEndPeriod(u_period: u32) -> u32;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmGetWindowAttribute(
            hwnd: Hwnd,
            dw_attribute: u32,
            pv_attribute: *mut c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetDC(hwnd: Hwnd) -> Hdc;
        fn ReleaseDC(hwnd: Hwnd, hdc: Hdc) -> i32;
        fn IsWindow(hwnd: Hwnd) -> Bool;
        fn IsWindowVisible(hwnd: Hwnd) -> Bool;
        fn IsIconic(hwnd: Hwnd) -> Bool;
        fn GetClientRect(hwnd: Hwnd, rect: *mut WinRect) -> Bool;
        fn ClientToScreen(hwnd: Hwnd, pt: *mut WinPoint) -> Bool;
        fn PrintWindow(hwnd: Hwnd, hdc_blt: Hdc, flags: u32) -> Bool;
        fn SetProcessDpiAwarenessContext(value: DpiContext) -> Bool;
        fn SetThreadDpiAwarenessContext(dpi_context: DpiContext) -> DpiContext;
        fn LoadImageW(
            hinst: isize,
            name: *const u16,
            img_type: u32,
            cx: i32,
            cy: i32,
            fu_load: u32,
        ) -> isize;
        fn DestroyIcon(hicon: isize) -> Bool;
        fn GetSystemMetrics(n_index: i32) -> i32;
        fn SendMessageW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn EnumWindows(
            lp_enum_func: unsafe extern "system" fn(Hwnd, isize) -> Bool,
            lparam: isize,
        ) -> Bool;
        fn GetWindowThreadProcessId(hwnd: Hwnd, lpdw_process_id: *mut u32) -> u32;
        fn GetWindow(hwnd: Hwnd, u_cmd: u32) -> Hwnd;
        fn GetWindowTextW(hwnd: Hwnd, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn GetClassNameW(hwnd: Hwnd, lp_class_name: *mut u16, n_max_count: i32) -> i32;
        fn GetWindowLongW(hwnd: Hwnd, n_index: i32) -> i32;
        fn SetWindowLongW(hwnd: Hwnd, n_index: i32, dw_new_long: i32) -> i32;
        fn SetLayeredWindowAttributes(hwnd: Hwnd, cr_key: u32, b_alpha: u8, dw_flags: u32) -> Bool;
        fn GetWindowRect(hwnd: Hwnd, lp_rect: *mut WinRect) -> Bool;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
        fn DeleteDC(hdc: Hdc) -> Bool;
        fn GetDeviceCaps(hdc: Hdc, index: i32) -> i32;
        fn CreateDIBSection(
            hdc: Hdc,
            pbmi: *const BitmapInfo,
            usage: u32,
            ppv_bits: *mut *mut u8,
            hsection: *mut c_void,
            offset: u32,
        ) -> Hbitmap;
        fn SelectObject(hdc: Hdc, h: HgdioBJ) -> HgdioBJ;
        fn DeleteObject(ho: HgdioBJ) -> Bool;
        fn SetStretchBltMode(hdc: Hdc, mode: i32) -> i32;
        fn SetBrushOrgEx(hdc: Hdc, x: i32, y: i32, lppt: *mut WinPoint) -> Bool;
        fn BitBlt(
            hdc_dest: Hdc,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            hdc_src: Hdc,
            x1: i32,
            y1: i32,
            rop: u32,
        ) -> Bool;
        fn StretchBlt(
            hdc_dest: Hdc,
            x_dest: i32,
            y_dest: i32,
            w_dest: i32,
            h_dest: i32,
            hdc_src: Hdc,
            x_src: i32,
            y_src: i32,
            w_src: i32,
            h_src: i32,
            rop: u32,
        ) -> Bool;
    }

    struct ScreenDcGuard(Hdc);
    impl ScreenDcGuard {
        fn acquire() -> Option<Self> {
            // SAFETY: `GetDC(0)` acquires the desktop display DC or returns 0; non-zero handles
            // are released exactly once via `ReleaseDC(0, self.0)` in `Drop`.
            let hdc = unsafe { GetDC(0) };
            (hdc != 0).then_some(Self(hdc))
        }
    }
    impl Drop for ScreenDcGuard {
        fn drop(&mut self) {
            // SAFETY: `self.0` is a valid screen DC returned by `GetDC(0)` and not yet released.
            unsafe {
                ReleaseDC(0, self.0);
            }
        }
    }

    pub fn enable_process_dpi_awareness() {
        // SAFETY: `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` is a documented Win32 pseudo-handle
        // constant; calling `SetProcessDpiAwarenessContext` at startup has no pointer preconditions.
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
    }

    pub fn attach_parent_console_if_needed() {
        // SAFETY: `STD_OUTPUT_HANDLE` and `ATTACH_PARENT_PROCESS` are constant Win32 sentinels;
        // `GetFileType` is only called after ruling out `0` and `INVALID_HANDLE_VALUE` (`-1`).
        unsafe {
            let stdout = GetStdHandle(STD_OUTPUT_HANDLE);
            if stdout == 0 || stdout == -1 || GetFileType(stdout) == FILE_TYPE_UNKNOWN {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }

    pub struct OwnedIconPair {
        small: isize,
        big: isize,
    }

    impl OwnedIconPair {
        pub fn load_from_ico(ico_path: &std::path::Path) -> Option<Self> {
            let wide = studio_core::win32_util::wide_null_path(ico_path);
            // SAFETY: `wide` is NUL-terminated UTF-16; `LoadImageW(..., LR_LOADFROMFILE)` with a
            // null module handle returns owned `HICON` handles that `Drop` releases via `DestroyIcon`.
            unsafe {
                let sm_w = GetSystemMetrics(SM_CXSMICON).max(16);
                let sm_h = GetSystemMetrics(SM_CYSMICON).max(16);
                let bg_w = GetSystemMetrics(SM_CXICON).max(256);
                let bg_h = GetSystemMetrics(SM_CYICON).max(256);
                let small = LoadImageW(0, wide.as_ptr(), IMAGE_ICON, sm_w, sm_h, LR_LOADFROMFILE);
                let big = LoadImageW(0, wide.as_ptr(), IMAGE_ICON, bg_w, bg_h, LR_LOADFROMFILE);
                if small == 0 && big == 0 {
                    return None;
                }
                Some(Self { small, big })
            }
        }

        pub fn apply_to_window_titled(&self, title: &str) -> bool {
            use std::os::windows::ffi::OsStrExt;
            struct ApplyCtx {
                pid: u32,
                small: isize,
                big: isize,
                expected_title: Vec<u16>,
                applied: usize,
            }

            unsafe extern "system" fn enum_proc(hwnd: Hwnd, lparam: isize) -> Bool {
                // SAFETY: `EnumWindows` invokes `enum_proc` synchronously on the caller's thread
                // with `lparam` pointing to the live stack `ApplyCtx` in `apply_to_window_titled`.
                // `buf` has capacity 256 UTF-16 code units matching the count passed to `GetWindowTextW`.
                unsafe {
                    let ctx = &mut *(lparam as *mut ApplyCtx);
                    let mut win_pid: u32 = 0;
                    GetWindowThreadProcessId(hwnd, &mut win_pid);
                    if win_pid == ctx.pid
                        && IsWindowVisible(hwnd) != 0
                        && GetWindow(hwnd, GW_OWNER) == 0
                    {
                        let mut buf = [0u16; 256];
                        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
                        if len > 0 && buf[..len as usize] == ctx.expected_title[..] {
                            if ctx.small != 0 {
                                SendMessageW(hwnd, WM_SETICON, ICON_SMALL, ctx.small);
                            }
                            if ctx.big != 0 {
                                SendMessageW(hwnd, WM_SETICON, ICON_BIG, ctx.big);
                            }
                            ctx.applied += 1;
                        }
                    }
                    1
                }
            }

            let expected_title: Vec<u16> = std::ffi::OsStr::new(title).encode_wide().collect();
            // SAFETY: `ctx` stays alive on this stack frame for the entire synchronous `EnumWindows`
            // traversal, and `self.small`/`self.big` remain valid `HICON` handles while `&self` lives.
            unsafe {
                let mut ctx = ApplyCtx {
                    pid: GetCurrentProcessId(),
                    small: self.small,
                    big: self.big,
                    expected_title,
                    applied: 0,
                };
                EnumWindows(enum_proc, (&mut ctx as *mut ApplyCtx) as isize);
                ctx.applied > 0
            }
        }
    }

    pub fn apply_window_transparency_titled(
        title: &str,
        enabled: bool,
        opacity_pct: u8,
        clear_bg: bool,
    ) -> bool {
        use std::os::windows::ffi::OsStrExt;
        const GWL_EXSTYLE_IDX: i32 = -20;
        const WS_EX_LAYERED_BIT: i32 = 0x0008_0000;
        const LWA_COLORKEY: u32 = 0x0000_0001;
        const LWA_ALPHA: u32 = 0x0000_0002;

        struct LayerCtx {
            pid: u32,
            expected_title: Vec<u16>,
            active: bool,
            alpha: u8,
            clear_bg: bool,
            applied: usize,
        }

        unsafe extern "system" fn enum_proc(hwnd: Hwnd, lparam: isize) -> Bool {
            // SAFETY: `EnumWindows` invokes `enum_proc` synchronously with `lparam` pointing to the
            // live stack `LayerCtx`; `buf` has 256 UTF-16 code units for `GetWindowTextW`, and
            // layered-window calls only target visible top-level HWNDs owned by this process.
            unsafe {
                let ctx = &mut *(lparam as *mut LayerCtx);
                let mut win_pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, &mut win_pid);
                if win_pid == ctx.pid && IsWindowVisible(hwnd) != 0 {
                    let mut buf = [0u16; 256];
                    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
                    if len > 0 && buf[..len as usize] == ctx.expected_title[..] {
                        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE_IDX);
                        if ctx.active {
                            if (ex & WS_EX_LAYERED_BIT) == 0 {
                                SetWindowLongW(hwnd, GWL_EXSTYLE_IDX, ex | WS_EX_LAYERED_BIT);
                            }
                            let [r, g, b] = super::POPOUT_COLORKEY_RGB;
                            let cr_key = (r as u32) | ((g as u32) << 8) | ((b as u32) << 16);
                            let flags = LWA_ALPHA | if ctx.clear_bg { LWA_COLORKEY } else { 0 };
                            SetLayeredWindowAttributes(hwnd, cr_key, ctx.alpha, flags);
                        } else if (ex & WS_EX_LAYERED_BIT) != 0 {
                            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
                            SetWindowLongW(hwnd, GWL_EXSTYLE_IDX, ex & !WS_EX_LAYERED_BIT);
                        }
                        ctx.applied += 1;
                    }
                }
                1
            }
        }

        let clamped_pct = opacity_pct.clamp(25, 100);
        let active = enabled && (clamped_pct < 100 || clear_bg);
        let alpha = ((clamped_pct as u32 * 255 + 50) / 100).clamp(64, 255) as u8;
        let expected_title: Vec<u16> = std::ffi::OsStr::new(title).encode_wide().collect();
        // SAFETY: `ctx` lives on the current stack frame for the entire synchronous `EnumWindows` call.
        unsafe {
            let mut ctx = LayerCtx {
                pid: GetCurrentProcessId(),
                expected_title,
                active,
                alpha,
                clear_bg: enabled && clear_bg,
                applied: 0,
            };
            EnumWindows(enum_proc, (&mut ctx as *mut LayerCtx) as isize);
            ctx.applied > 0
        }
    }

    impl Drop for OwnedIconPair {
        fn drop(&mut self) {
            // SAFETY: Non-zero `small`/`big` handles were created by `LoadImageW(..., LR_LOADFROMFILE)`
            // and are destroyed exactly once when `OwnedIconPair` drops.
            unsafe {
                if self.small != 0 {
                    let _ = DestroyIcon(self.small);
                }
                if self.big != 0 {
                    let _ = DestroyIcon(self.big);
                }
            }
        }
    }

    struct ThreadDpiGuard {
        prev: DpiContext,
    }

    impl ThreadDpiGuard {
        fn enter() -> Self {
            // SAFETY: `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` is a documented pseudo-handle
            // constant; `SetThreadDpiAwarenessContext` returns the prior context to restore in `Drop`.
            let prev =
                unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
            Self { prev }
        }
    }

    impl Drop for ThreadDpiGuard {
        fn drop(&mut self) {
            if self.prev != 0 {
                // SAFETY: `self.prev` was returned by `SetThreadDpiAwarenessContext` on this thread.
                unsafe {
                    let _ = SetThreadDpiAwarenessContext(self.prev);
                }
            }
        }
    }

    fn top_down_bmi(width: i32, height: i32) -> BitmapInfo {
        BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: width,
                bi_height: -height,
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: BI_RGB,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            bmi_colors: [0],
        }
    }

    pub fn trim_process_working_set() {
        // SAFETY: `GetCurrentProcess()` returns the current-process pseudo-handle and
        // `(usize::MAX, usize::MAX)` is the documented sentinel telling Windows to trim working set.
        unsafe {
            let _ = SetProcessWorkingSetSizeEx(GetCurrentProcess(), usize::MAX, usize::MAX, 0);
        }
    }

    pub fn begin_1ms_timer_period() -> bool {
        // SAFETY: `timeBeginPeriod(1)` takes a plain integer millisecond resolution with no pointers;
        // matched with `end_1ms_timer_period` via `WinMultimediaTimerGuard`.
        unsafe { timeBeginPeriod(1) == TIMERR_NOERROR }
    }

    pub fn end_1ms_timer_period() {
        // SAFETY: Paired with a successful `begin_1ms_timer_period()` call for the same 1 ms period.
        unsafe {
            let _ = timeEndPeriod(1);
        }
    }

    /// Disables Windows EcoQoS power throttling on `h_proc`.
    ///
    /// # Safety
    /// `h_proc` must be a valid Windows process handle (or `GetCurrentProcess()` pseudo-handle)
    /// granted `PROCESS_SET_INFORMATION`.
    unsafe fn disable_eco_qos_for_handle(h_proc: isize) -> bool {
        let state = ProcessPowerThrottlingState {
            version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            control_mask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
            state_mask: 0,
        };
        // SAFETY: Caller guarantees `h_proc` is a valid process handle; `state` is a valid
        // `#[repr(C)]` `PROCESS_POWER_THROTTLING_STATE` with matching byte size.
        let ok = unsafe {
            SetProcessInformation(
                h_proc,
                PROCESS_INFORMATION_CLASS_POWER_THROTTLING,
                (&state as *const ProcessPowerThrottlingState).cast::<c_void>(),
                std::mem::size_of::<ProcessPowerThrottlingState>() as u32,
            ) != 0
        };
        if ok {
            return true;
        }
        // Fallback for older Windows 10 builds that only recognize EXECUTION_SPEED
        let fallback = ProcessPowerThrottlingState {
            version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            control_mask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            state_mask: 0,
        };
        // SAFETY: Same invariants as above for the fallback `ProcessPowerThrottlingState` struct.
        unsafe {
            SetProcessInformation(
                h_proc,
                PROCESS_INFORMATION_CLASS_POWER_THROTTLING,
                (&fallback as *const ProcessPowerThrottlingState).cast::<c_void>(),
                std::mem::size_of::<ProcessPowerThrottlingState>() as u32,
            ) != 0
        }
    }

    pub fn disable_current_process_eco_qos() -> bool {
        // SAFETY: `GetCurrentProcess()` returns the always-valid current-process pseudo-handle
        // with full `PROCESS_SET_INFORMATION` access to itself.
        unsafe { disable_eco_qos_for_handle(GetCurrentProcess()) }
    }

    pub fn optimize_media_child_processes(pids: &[u32]) -> usize {
        let mut updated = 0usize;
        for &pid in pids {
            if pid == 0 {
                continue;
            }
            // SAFETY: `OpenProcess` returns 0 on failure or an owned process handle with
            // `PROCESS_SET_INFORMATION`, wrapped immediately in `OwnedKernelHandle` for RAII close.
            let Some(handle) = (unsafe {
                studio_core::win32_util::OwnedKernelHandle::from_raw(OpenProcess(
                    PROCESS_SET_INFORMATION,
                    0,
                    pid,
                )
                    as *mut c_void)
            }) else {
                continue;
            };
            let h = handle.as_raw() as isize;
            // SAFETY: `h` is a live process handle opened with `PROCESS_SET_INFORMATION` above.
            let (qos_ok, prio_ok) = unsafe {
                (
                    disable_eco_qos_for_handle(h),
                    SetPriorityClass(h, ABOVE_NORMAL_PRIORITY_CLASS) != 0,
                )
            };
            if qos_ok || prio_ok {
                updated += 1;
            }
        }
        updated
    }

    pub fn set_current_thread_below_normal() {
        // SAFETY: `GetCurrentThread()` returns the current-thread pseudo-handle and
        // `THREAD_PRIORITY_BELOW_NORMAL` is a documented Win32 thread priority constant.
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
    }

    pub struct Win32DesktopWindow {
        pub hwnd: u64,
        pub pid: u32,
        pub title: String,
        pub exe_name: String,
        pub class_name: String,
        pub width: i32,
        pub height: i32,
    }

    fn query_process_exe_basename(pid: u32) -> String {
        if pid == 0 {
            return String::new();
        }
        // SAFETY: `OpenProcess` returns 0 on failure or a valid handle with
        // `PROCESS_QUERY_LIMITED_INFORMATION`, transferred directly to `OwnedKernelHandle`.
        let Some(handle) = (unsafe {
            studio_core::win32_util::OwnedKernelHandle::from_raw(OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                pid,
            ) as *mut c_void)
        }) else {
            return String::new();
        };
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        // SAFETY: `handle` is live with `PROCESS_QUERY_LIMITED_INFORMATION` and `buf` has writable
        // capacity `len` UTF-16 code units; on success Windows writes at most `buf.len()` units.
        let ok = unsafe {
            QueryFullProcessImageNameW(handle.as_raw() as isize, 0, buf.as_mut_ptr(), &mut len)
        };
        if ok == 0 || len == 0 || (len as usize) > buf.len() {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        full.rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .trim()
            .to_string()
    }

    pub fn enumerate_live_desktop_windows() -> Vec<Win32DesktopWindow> {
        struct EnumCtx {
            self_pid: u32,
            out: Vec<Win32DesktopWindow>,
        }

        unsafe extern "system" fn enum_proc(hwnd: Hwnd, lparam: isize) -> Bool {
            // SAFETY: `EnumWindows` calls `enum_proc` synchronously on the caller's thread with
            // `lparam` pointing to the live stack `EnumCtx`. All output buffers (`cloaked`,
            // `title_buf`, `cls_buf`, `rc`) are properly sized and aligned for their Win32 calls.
            unsafe {
                let ctx = &mut *(lparam as *mut EnumCtx);
                if IsWindowVisible(hwnd) == 0 {
                    return 1;
                }
                let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                if (ex_style & WS_EX_TOOLWINDOW) != 0 {
                    return 1;
                }
                let mut cloaked: u32 = 0;
                let hr = DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_CLOAKED,
                    (&mut cloaked as *mut u32).cast::<c_void>(),
                    std::mem::size_of::<u32>() as u32,
                );
                if hr == 0 && cloaked != 0 && IsIconic(hwnd) == 0 {
                    return 1;
                }

                let mut pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid == 0 || pid == ctx.self_pid {
                    return 1;
                }

                let mut title_buf = [0u16; 256];
                let tlen = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
                if tlen <= 0 {
                    return 1;
                }
                let title = String::from_utf16_lossy(&title_buf[..tlen as usize])
                    .trim()
                    .to_string();
                if title.is_empty()
                    || title.eq_ignore_ascii_case("Program Manager")
                    || title.eq_ignore_ascii_case("Windows Input Experience")
                    || title.eq_ignore_ascii_case("Microsoft Text Input Application")
                    || title.eq_ignore_ascii_case("Default IME")
                {
                    return 1;
                }

                let mut cls_buf = [0u16; 128];
                let clen = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
                let class_name = if clen > 0 {
                    String::from_utf16_lossy(&cls_buf[..clen as usize])
                        .trim()
                        .to_string()
                } else {
                    String::new()
                };
                if class_name == "Progman"
                    || class_name == "WorkerW"
                    || class_name == "Shell_TrayWnd"
                    || class_name == "Shell_SecondaryTrayWnd"
                    || class_name == "Windows.UI.Core.CoreWindow"
                {
                    return 1;
                }

                let mut rc = WinRect::default();
                let mut w = 1280;
                let mut h = 720;
                if GetWindowRect(hwnd, &mut rc) != 0 {
                    let rw = rc.right - rc.left;
                    let rh = rc.bottom - rc.top;
                    if rw >= 64 && rh >= 64 {
                        w = rw;
                        h = rh;
                    }
                }
                let exe_name = query_process_exe_basename(pid);
                ctx.out.push(Win32DesktopWindow {
                    hwnd: hwnd as u64,
                    pid,
                    title,
                    exe_name,
                    class_name,
                    width: w,
                    height: h,
                });
                1
            }
        }

        // SAFETY: `GetCurrentProcessId` is a pure Win32 process-ID query with no preconditions.
        let self_pid = unsafe { GetCurrentProcessId() };
        let mut ctx = EnumCtx {
            self_pid,
            out: Vec::new(),
        };
        // SAFETY: `ctx` remains alive on this stack frame for the entire synchronous `EnumWindows`
        // callback sequence.
        unsafe {
            let _ = EnumWindows(enum_proc, (&mut ctx as *mut EnumCtx) as isize);
        }
        ctx.out
    }

    /// Reusable Win32 compatible DC + top-down 32-bit DIB section.
    /// Avoids kernel CreateCompatibleDC/CreateDIBSection/DeleteObject churn on every preview frame.
    pub struct GdiScratchDib {
        mem_dc: Hdc,
        dib: Hbitmap,
        old_obj: HgdioBJ,
        bits: *mut u8,
        width: u32,
        height: u32,
    }

    // SAFETY: GdiScratchDib is only accessed while holding PreviewImageCache's Mutex, and Win32 GDI
    // memory DCs / DIB sections are process-owned handles safe to use across threads under mutual exclusion.
    unsafe impl Send for GdiScratchDib {}

    impl Default for GdiScratchDib {
        fn default() -> Self {
            Self {
                mem_dc: 0,
                dib: 0,
                old_obj: 0,
                bits: ptr::null_mut(),
                width: 0,
                height: 0,
            }
        }
    }

    impl GdiScratchDib {
        pub fn release(&mut self) {
            // SAFETY: Non-zero handles were allocated by `CreateCompatibleDC`/`CreateDIBSection`
            // in `ensure()`. We restore `old_obj` before deleting `dib` and `mem_dc`, then zero
            // every handle so `release()` is idempotent across repeated calls and `Drop`.
            unsafe {
                if self.mem_dc != 0 {
                    if self.old_obj != 0 {
                        SelectObject(self.mem_dc, self.old_obj);
                        self.old_obj = 0;
                    }
                    if self.dib != 0 {
                        DeleteObject(self.dib);
                        self.dib = 0;
                    }
                    DeleteDC(self.mem_dc);
                    self.mem_dc = 0;
                } else if self.dib != 0 {
                    DeleteObject(self.dib);
                    self.dib = 0;
                }
            }
            self.bits = ptr::null_mut();
            self.width = 0;
            self.height = 0;
        }

        fn ensure(
            &mut self,
            screen_dc: Hdc,
            width: u32,
            height: u32,
        ) -> Option<(Hdc, *const u8, usize)> {
            if width == 0 || height == 0 {
                return None;
            }
            if self.mem_dc != 0
                && self.dib != 0
                && !self.bits.is_null()
                && self.width == width
                && self.height == height
            {
                let len = (width as usize)
                    .checked_mul(height as usize)?
                    .checked_mul(4)?;
                return Some((self.mem_dc, self.bits, len));
            }
            self.release();
            // SAFETY: `screen_dc` is a live display DC borrowed from `ScreenDcGuard`; `bmi`
            // describes a positive top-down 32-bpp DIB (`width > 0`, `height > 0`), and on success
            // `bits_ptr` points to `width * height * 4` bytes valid until `self.release()`/`Drop`.
            unsafe {
                let mem_dc = CreateCompatibleDC(screen_dc);
                if mem_dc == 0 {
                    return None;
                }
                let bmi = top_down_bmi(width as i32, height as i32);
                let mut bits_ptr: *mut u8 = ptr::null_mut();
                let dib = CreateDIBSection(
                    screen_dc,
                    &bmi,
                    DIB_RGB_COLORS,
                    &mut bits_ptr,
                    ptr::null_mut(),
                    0,
                );
                if dib == 0 || bits_ptr.is_null() {
                    if dib != 0 {
                        DeleteObject(dib);
                    }
                    DeleteDC(mem_dc);
                    return None;
                }
                let old_obj = SelectObject(mem_dc, dib);
                self.mem_dc = mem_dc;
                self.dib = dib;
                self.old_obj = old_obj;
                self.bits = bits_ptr;
                self.width = width;
                self.height = height;
                let len = (width as usize)
                    .checked_mul(height as usize)?
                    .checked_mul(4)?;
                Some((self.mem_dc, self.bits, len))
            }
        }
    }

    impl Drop for GdiScratchDib {
        fn drop(&mut self) {
            self.release();
        }
    }

    #[cfg(test)]
    fn convert_bgra_to_opaque_rgba(bgra: &[u8]) -> Vec<u8> {
        let mut out = vec![0u8; bgra.len()];
        for (src_px, dst_px) in bgra
            .as_chunks::<4>()
            .0
            .iter()
            .zip(out.as_chunks_mut::<4>().0.iter_mut())
        {
            dst_px[0] = src_px[2];
            dst_px[1] = src_px[1];
            dst_px[2] = src_px[0];
            dst_px[3] = 255;
        }
        out
    }

    /// Copies or scales a rectangle from `src_dc` into `dst.0`.
    ///
    /// # Safety
    /// Both `dst.0` and `src_dc` must be live GDI device contexts valid for the call duration.
    unsafe fn blt_exact_or_scaled(
        dst: (Hdc, i32, i32),
        src_dc: Hdc,
        src_rect: (i32, i32, i32, i32),
        fast_scale: bool,
    ) -> Bool {
        let (dst_dc, dst_w, dst_h) = dst;
        let (src_x, src_y, src_w, src_h) = src_rect;
        // SAFETY: Caller guarantees `dst_dc` and `src_dc` are valid live GDI DCs.
        unsafe {
            if src_w == dst_w && src_h == dst_h {
                BitBlt(dst_dc, 0, 0, dst_w, dst_h, src_dc, src_x, src_y, SRCCOPY)
            } else {
                // COLORONCOLOR skips slow multi-tap GDI HALFTONE software resampling during live gaming.
                if fast_scale {
                    SetStretchBltMode(dst_dc, COLORONCOLOR);
                } else {
                    SetStretchBltMode(dst_dc, HALFTONE);
                    let _ = SetBrushOrgEx(dst_dc, 0, 0, ptr::null_mut());
                }
                StretchBlt(
                    dst_dc, 0, 0, dst_w, dst_h, src_dc, src_x, src_y, src_w, src_h, SRCCOPY,
                )
            }
        }
    }

    /// Captures a desktop region into a reusable GDI DIB and invokes `on_bgra` directly on its pixels,
    /// avoiding per-frame DC/DIB creation and intermediate Vec<u8> allocation.
    pub fn capture_desktop_region_into<F>(
        scratch: &mut GdiScratchDib,
        src_rect: (i32, i32, i32, i32),
        dst_w: u32,
        dst_h: u32,
        fast_scale: bool,
        on_bgra: F,
    ) -> bool
    where
        F: FnOnce(&[u8]),
    {
        let (src_x, src_y, src_w, src_h) = src_rect;
        if src_w <= 2 || src_h <= 2 || dst_w == 0 || dst_h == 0 {
            return false;
        }
        let _dpi_guard = ThreadDpiGuard::enter();
        let Some(screen_dc) = ScreenDcGuard::acquire() else {
            return false;
        };
        // SAFETY: `screen_dc.0` is a live desktop DC guarded by `ScreenDcGuard`; `scratch.ensure`
        // keeps `mem_dc` and `bits_ptr` (`byte_len` bytes) alive while `scratch` is mutably borrowed
        // and not resized until after `on_bgra` returns.
        unsafe {
            let horz_res = GetDeviceCaps(screen_dc.0, HORZRES);
            let vert_res = GetDeviceCaps(screen_dc.0, VERTRES);
            let desk_horz = GetDeviceCaps(screen_dc.0, DESKTOPHORZRES);
            let desk_vert = GetDeviceCaps(screen_dc.0, DESKTOPVERTRES);
            let (eff_x, eff_y, eff_w, eff_h) = super::map_source_rect_for_dc_dpi(
                (src_x, src_y, src_w, src_h),
                (horz_res, vert_res),
                (desk_horz, desk_vert),
            );

            let Some((mem_dc, bits_ptr, byte_len)) = scratch.ensure(screen_dc.0, dst_w, dst_h)
            else {
                return false;
            };

            let ok = blt_exact_or_scaled(
                (mem_dc, dst_w as i32, dst_h as i32),
                screen_dc.0,
                (eff_x, eff_y, eff_w, eff_h),
                fast_scale,
            );
            let mut captured = false;
            if ok != 0 {
                let bgra = std::slice::from_raw_parts(bits_ptr, byte_len);
                if bgra.iter().any(|&b| b != 0) {
                    on_bgra(bgra);
                    captured = true;
                }
            }
            captured
        }
    }

    #[cfg(test)]
    pub fn capture_desktop_region_rgba(
        src_x: i32,
        src_y: i32,
        src_w: i32,
        src_h: i32,
        dst_w: u32,
        dst_h: u32,
    ) -> Option<Vec<u8>> {
        let mut scratch = GdiScratchDib::default();
        let mut out = None;
        capture_desktop_region_into(
            &mut scratch,
            (src_x, src_y, src_w, src_h),
            dst_w,
            dst_h,
            false,
            |bgra| {
                out = Some(convert_bgra_to_opaque_rgba(bgra));
            },
        );
        out
    }

    /// Checks whether any visible, non-cloaked, opaque window sits above `target` overlapping `client_rect`.
    ///
    /// # Safety
    /// `target` must be a valid window handle verified by `IsWindow` (handles invalidated mid-walk
    /// are rejected safely by Win32 `GetWindow`/`DwmGetWindowAttribute` returning 0 / non-S_OK).
    unsafe fn is_hwnd_unoccluded_on_desktop(target: Hwnd, client_rect: &WinRect) -> bool {
        // SAFETY: Walks Z-order with bounded step cap (128); `cloaked` (`u32`) and `ov` (`WinRect`)
        // match the exact ABI sizes passed to `DwmGetWindowAttribute`.
        unsafe {
            let mut cur = GetWindow(target, GW_HWNDPREV);
            let mut steps = 0u32;
            while cur != 0 && steps < 128 {
                steps += 1;
                if IsWindowVisible(cur) != 0 && IsIconic(cur) == 0 {
                    let mut cloaked: u32 = 0;
                    let is_cloaked = DwmGetWindowAttribute(
                        cur,
                        DWMWA_CLOAKED,
                        (&mut cloaked as *mut u32).cast::<c_void>(),
                        std::mem::size_of::<u32>() as u32,
                    ) == 0
                        && cloaked != 0;
                    let ex_style = GetWindowLongW(cur, GWL_EXSTYLE) as u32;
                    let is_clickthrough_overlay = (ex_style & (WS_EX_LAYERED | WS_EX_TRANSPARENT))
                        == (WS_EX_LAYERED | WS_EX_TRANSPARENT);
                    if !is_cloaked && !is_clickthrough_overlay {
                        let mut ov = WinRect::default();
                        let got_rect = DwmGetWindowAttribute(
                            cur,
                            DWMWA_EXTENDED_FRAME_BOUNDS,
                            (&mut ov as *mut WinRect).cast::<c_void>(),
                            std::mem::size_of::<WinRect>() as u32,
                        ) == 0
                            || GetWindowRect(cur, &mut ov) != 0;
                        if got_rect
                            && (ov.right - ov.left) >= 8
                            && (ov.bottom - ov.top) >= 8
                            && super::rects_overlap_meaningfully(
                                (
                                    client_rect.left,
                                    client_rect.top,
                                    client_rect.right,
                                    client_rect.bottom,
                                ),
                                (ov.left, ov.top, ov.right, ov.bottom),
                            )
                        {
                            return false;
                        }
                    }
                }
                cur = GetWindow(cur, GW_HWNDPREV);
            }
            true
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn capture_hwnd_into<F>(
        full_scratch: &mut GdiScratchDib,
        scaled_scratch: &mut GdiScratchDib,
        hwnd_val: u64,
        dst_size: (u32, u32),
        layer_src: (f32, f32),
        crop: (f32, f32, f32, f32),
        fast_scale: bool,
        on_bgra: F,
    ) -> bool
    where
        F: FnOnce(&[u8]),
    {
        let (dst_w, dst_h) = dst_size;
        let hwnd = hwnd_val as isize;
        if hwnd == 0 || dst_w == 0 || dst_h == 0 {
            return false;
        }
        let _dpi_guard = ThreadDpiGuard::enter();
        // SAFETY: `hwnd` is validated with `IsWindow`/`IsWindowVisible`/`IsIconic` before querying
        // geometry or calling `PrintWindow`; `screen_dc` is released via `ScreenDcGuard`; DIB
        // pointers from `full_scratch`/`scaled_scratch` remain valid and non-aliasing while their
        // respective `GdiScratchDib` buffers are not resized during slice reads.
        unsafe {
            if IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                return false;
            }
            let mut cr = WinRect::default();
            if GetClientRect(hwnd, &mut cr) == 0 {
                return false;
            }
            let raw_w = cr.right - cr.left;
            let raw_h = cr.bottom - cr.top;
            if raw_w <= 4 || raw_h <= 4 {
                return false;
            }

            let Some(screen_dc) = ScreenDcGuard::acquire() else {
                return false;
            };
            let horz_res = GetDeviceCaps(screen_dc.0, HORZRES);
            let vert_res = GetDeviceCaps(screen_dc.0, VERTRES);
            let desk_horz = GetDeviceCaps(screen_dc.0, DESKTOPHORZRES);
            let desk_vert = GetDeviceCaps(screen_dc.0, DESKTOPVERTRES);
            let (_, _, win_w, win_h) = super::map_source_rect_for_dc_dpi(
                (0, 0, raw_w, raw_h),
                (horz_res, vert_res),
                (desk_horz, desk_vert),
            );
            if win_w <= 0 || win_h <= 0 {
                return false;
            }

            let (cx, cy, cw, ch) =
                super::compute_cropped_source_rect(win_w, win_h, layer_src.0, layer_src.1, crop);

            // Fast path: when the game/window is unoccluded on desktop (e.g. Minecraft on Monitor 1
            // while TikTok LIVE Studio Lite sits on Monitor 2), blit its exact client area straight
            // from DWM desktop DC in ~2ms. Works on OpenGL/Vulkan/DirectX/Shaders without triggering
            // PrintWindow black screens or 2 FPS MediaSDK GPU-to-disk snapshot fallbacks.
            let mut origin = WinPoint { x: 0, y: 0 };
            if ClientToScreen(hwnd, &mut origin) != 0 {
                let screen_client_rect = WinRect {
                    left: origin.x,
                    top: origin.y,
                    right: origin.x + raw_w,
                    bottom: origin.y + raw_h,
                };
                if is_hwnd_unoccluded_on_desktop(hwnd, &screen_client_rect)
                    && let Some((scaled_dc, dst_bits, dst_len)) =
                        scaled_scratch.ensure(screen_dc.0, dst_w, dst_h)
                {
                    let (eff_x, eff_y, _, _) = super::map_source_rect_for_dc_dpi(
                        (origin.x, origin.y, raw_w, raw_h),
                        (horz_res, vert_res),
                        (desk_horz, desk_vert),
                    );
                    let sb_ok = blt_exact_or_scaled(
                        (scaled_dc, dst_w as i32, dst_h as i32),
                        screen_dc.0,
                        (eff_x + cx, eff_y + cy, cw, ch),
                        fast_scale,
                    );
                    if sb_ok != 0 {
                        let bgra = std::slice::from_raw_parts(dst_bits, dst_len);
                        if bgra.iter().any(|&b| b != 0) {
                            on_bgra(bgra);
                            return true;
                        }
                    }
                }
            }

            let Some((full_dc, full_bits, full_byte_len)) =
                full_scratch.ensure(screen_dc.0, win_w as u32, win_h as u32)
            else {
                return false;
            };

            let pw_ok = PrintWindow(hwnd, full_dc, PW_CLIENTONLY | PW_RENDERFULLCONTENT);
            let full_bgra = std::slice::from_raw_parts(full_bits, full_byte_len);
            let has_rendered_pixels = pw_ok != 0
                && super::is_valid_print_window_bgra(full_bgra, win_w as usize, win_h as usize);

            let mut captured = false;
            if has_rendered_pixels {
                if cx == 0
                    && cy == 0
                    && cw == win_w
                    && ch == win_h
                    && win_w == dst_w as i32
                    && win_h == dst_h as i32
                {
                    on_bgra(full_bgra);
                    captured = true;
                } else if let Some((scaled_dc, dst_bits, dst_len)) =
                    scaled_scratch.ensure(screen_dc.0, dst_w, dst_h)
                {
                    let sb_ok = blt_exact_or_scaled(
                        (scaled_dc, dst_w as i32, dst_h as i32),
                        full_dc,
                        (cx, cy, cw, ch),
                        fast_scale,
                    );
                    if sb_ok != 0 {
                        let bgra = std::slice::from_raw_parts(dst_bits, dst_len);
                        on_bgra(bgra);
                        captured = true;
                    }
                }
            }

            captured
        }
    }
}

struct BlitLayer<'a> {
    dst_x: i32,
    dst_y: i32,
    src_w: usize,
    src_h: usize,
    src_rgba: &'a [u8],
    flip_h: bool,
    flip_v: bool,
}

fn blit_bgra_opaque_onto_canvas(
    canvas_pixels: &mut [Color32],
    out_w: usize,
    out_h: usize,
    b: &BlitLayer<'_>,
) {
    let y_start = 0.max(-b.dst_y) as usize;
    let y_end = (b.src_h as i32).min(out_h as i32 - b.dst_y).max(0) as usize;
    let x_start = 0.max(-b.dst_x) as usize;
    let x_end = (b.src_w as i32).min(out_w as i32 - b.dst_x).max(0) as usize;
    if y_start >= y_end || x_start >= x_end {
        return;
    }

    let copy_w = x_end - x_start;
    for sy in y_start..y_end {
        let cy = (b.dst_y + sy as i32) as usize;
        let sample_y = if b.flip_v { b.src_h - 1 - sy } else { sy };
        let dst_x0 = (b.dst_x + x_start as i32) as usize;
        let dst_slice = &mut canvas_pixels[cy * out_w + dst_x0..cy * out_w + dst_x0 + copy_w];
        let src_row_off = sample_y * b.src_w;
        if !b.flip_h {
            let src_start = (src_row_off + x_start) * 4;
            let src_slice = &b.src_rgba[src_start..src_start + copy_w * 4];
            for (dst_px, src_px) in dst_slice
                .iter_mut()
                .zip(src_slice.as_chunks::<4>().0.iter())
            {
                *dst_px = Color32::from_rgb(src_px[2], src_px[1], src_px[0]);
            }
        } else {
            for (i, dst_px) in dst_slice.iter_mut().enumerate() {
                let sample_x = b.src_w - 1 - (x_start + i);
                let idx = (src_row_off + sample_x) * 4;
                *dst_px =
                    Color32::from_rgb(b.src_rgba[idx + 2], b.src_rgba[idx + 1], b.src_rgba[idx]);
            }
        }
    }
}

fn blit_rgba_onto_canvas(
    canvas_pixels: &mut [Color32],
    out_w: usize,
    out_h: usize,
    b: &BlitLayer<'_>,
) {
    let y_start = 0.max(-b.dst_y) as usize;
    let y_end = (b.src_h as i32).min(out_h as i32 - b.dst_y).max(0) as usize;
    let x_start = 0.max(-b.dst_x) as usize;
    let x_end = (b.src_w as i32).min(out_w as i32 - b.dst_x).max(0) as usize;
    if y_start >= y_end || x_start >= x_end {
        return;
    }

    for sy in y_start..y_end {
        let cy = (b.dst_y + sy as i32) as usize;
        let sample_y = if b.flip_v { b.src_h - 1 - sy } else { sy };
        let dst_row = cy * out_w;
        let src_row = sample_y * b.src_w;
        for sx in x_start..x_end {
            let cx = (b.dst_x + sx as i32) as usize;
            let sample_x = if b.flip_h { b.src_w - 1 - sx } else { sx };
            let idx = (src_row + sample_x) * 4;
            let a = b.src_rgba[idx + 3];
            if a == 0 {
                continue;
            }
            let dst_idx = dst_row + cx;
            if a == 255 {
                canvas_pixels[dst_idx] =
                    Color32::from_rgb(b.src_rgba[idx], b.src_rgba[idx + 1], b.src_rgba[idx + 2]);
            } else {
                let bg = canvas_pixels[dst_idx];
                let af = a as u32;
                let inv = 255 - af;
                let r = ((b.src_rgba[idx] as u32 * af + bg.r() as u32 * inv) / 255) as u8;
                let g = ((b.src_rgba[idx + 1] as u32 * af + bg.g() as u32 * inv) / 255) as u8;
                let bl = ((b.src_rgba[idx + 2] as u32 * af + bg.b() as u32 * inv) / 255) as u8;
                canvas_pixels[dst_idx] = Color32::from_rgb(r, g, bl);
            }
        }
    }
}

/// Computes a fast sampled 64-bit FNV-1a fingerprint over a `ColorImage` (<5 µs for 1080p)
/// so unchanged preview frames can skip GPU texture uploads and UI repaints.
pub fn preview_frame_fingerprint(img: &ColorImage) -> u64 {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01b3;
    let mut h = FNV_OFFSET;
    h = (h ^ img.size[0] as u64).wrapping_mul(FNV_PRIME);
    h = (h ^ img.size[1] as u64).wrapping_mul(FNV_PRIME);
    let len = img.pixels.len();
    if len == 0 {
        return h;
    }
    // Prime stride avoids aligning with power-of-two widths/tiles while sampling ~4k pixels max.
    let step = (len / 4096).max(1) | 1;
    let mut idx = 0usize;
    while idx < len {
        let p = img.pixels[idx];
        let v = u32::from_le_bytes([p.r(), p.g(), p.b(), p.a()]) as u64;
        h = (h ^ v).wrapping_mul(FNV_PRIME);
        idx += step;
    }
    // Always mix last pixel so single-pixel tail changes are caught too.
    let last = img.pixels[len - 1];
    let lv = u32::from_le_bytes([last.r(), last.g(), last.b(), last.a()]) as u64;
    (h ^ lv).wrapping_mul(FNV_PRIME)
}

pub fn compute_preview_dimensions(
    canvas_w: i32,
    canvas_h: i32,
    target_phys_size: Option<(u32, u32)>,
) -> Option<(usize, usize)> {
    if canvas_w <= 0 || canvas_h <= 0 {
        return None;
    }
    let max_scale = (MAX_PREVIEW_DIM / (canvas_w.max(canvas_h) as f32)).min(1.0);
    let max_w = ((canvas_w as f32 * max_scale).round() as usize).max(64);
    let max_h = ((canvas_h as f32 * max_scale).round() as usize).max(64);

    if let Some((phys_w, phys_h)) = target_phys_size
        && phys_w > 0
        && phys_h > 0
    {
        let pw = (phys_w as usize).max(64);
        let ph = (phys_h as usize).max(64);
        if pw <= max_w && ph <= max_h {
            return Some((pw, ph));
        }
    }

    Some((max_w, max_h))
}

pub fn compose_local_obs_preview(
    canvas_w: i32,
    canvas_h: i32,
    layers: &[ObsLayer],
    image_cache: &mut PreviewImageCache,
    target_phys_size: Option<(u32, u32)>,
    fast_scale: bool,
    userdata_dir: Option<&Path>,
) -> Option<LocalPreviewResult> {
    let (out_w, out_h) = compute_preview_dimensions(canvas_w, canvas_h, target_phys_size)?;
    let scale_x = (out_w as f32) / (canvas_w as f32);
    let scale_y = (out_h as f32) / (canvas_h as f32);
    let mut pixels = vec![Color32::from_rgb(11, 13, 17); out_w * out_h];
    let mut needs_mediasdk_fallback = false;

    // Skip layers completely occluded beneath a full-canvas opaque layer (e.g. Display Capture
    // stacked above a Game Capture) so hidden sources never waste GDI captures or trigger slow
    // MediaSDK fallback snapshots.
    let mut start_idx = 0usize;
    for (idx, layer) in layers.iter().enumerate().rev() {
        if !layer.visible {
            continue;
        }
        let is_opaque_full = match layer.kind {
            LayerKind::Monitor => true,
            LayerKind::Color => layer.color_rgba[3] == 255,
            _ => false,
        };
        if !is_opaque_full {
            continue;
        }
        let lx0 = (layer.x * scale_x).round() as i32;
        let ly0 = (layer.y * scale_y).round() as i32;
        let lx1 = ((layer.x + layer.width) * scale_x).round() as i32;
        let ly1 = ((layer.y + layer.height) * scale_y).round() as i32;
        if lx0 <= 0 && ly0 <= 0 && lx1 >= out_w as i32 && ly1 >= out_h as i32 {
            start_idx = idx;
            break;
        }
    }

    for layer in &layers[start_idx..] {
        if !layer.visible {
            continue;
        }
        let dst_x = (layer.x * scale_x).round() as i32;
        let dst_y = (layer.y * scale_y).round() as i32;
        let dst_right = ((layer.x + layer.width) * scale_x).round() as i32;
        let dst_bottom = ((layer.y + layer.height) * scale_y).round() as i32;
        let dst_w = ((dst_right - dst_x).max(4) as usize).clamp(4, out_w * 2);
        let dst_h = ((dst_bottom - dst_y).max(4) as usize).clamp(4, out_h * 2);

        match layer.kind {
            LayerKind::Monitor => {
                #[cfg(target_os = "windows")]
                {
                    let mon_x = layer.payload["rect"]["left"].as_f64().unwrap_or(0.0) as i32
                        + layer.crop_left as i32;
                    let mon_y = layer.payload["rect"]["top"].as_f64().unwrap_or(0.0) as i32
                        + layer.crop_top as i32;
                    let mon_w =
                        (layer.source_width - layer.crop_left - layer.crop_right).max(16.0) as i32;
                    let mon_h =
                        (layer.source_height - layer.crop_top - layer.crop_bottom).max(16.0) as i32;
                    let ok = win32_gdi::capture_desktop_region_into(
                        &mut image_cache.gdi_primary,
                        (mon_x, mon_y, mon_w, mon_h),
                        dst_w as u32,
                        dst_h as u32,
                        fast_scale,
                        |bgra| {
                            blit_bgra_opaque_onto_canvas(
                                &mut pixels,
                                out_w,
                                out_h,
                                &BlitLayer {
                                    dst_x,
                                    dst_y,
                                    src_w: dst_w,
                                    src_h: dst_h,
                                    src_rgba: bgra,
                                    flip_h: layer.flip_h,
                                    flip_v: layer.flip_v,
                                },
                            );
                        },
                    );
                    if !ok {
                        needs_mediasdk_fallback = true;
                    }
                }
                #[cfg(not(target_os = "windows"))]
                {
                    needs_mediasdk_fallback = true;
                }
            }
            LayerKind::Window | LayerKind::Game => {
                #[cfg(target_os = "windows")]
                {
                    let hwnd = layer.payload["hwnd"]
                        .as_str()
                        .and_then(|s| s.parse::<u64>().ok())
                        .or_else(|| layer.payload["hwnd"].as_u64())
                        .unwrap_or(0);
                    let ok = win32_gdi::capture_hwnd_into(
                        &mut image_cache.gdi_window_full,
                        &mut image_cache.gdi_primary,
                        hwnd,
                        (dst_w as u32, dst_h as u32),
                        (layer.source_width, layer.source_height),
                        (
                            layer.crop_left,
                            layer.crop_top,
                            layer.crop_right,
                            layer.crop_bottom,
                        ),
                        fast_scale,
                        |bgra| {
                            blit_bgra_opaque_onto_canvas(
                                &mut pixels,
                                out_w,
                                out_h,
                                &BlitLayer {
                                    dst_x,
                                    dst_y,
                                    src_w: dst_w,
                                    src_h: dst_h,
                                    src_rgba: bgra,
                                    flip_h: layer.flip_h,
                                    flip_v: layer.flip_v,
                                },
                            );
                        },
                    );
                    if !ok {
                        needs_mediasdk_fallback = true;
                    }
                }
                #[cfg(not(target_os = "windows"))]
                {
                    needs_mediasdk_fallback = true;
                }
            }
            LayerKind::Image
            | LayerKind::Color
            | LayerKind::Text
            | LayerKind::ImageSlideshow
            | LayerKind::Browser
            | LayerKind::AlertBox => {
                let runtime_browser_path = if layer.kind == LayerKind::Browser {
                    userdata_dir.map(|dir| {
                        browser_frame_latest_path(dir, &layer.id)
                            .to_string_lossy()
                            .into_owned()
                    })
                } else {
                    None
                };
                let effective_path = if layer.kind == LayerKind::Browser {
                    runtime_browser_path.as_deref().unwrap_or("")
                } else {
                    layer.image_path.as_str()
                };
                if !effective_path.is_empty()
                    && let Some(resized) = image_cache.get_or_resize_filtered(
                        effective_path,
                        dst_w as u32,
                        dst_h as u32,
                        (layer.source_width, layer.source_height),
                        (
                            layer.crop_left,
                            layer.crop_top,
                            layer.crop_right,
                            layer.crop_bottom,
                        ),
                        fast_scale,
                    )
                {
                    blit_rgba_onto_canvas(
                        &mut pixels,
                        out_w,
                        out_h,
                        &BlitLayer {
                            dst_x,
                            dst_y,
                            src_w: dst_w,
                            src_h: dst_h,
                            src_rgba: resized.as_raw(),
                            flip_h: layer.flip_h,
                            flip_v: layer.flip_v,
                        },
                    );
                }
            }
            LayerKind::Camera | LayerKind::Media | LayerKind::MobileCast => {
                needs_mediasdk_fallback = true;
                let y_start = 0.max(-dst_y) as usize;
                let y_end = (dst_h as i32).min(out_h as i32 - dst_y).max(0) as usize;
                let x_start = 0.max(-dst_x) as usize;
                let x_end = (dst_w as i32).min(out_w as i32 - dst_x).max(0) as usize;
                for sy in y_start..y_end {
                    let cy = (dst_y + sy as i32) as usize;
                    for sx in x_start..x_end {
                        let cx = (dst_x + sx as i32) as usize;
                        pixels[cy * out_w + cx] = Color32::from_rgb(22, 27, 36);
                    }
                }
            }
            LayerKind::Group | LayerKind::NestedScene => {}
        }
    }

    Some(LocalPreviewResult {
        image: ColorImage {
            size: [out_w, out_h],
            pixels,
        },
        needs_mediasdk_fallback,
    })
}

/// Synthesizes a short 16-bit mono PCM WAV chime in memory as a fallback when TikTok OG's
/// default `coins.wav` / `ding.wav` is not yet present in `.runtime/resources/app/static/sound/`.
fn synthesize_fallback_alert_wav(kind: crate::obs_model::LiveFeedKind) -> Vec<u8> {
    let sample_rate: u32 = 22_050;
    let notes: &[(f32, f32)] = match kind {
        crate::obs_model::LiveFeedKind::Gift => &[(987.77, 0.09), (1318.51, 0.16)], // B5 -> E6 coin chime
        crate::obs_model::LiveFeedKind::Follow => &[(880.0, 0.14)], // A5 bright ding
        crate::obs_model::LiveFeedKind::Share => {
            &[(659.25, 0.065), (880.0, 0.065), (1318.51, 0.18)] // E5 -> A5 -> E6 studio share chime
        }
        _ => &[(880.0, 0.12)],
    };
    let mut samples: Vec<i16> = Vec::new();
    for &(freq, dur_s) in notes {
        let count = ((sample_rate as f32) * dur_s) as usize;
        for i in 0..count {
            let t = (i as f32) / (sample_rate as f32);
            let attack = ((i as f32) / 140.0).min(1.0);
            let decay = (1.0 - (i as f32) / (count.max(1) as f32)).powf(1.6);
            let wave = (2.0 * std::f32::consts::PI * freq * t).sin()
                + 0.22 * (4.0 * std::f32::consts::PI * freq * t).sin();
            let sample = (wave * attack * decay * 0.24 * i16::MAX as f32) as i16;
            samples.push(sample);
        }
    }
    let data_bytes = (samples.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for s in samples {
        wav.extend_from_slice(&s.to_le_bytes());
    }
    wav
}

/// Resolves the audio file to play for a Live Feed alert (`Follow`, `Gift`, `Share`):
/// 1. User's custom imported audio file (if configured and exists on disk).
/// 2. TikTok OG's default sound in `.runtime/resources/app/static/sound/{coins.wav,ding.wav}`.
pub fn resolve_live_alert_sound_path(
    kind: crate::obs_model::LiveFeedKind,
    project_root: &Path,
    settings: &crate::obs_model::LiveFeedSettings,
) -> Option<PathBuf> {
    let custom = settings.custom_sound_for(kind);
    if !custom.is_empty() {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Some(p);
        }
    }
    let default_name = match kind {
        crate::obs_model::LiveFeedKind::Gift => "coins.wav",
        crate::obs_model::LiveFeedKind::Follow => "ding.wav",
        // TikTok LIVE Studio 1.41.2 desktop package only bundles coins.wav and ding.wav;
        // Share uses its own distinct synthesized chime unless the user imports a custom file.
        crate::obs_model::LiveFeedKind::Share => return None,
        _ => return None,
    };
    let og_path = project_root
        .join(".runtime")
        .join("resources")
        .join("app")
        .join("static")
        .join("sound")
        .join(default_name);
    if og_path.is_file() {
        Some(og_path)
    } else {
        None
    }
}

/// Plays a non-blocking alert sound for Follow, Gift, or Share on a background thread.
/// Uses TikTok OG's default `coins.wav`/`ding.wav` (or synthesized chime fallback) unless the
/// user imported a custom `.wav`/`.mp3`/`.m4a`/`.wma` file.
pub fn play_live_alert_sound(
    kind: crate::obs_model::LiveFeedKind,
    project_root: &Path,
    settings: &crate::obs_model::LiveFeedSettings,
) {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "winmm")]
        unsafe extern "system" {
            fn PlaySoundW(
                psz_sound: *const u16,
                hmod: *mut std::ffi::c_void,
                fdw_sound: u32,
            ) -> i32;
            fn mciSendStringW(
                lpsz_command: *const u16,
                lpsz_return_string: *mut u16,
                cch_return: u32,
                hwnd_callback: *mut std::ffi::c_void,
            ) -> u32;
        }
        const SND_SYNC: u32 = 0x0000;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_MEMORY: u32 = 0x0004;
        const SND_FILENAME: u32 = 0x0002_0000;

        let path_opt = resolve_live_alert_sound_path(kind, project_root, settings);
        std::thread::spawn(move || {
            if let Some(path) = path_opt {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if ext == "wav" {
                    let w = studio_core::win32_util::wide_null_path(&path);
                    // SAFETY: `w` is a NUL-terminated UTF-16 file path that outlives synchronous
                    // `PlaySoundW(..., SND_FILENAME | SND_SYNC | SND_NODEFAULT)`.
                    unsafe {
                        let _ = PlaySoundW(
                            w.as_ptr(),
                            std::ptr::null_mut(),
                            SND_FILENAME | SND_SYNC | SND_NODEFAULT,
                        );
                    }
                    return;
                }
                // Custom MP3 / M4A / WMA via Win32 MCI (cleanly closed after playback)
                let alias = format!(
                    "ttl_alert_{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_millis() % 100_000)
                );
                let p_str = path.to_string_lossy().replace('"', "");
                let open_cmd = studio_core::win32_util::wide_null_str(&format!(
                    "open \"{p_str}\" alias {alias}"
                ));
                let play_cmd =
                    studio_core::win32_util::wide_null_str(&format!("play {alias} wait"));
                let close_cmd = studio_core::win32_util::wide_null_str(&format!("close {alias}"));
                // SAFETY: All three MCI command strings are NUL-terminated UTF-16; null return
                // buffer with zero length and null callback HWND are valid per `mciSendStringW`.
                unsafe {
                    if mciSendStringW(
                        open_cmd.as_ptr(),
                        std::ptr::null_mut(),
                        0,
                        std::ptr::null_mut(),
                    ) == 0
                    {
                        let _ = mciSendStringW(
                            play_cmd.as_ptr(),
                            std::ptr::null_mut(),
                            0,
                            std::ptr::null_mut(),
                        );
                        let _ = mciSendStringW(
                            close_cmd.as_ptr(),
                            std::ptr::null_mut(),
                            0,
                            std::ptr::null_mut(),
                        );
                        return;
                    }
                }
            }
            let wav = synthesize_fallback_alert_wav(kind);
            // SAFETY: `wav` contains a complete self-contained RIFF/WAVE header + PCM payload and
            // remains alive for the full duration of synchronous `PlaySoundW(..., SND_MEMORY | SND_SYNC)`.
            unsafe {
                let _ = PlaySoundW(
                    wav.as_ptr().cast::<u16>(),
                    std::ptr::null_mut(),
                    SND_MEMORY | SND_SYNC | SND_NODEFAULT,
                );
            }
        });
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (kind, project_root, settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use serde_json::json;

    #[test]
    fn preview_buffer_defaults_to_native_1080p_and_matches_snapped_stage_pixels() {
        assert_eq!(
            compute_preview_dimensions(1920, 1080, None),
            Some((1920, 1080))
        );
        assert_eq!(
            compute_preview_dimensions(1080, 1920, None),
            Some((1080, 1920))
        );
        assert_eq!(
            compute_preview_dimensions(1920, 1080, Some((1049, 590))),
            Some((1049, 590))
        );
        assert_eq!(
            compute_preview_dimensions(1920, 1080, Some((2560, 1440))),
            Some((1920, 1080))
        );

        let mut cache = PreviewImageCache::default();
        let res = compose_local_obs_preview(1920, 1080, &[], &mut cache, None, false, None)
            .expect("1080p buffer");
        assert_eq!(res.image.size, [1920, 1080]);
        assert!(!res.needs_mediasdk_fallback);
    }

    #[test]
    fn dpi_source_rect_mapping_preserves_physical_and_scales_virtualized_dc() {
        assert_eq!(
            map_source_rect_for_dc_dpi((0, 0, 1920, 1080), (1920, 1080), (1920, 1080)),
            (0, 0, 1920, 1080)
        );
        assert_eq!(
            map_source_rect_for_dc_dpi((0, 0, 1920, 1080), (1536, 864), (1920, 1080)),
            (0, 0, 1536, 864)
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn live_gdi_desktop_capture_supports_1080p_bitblt_and_halftone_downscale() {
        if let Some(exact) = win32_gdi::capture_desktop_region_rgba(0, 0, 1920, 1080, 1920, 1080) {
            assert_eq!(exact.len(), 1920 * 1080 * 4);
        }
        if let Some(scaled) = win32_gdi::capture_desktop_region_rgba(0, 0, 1920, 1080, 960, 540) {
            assert_eq!(scaled.len(), 960 * 540 * 4);
        }
    }

    #[test]
    fn catmull_rom_image_cache_reuses_pre_resized_overlay() {
        let mut cache = PreviewImageCache::default();
        let src = RgbaImage::from_pixel(320, 180, Rgba([220, 40, 80, 255]));
        cache.put_original("mem://overlay.png".into(), src);

        let layer = ObsLayer {
            id: "img_1".into(),
            name: "Overlay".into(),
            kind: LayerKind::Image,
            source_key: "img".into(),
            image_path: "mem://overlay.png".into(),
            x: 100.0,
            y: 50.0,
            width: 640.0,
            height: 360.0,
            source_width: 320.0,
            source_height: 180.0,
            show_cursor: false,
            force_winrt: false,
            ..ObsLayer::default()
        };

        let res = compose_local_obs_preview(1920, 1080, &[layer], &mut cache, None, false, None)
            .expect("composited frame");
        assert_eq!(res.image.size, [1920, 1080]);
        assert!(!res.needs_mediasdk_fallback);
        assert_eq!(cache.resized_entry_count(), 1);
        assert_eq!(
            res.image.pixels[200 * 1920 + 300],
            Color32::from_rgb(220, 40, 80)
        );
    }

    #[test]
    fn print_window_validator_rejects_zero_and_solid_white_swapchain_buffers() {
        let w = 200usize;
        let h = 120usize;
        let zero_buf = vec![0u8; w * h * 4];
        assert!(!is_valid_print_window_bgra(&zero_buf, w, h));

        let mut white_swapchain = vec![255u8; w * h * 4];
        for y in 0..12 {
            for x in 0..w {
                let idx = (y * w + x) * 4;
                white_swapchain[idx] = 24;
                white_swapchain[idx + 1] = 18;
                white_swapchain[idx + 2] = 15;
                white_swapchain[idx + 3] = 255;
            }
        }
        assert!(!is_valid_print_window_bgra(&white_swapchain, w, h));

        let mut real_ui = vec![0u8; w * h * 4];
        for px in real_ui.as_chunks_mut::<4>().0 {
            px[0] = 40;
            px[1] = 30;
            px[2] = 25;
            px[3] = 255;
        }
        assert!(is_valid_print_window_bgra(&real_ui, w, h));
    }

    #[test]
    fn compose_preview_flags_mediasdk_fallback_when_visible_capture_layer_fails() {
        let mut cache = PreviewImageCache::default();
        cache.put_original(
            "mem://logo.png".into(),
            RgbaImage::from_pixel(64, 64, Rgba([10, 200, 120, 255])),
        );

        let uncapturable_win = ObsLayer {
            id: "win_1".into(),
            name: "DX11 Window".into(),
            kind: LayerKind::Window,
            source_key: "win_0".into(),
            payload: json!({ "hwnd": "0" }),
            ..ObsLayer::default()
        };
        let img_overlay = ObsLayer {
            id: "img_2".into(),
            name: "Logo".into(),
            kind: LayerKind::Image,
            source_key: "img".into(),
            image_path: "mem://logo.png".into(),
            x: 20.0,
            y: 20.0,
            width: 128.0,
            height: 128.0,
            source_width: 64.0,
            source_height: 64.0,
            show_cursor: false,
            force_winrt: false,
            ..ObsLayer::default()
        };

        let res = compose_local_obs_preview(
            1920,
            1080,
            &[uncapturable_win, img_overlay],
            &mut cache,
            Some((960, 540)),
            true,
            None,
        )
        .expect("fallback preview result");
        assert_eq!(res.image.size, [960, 540]);
        assert!(res.needs_mediasdk_fallback);
    }

    #[test]
    fn browser_layer_preview_ignores_legacy_image_path_and_resolves_from_userdata_dir() {
        let mut cache = PreviewImageCache::default();
        let fake_userdata = Path::new("mem_userdata_root");
        let expected_path = browser_frame_latest_path(fake_userdata, "browser_42");
        let expected_key = expected_path.to_string_lossy().into_owned();
        cache.put_original(
            expected_key,
            RgbaImage::from_pixel(160, 90, Rgba([30, 180, 240, 255])),
        );
        cache.put_original(
            "C:\\legacy\\stale\\browser_42_latest.png".into(),
            RgbaImage::from_pixel(160, 90, Rgba([255, 0, 0, 255])),
        );

        let browser_layer = ObsLayer {
            id: "browser_42".into(),
            name: "Legacy Browser".into(),
            kind: LayerKind::Browser,
            source_key: "https://sociabuzz.com/test".into(),
            image_path: "C:\\legacy\\stale\\browser_42_latest.png".into(),
            x: 0.0,
            y: 0.0,
            width: 320.0,
            height: 180.0,
            source_width: 160.0,
            source_height: 90.0,
            show_cursor: false,
            force_winrt: false,
            ..ObsLayer::default()
        };

        let res = compose_local_obs_preview(
            640,
            360,
            &[browser_layer],
            &mut cache,
            None,
            true,
            Some(fake_userdata),
        )
        .expect("browser preview frame");
        assert_eq!(
            res.image.pixels[50 * 640 + 50],
            Color32::from_rgb(30, 180, 240)
        );
    }

    #[test]
    fn compute_image_alpha_bounds_detects_tight_visible_region_and_ignores_transparent() {
        let empty = RgbaImage::from_pixel(800, 600, Rgba([0, 0, 0, 0]));
        assert_eq!(compute_image_alpha_bounds(&empty, 12), None);

        let mut img = RgbaImage::from_pixel(800, 600, Rgba([0, 0, 0, 0]));
        // Low-alpha speck (< 12) must be ignored
        img.put_pixel(10, 10, Rgba([255, 255, 255, 5]));
        for y in 20..410 {
            for x in 120..680 {
                img.put_pixel(x, y, Rgba([100, 200, 50, 255]));
            }
        }
        assert_eq!(
            compute_image_alpha_bounds(&img, 12),
            Some((120, 20, 680, 410))
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn win32_qos_and_1ms_timer_succeed_on_current_process() {
        let timer = WinMultimediaTimerGuard::acquire_1ms();
        assert!(
            timer.is_active(),
            "timeBeginPeriod(1) should succeed on Windows"
        );
        assert!(
            disable_current_process_eco_qos(),
            "SetProcessInformation(ProcessPowerThrottling) should disable EcoQoS"
        );
        drop(timer);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn win32_enumerate_live_desktop_windows_finds_real_windows_and_excludes_self() {
        let mut cat = HardwareCatalog::default();
        augment_catalog_with_win32_windows(&mut cat);
        assert_eq!(cat.windows.len(), cat.games.len());
        for w in &cat.windows {
            assert!(!w.label.is_empty());
            assert!(!w.label.to_lowercase().contains("tiktok live studio lite"));
            assert!(!w.label.to_lowercase().contains("tiktok studio lite"));
            assert!(w.source_width >= 64.0 && w.source_height >= 64.0);
        }
    }

    #[test]
    fn cropped_source_rect_maps_symmetric_fill_crop_to_client_pixels() {
        assert_eq!(
            compute_cropped_source_rect(2560, 1080, 2560.0, 1080.0, (320.0, 0.0, 320.0, 0.0)),
            (320, 0, 1920, 1080)
        );
        assert_eq!(
            compute_cropped_source_rect(1000, 700, 1000.0, 700.0, (0.0, 68.75, 0.0, 68.75)),
            (0, 69, 1000, 562)
        );
        assert_eq!(
            compute_cropped_source_rect(1280, 720, 2560.0, 1440.0, (320.0, 0.0, 320.0, 0.0)),
            (160, 0, 960, 720)
        );
    }

    #[test]
    fn decode_ico_best_rgba_picks_largest_png_entry_and_rejects_corrupt_buffers() {
        fn encode_png(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
            let img = RgbaImage::from_pixel(w, h, Rgba(rgba));
            let mut cursor = std::io::Cursor::new(Vec::new());
            img.write_to(&mut cursor, image::ImageFormat::Png)
                .expect("encode png");
            cursor.into_inner()
        }

        let small_png = encode_png(16, 16, [10, 20, 30, 255]);
        let large_png = encode_png(64, 64, [254, 44, 85, 255]);

        let mut ico = Vec::new();
        // ICONDIR: reserved=0, type=1, count=2
        ico.extend_from_slice(&0u16.to_le_bytes());
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&2u16.to_le_bytes());
        let off_small = (6 + 2 * 16) as u32;
        let off_large = off_small + small_png.len() as u32;
        // Entry 0: 16x16
        ico.extend_from_slice(&[16, 16, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(small_png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&off_small.to_le_bytes());
        // Entry 1: 64x64
        ico.extend_from_slice(&[64, 64, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(large_png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&off_large.to_le_bytes());
        ico.extend_from_slice(&small_png);
        ico.extend_from_slice(&large_png);

        let (rgba, w, h) = decode_ico_best_rgba(&ico).expect("decode valid multi-entry ico");
        assert_eq!((w, h), (64, 64));
        assert_eq!(&rgba[..4], &[254, 44, 85, 255]);

        // Corrupt / truncated / non-ICO buffers must fail safely without panicking
        assert!(decode_ico_best_rgba(&[]).is_none());
        assert!(decode_ico_best_rgba(&[0, 0, 2, 0, 1, 0]).is_none());
        assert!(decode_ico_best_rgba(&ico[..18]).is_none());
    }

    #[test]
    fn decode_avatar_bytes_handles_png_jpeg_webp_and_center_crops_to_64x64() {
        let rect_img = RgbaImage::from_pixel(120, 80, Rgba([40, 200, 120, 255]));
        let mut png_buf = std::io::Cursor::new(Vec::new());
        rect_img
            .write_to(&mut png_buf, image::ImageFormat::Png)
            .expect("encode png");
        let decoded_png =
            decode_avatar_bytes_to_color_image(png_buf.get_ref()).expect("decode png avatar");
        assert_eq!(decoded_png.size, [64, 64]);

        let mut webp_buf = std::io::Cursor::new(Vec::new());
        rect_img
            .write_to(&mut webp_buf, image::ImageFormat::WebP)
            .expect("encode webp");
        let decoded_webp =
            decode_avatar_bytes_to_color_image(webp_buf.get_ref()).expect("decode webp avatar");
        assert_eq!(decoded_webp.size, [64, 64]);
        assert!(decode_avatar_bytes_to_color_image(b"not-an-image").is_none());
    }

    #[test]
    fn rects_overlap_meaningfully_separates_dual_monitors_and_detects_covering_windows() {
        // Minecraft on Monitor 1 (0, 31, 1920, 1040) vs Studio on Monitor 2 (-1920, 72, 0, 1152)
        assert!(!rects_overlap_meaningfully(
            (0, 31, 1920, 1040),
            (-1920, 72, 0, 1152)
        ));
        // Tiny 2px border shadow bleed does not count as occlusion
        assert!(!rects_overlap_meaningfully(
            (0, 31, 1920, 1040),
            (-100, 31, 4, 1040)
        ));
        // Real overlapping browser window on top of Monitor 1 triggers PrintWindow fallback
        assert!(rects_overlap_meaningfully(
            (0, 31, 1920, 1040),
            (100, 100, 900, 700)
        ));
    }

    #[test]
    fn preview_frame_fingerprint_is_deterministic_and_detects_pixel_changes() {
        let mut a = ColorImage::new([320, 180], Color32::from_rgb(12, 34, 56));
        let b = a.clone();
        assert_eq!(preview_frame_fingerprint(&a), preview_frame_fingerprint(&b));
        a.pixels[0] = Color32::from_rgb(200, 100, 50);
        assert_ne!(preview_frame_fingerprint(&a), preview_frame_fingerprint(&b));
        let c = ColorImage::new([320, 181], Color32::from_rgb(12, 34, 56));
        assert_ne!(preview_frame_fingerprint(&b), preview_frame_fingerprint(&c));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn loads_real_official_tiktok_icon_when_installed() {
        if let Ok(install_dir) = resolve_tiktok_install_dir() {
            let default_ico = install_dir
                .join("resources")
                .join("app")
                .join("assets")
                .join("icon.ico");
            if default_ico.is_file() {
                let icon = load_official_tiktok_icon(Path::new(".")).expect("load official icon");
                assert_eq!((icon.width, icon.height), (256, 256));
                assert_eq!(icon.rgba.len(), 256 * 256 * 4);
            }
        }
    }
}
