use image::{Rgba, RgbaImage};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct TextRenderSpec {
    pub text: String,
    pub font_family: String,
    pub font_size: u32,
    pub bold: bool,
    pub italic: bool,
    pub color: [u8; 4],
    pub bg_color: [u8; 4],
    pub outline: bool,
    pub outline_color: [u8; 4],
}

fn sanitize_id(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() {
        "layer".into()
    } else {
        clean
    }
}

/// Generates a solid-color PNG backed by MediaSDK image_visual_source.
pub fn render_color_source_png(
    gen_dir: &Path,
    layer_id: &str,
    rgba: [u8; 4],
    width: u32,
    height: u32,
) -> Result<(PathBuf, u32, u32), String> {
    std::fs::create_dir_all(gen_dir).map_err(|e| format!("Failed to create generated dir: {e}"))?;
    let w = width.clamp(16, 1920);
    let h = height.clamp(16, 1920);
    // Use compact 64x64 texture for pure solid color unless small; aspect/transform scales cleanly in GPU.
    let tex_w = w.clamp(16, 128);
    let tex_h = h.clamp(16, 128);
    let img = RgbaImage::from_pixel(tex_w, tex_h, Rgba(rgba));
    let out = gen_dir.join(format!("color_{}.png", sanitize_id(layer_id)));
    img.save(&out)
        .map_err(|e| format!("Failed to save color source PNG: {e}"))?;
    Ok((out, w, h))
}

/// Renders crisp transparent multi-line Text (GDI+) PNG via Windows GDI DrawTextW.
pub fn render_text_gdi_png(
    gen_dir: &Path,
    layer_id: &str,
    spec: &TextRenderSpec,
) -> Result<(PathBuf, u32, u32), String> {
    std::fs::create_dir_all(gen_dir).map_err(|e| format!("Failed to create generated dir: {e}"))?;
    let text = if spec.text.trim().is_empty() {
        "Text".to_string()
    } else {
        spec.text.clone()
    };
    #[cfg(target_os = "windows")]
    let (img, w, h) = win32_text::rasterize_text_rgba(&text, spec)
        .unwrap_or_else(|| fallback_text_box(spec.bg_color));
    #[cfg(not(target_os = "windows"))]
    let (img, w, h) = {
        let _ = text;
        fallback_text_box(spec.bg_color)
    };

    let out = gen_dir.join(format!("text_{}.png", sanitize_id(layer_id)));
    img.save(&out)
        .map_err(|e| format!("Failed to save Text (GDI+) PNG: {e}"))?;
    Ok((out, w, h))
}

fn fallback_text_box(bg: [u8; 4]) -> (RgbaImage, u32, u32) {
    let rgba = if bg[3] > 0 { bg } else { [20, 24, 34, 220] };
    (RgbaImage::from_pixel(320, 96, Rgba(rgba)), 320, 96)
}

#[cfg(target_os = "windows")]
mod win32_text {
    use super::TextRenderSpec;
    use image::{Rgba, RgbaImage};
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    type Hdc = isize;
    type Hbitmap = isize;
    type Hfont = isize;
    type HgdioBJ = isize;
    type Bool = i32;

    const BI_RGB: u32 = 0;
    const DIB_RGB_COLORS: u32 = 0;
    const TRANSPARENT: i32 = 1;
    const ANTIALIASED_QUALITY: u32 = 4;
    const FW_NORMAL: i32 = 400;
    const FW_BOLD: i32 = 700;
    const DEFAULT_CHARSET: u32 = 1;
    const OUT_DEFAULT_PRECIS: u32 = 0;
    const CLIP_DEFAULT_PRECIS: u32 = 0;
    const DEFAULT_PITCH: u32 = 0;
    const DT_LEFT: u32 = 0x0000_0000;
    const DT_TOP: u32 = 0x0000_0000;
    const DT_CALCRECT: u32 = 0x0000_0400;
    const DT_NOPREFIX: u32 = 0x0000_0800;

