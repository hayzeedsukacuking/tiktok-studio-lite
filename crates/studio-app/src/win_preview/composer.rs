use super::*;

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