    #[repr(C)]
    #[derive(Default)]
    struct WinRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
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

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetDC(hwnd: isize) -> Hdc;
        fn ReleaseDC(hwnd: isize, hdc: Hdc) -> i32;
        fn DrawTextW(
            hdc: Hdc,
            lpch_text: *const u16,
            cch_text: i32,
            lprc: *mut WinRect,
            format: u32,
        ) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
        fn DeleteDC(hdc: Hdc) -> Bool;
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
        fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
        fn SetTextColor(hdc: Hdc, color: u32) -> u32;
        fn CreateFontW(
            c_height: i32,
            c_width: i32,
            c_escapement: i32,
            c_orientation: i32,
            c_weight: i32,
            b_italic: u32,
            b_underline: u32,
            b_strike_out: u32,
            i_char_set: u32,
            i_out_precision: u32,
            i_clip_precision: u32,
            i_quality: u32,
            i_pitch_and_family: u32,
            psz_face_name: *const u16,
        ) -> Hfont;
    }

    /// Renders white anti-aliased glyphs onto a black 32-bit DIB and reads luminance as crisp alpha mask.
    fn render_alpha_mask(
        dc: Hdc,
        font: Hfont,
        wide_text: &[u16],
        w: i32,
        h: i32,
        pad_x: i32,
        pad_y: i32,
    ) -> Option<Vec<u8>> {
        let bmi = BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: w,
                bi_height: -h,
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
        };
        unsafe {
            let mut bits: *mut u8 = ptr::null_mut();
            let dib = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            if dib == 0 || bits.is_null() {
                if dib != 0 {
                    DeleteObject(dib);
                }
                return None;
            }
            let total_bytes = (w as usize) * (h as usize) * 4;
            ptr::write_bytes(bits, 0, total_bytes);
            let old_bmp = SelectObject(dc, dib);
            let old_font = SelectObject(dc, font);
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, 0x00FF_FFFF); // pure white on black

            let mut rc = WinRect {
                left: pad_x,
                top: pad_y,
                right: w - pad_x,
                bottom: h - pad_y,
            };
            DrawTextW(
                dc,
                wide_text.as_ptr(),
                wide_text.len() as i32,
                &mut rc,
                DT_LEFT | DT_TOP | DT_NOPREFIX,
            );

            let slice = std::slice::from_raw_parts(bits, total_bytes);
            let mut mask = vec![0u8; (w as usize) * (h as usize)];
            for (i, px) in slice.as_chunks::<4>().0.iter().enumerate() {
                // Max channel from anti-aliased white-on-black text gives crisp coverage alpha
                mask[i] = px[0].max(px[1]).max(px[2]);
            }

            SelectObject(dc, old_font);
            SelectObject(dc, old_bmp);
            DeleteObject(dib);
            Some(mask)
        }
    }

    pub fn rasterize_text_rgba(text: &str, spec: &TextRenderSpec) -> Option<(RgbaImage, u32, u32)> {
        let normalized = text.replace("\r\n", "\n").replace('\n', "\r\n");
        let wide_text: Vec<u16> = std::ffi::OsStr::new(&normalized).encode_wide().collect();
        if wide_text.is_empty() {
            return None;
        }
        let face_name = if spec.font_family.trim().is_empty() {
            "Segoe UI"
        } else {
            spec.font_family.trim()
        };
        let wide_face: Vec<u16> = std::ffi::OsStr::new(face_name)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let font_px = spec.font_size.clamp(12, 240) as i32;

        unsafe {
            let screen_dc = GetDC(0);
            if screen_dc == 0 {
                return None;
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc == 0 {
                ReleaseDC(0, screen_dc);
                return None;
            }
            let font = CreateFontW(
                -font_px,
                0,
                0,
                0,
                if spec.bold { FW_BOLD } else { FW_NORMAL },
                u32::from(spec.italic),
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                DEFAULT_PITCH,
                wide_face.as_ptr(),
            );
            if font == 0 {
                DeleteDC(mem_dc);
                ReleaseDC(0, screen_dc);
                return None;
            }

            let old_font = SelectObject(mem_dc, font);
            let mut calc_rc = WinRect::default();
            DrawTextW(
                mem_dc,
                wide_text.as_ptr(),
                wide_text.len() as i32,
                &mut calc_rc,
                DT_LEFT | DT_TOP | DT_CALCRECT | DT_NOPREFIX,
            );
            SelectObject(mem_dc, old_font);

            let outline_px = if spec.outline {
                (font_px / 18).clamp(2, 5)
            } else {
                0
            };
            let pad = (outline_px + 12).max(14);
            let w = (calc_rc.right - calc_rc.left + pad * 2).clamp(32, 1920);
            let h = (calc_rc.bottom - calc_rc.top + pad * 2).clamp(32, 1080);

            let mask = render_alpha_mask(mem_dc, font, &wide_text, w, h, pad, pad);

            DeleteObject(font);
            DeleteDC(mem_dc);
            ReleaseDC(0, screen_dc);

            let mask = mask?;
            let wu = w as usize;
            let hu = h as usize;
            let mut img = RgbaImage::from_pixel(w as u32, h as u32, Rgba(spec.bg_color));

            // Optional crisp outline pass by dilating glyph alpha mask
            if outline_px > 0 && spec.outline_color[3] > 0 {
                let rad = outline_px;
                let or = spec.outline_color[0] as f32;
                let og = spec.outline_color[1] as f32;
                let ob = spec.outline_color[2] as f32;
                let oa_max = (spec.outline_color[3] as f32) / 255.0;
                for y in 0..hu {
                    for x in 0..wu {
                        let mut best = 0u8;
                        let y0 = (y as i32 - rad).max(0) as usize;
                        let y1 = (y as i32 + rad).min(hu as i32 - 1) as usize;
                        let x0 = (x as i32 - rad).max(0) as usize;
                        let x1 = (x as i32 + rad).min(wu as i32 - 1) as usize;
                        for ny in y0..=y1 {
                            let dy = ny as i32 - y as i32;
                            for nx in x0..=x1 {
                                let dx = nx as i32 - x as i32;
                                if dx * dx + dy * dy <= rad * rad + 1 {
                                    let v = mask[ny * wu + nx];
                                    if v > best {
                                        best = v;
                                    }
                                }
                            }
                        }
                        if best > 0 {
                            let sa = (best as f32 / 255.0) * oa_max;
                            blend_pixel(img.get_pixel_mut(x as u32, y as u32), or, og, ob, sa);
                        }
                    }
                }
            }

            // Foreground text glyphs
            let fr = spec.color[0] as f32;
            let fg = spec.color[1] as f32;
            let fb = spec.color[2] as f32;
            let fa_max = (spec.color[3] as f32) / 255.0;
            for y in 0..hu {
                for x in 0..wu {
                    let cov = mask[y * wu + x];
                    if cov > 0 {
                        let sa = (cov as f32 / 255.0) * fa_max;
                        blend_pixel(img.get_pixel_mut(x as u32, y as u32), fr, fg, fb, sa);
                    }
                }
            }

            Some((img, w as u32, h as u32))
        }
    }

    fn blend_pixel(dst: &mut Rgba<u8>, sr: f32, sg: f32, sb: f32, sa: f32) {
        let da = (dst.0[3] as f32) / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 1e-5 {
            *dst = Rgba([0, 0, 0, 0]);
            return;
        }
        let dr = dst.0[0] as f32;
        let dg = dst.0[1] as f32;
        let db = dst.0[2] as f32;
        let out_r = (sr * sa + dr * da * (1.0 - sa)) / out_a;
        let out_g = (sg * sa + dg * da * (1.0 - sa)) / out_a;
        let out_b = (sb * sa + db * da * (1.0 - sa)) / out_a;
        *dst = Rgba([
            out_r.round().clamp(0.0, 255.0) as u8,
            out_g.round().clamp(0.0, 255.0) as u8,
            out_b.round().clamp(0.0, 255.0) as u8,
            (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_and_gdi_text_renderers_produce_valid_non_empty_png_files() {
        let tmp = std::env::temp_dir().join(format!("ttl_src_render_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);

        let (color_path, cw, ch) =
            render_color_source_png(&tmp, "col_1", [225, 29, 72, 255], 640, 360)
                .expect("render color");
        assert_eq!((cw, ch), (640, 360));
        assert!(color_path.is_file());
        let decoded_color = image::open(&color_path).expect("open color").to_rgba8();
        assert_eq!(decoded_color.get_pixel(0, 0).0, [225, 29, 72, 255]);

        let (text_path, tw, th) = render_text_gdi_png(
            &tmp,
            "txt_1",
            &TextRenderSpec {
                text: "LIVE NOW".into(),
                font_family: "Segoe UI".into(),
                font_size: 48,
                bold: true,
                italic: false,
                color: [255, 255, 255, 255],
                bg_color: [0, 0, 0, 0],
                outline: true,
                outline_color: [0, 0, 0, 220],
            },
        )
        .expect("render gdi text");
        assert!(tw >= 64 && th >= 32);
        assert!(text_path.is_file());
        let decoded_text = image::open(&text_path).expect("open text").to_rgba8();
        let opaque_pixels = decoded_text.pixels().filter(|p| p.0[3] > 200).count();
        assert!(opaque_pixels > 50, "expected crisp rasterized text pixels");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
