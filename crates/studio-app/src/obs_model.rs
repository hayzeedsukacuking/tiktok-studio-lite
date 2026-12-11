use eframe::egui::{Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashSet, VecDeque};

pub const DEFAULT_AUDIO_DEVICE_ID: &str = "default";
pub const GAMING_HASHTAG_ID: i64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerKind {
    Monitor,
    Game,
    Window,
    Camera,
    Image,
    Media,
    Color,
    Text,
    ImageSlideshow,
    NestedScene,
    Group,
}

impl LayerKind {
    pub fn bridge_key(self) -> &'static str {
        match self {
            Self::Monitor => "monitor",
            Self::Game => "game",
            Self::Window => "window",
            Self::Camera => "camera",
            Self::Image => "image",
            Self::Media => "media",
            Self::Color => "color",
            Self::Text => "text",
            Self::ImageSlideshow => "slideshow",
            Self::NestedScene => "scene",
            Self::Group => "group",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Monitor => "Display",
            Self::Game => "Game",
            Self::Window => "Window",
            Self::Camera => "Camera",
            Self::Image => "Image",
            Self::Media => "Media",
            Self::Color => "Color",
            Self::Text => "Text",
            Self::ImageSlideshow => "Slideshow",
            Self::NestedScene => "Scene",
            Self::Group => "Group",
        }
    }

    pub fn obs_name(self) -> &'static str {
        match self {
            Self::Monitor => "Display Capture",
            Self::Game => "Game Capture",
            Self::Window => "Window Capture",
            Self::Camera => "Video Capture Device",
            Self::Image => "Image",
            Self::Media => "Media Source",
            Self::Color => "Color Source",
            Self::Text => "Text (GDI+)",
            Self::ImageSlideshow => "Image Slide Show",
            Self::NestedScene => "Scene",
            Self::Group => "Group",
        }
    }

    pub fn is_visual_renderable(self) -> bool {
        !matches!(self, Self::Group | Self::NestedScene)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisualFilterKind {
    ChromaKey,
    ColorCorrection,
    Sharpen,
    RoundedCorners,
    Border,
    ApplyLut,
}

impl VisualFilterKind {
    pub fn bridge_key(self) -> &'static str {
        match self {
            Self::ChromaKey => "chroma_key",
            Self::ColorCorrection => "color_correction",
            Self::Sharpen => "sharpen",
            Self::RoundedCorners => "rounded_corners",
            Self::Border => "border",
            Self::ApplyLut => "apply_lut",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ChromaKey => "Chroma Key",
            Self::ColorCorrection => "Color Correction",
            Self::Sharpen => "Sharpen",
            Self::RoundedCorners => "Rounded Corners",
            Self::Border => "Border",
            Self::ApplyLut => "Apply LUT",
        }
    }

    pub const ALL: [Self; 6] = [
        Self::ChromaKey,
        Self::ColorCorrection,
        Self::Sharpen,
        Self::RoundedCorners,
        Self::Border,
        Self::ApplyLut,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VisualFilterConfig {
    pub id: String,
    pub name: String,
    pub kind: VisualFilterKind,
    #[serde(default = "default_true")]
    pub enabled: bool,
    // Chroma Key / Border color as [R, G, B, A]
    #[serde(default = "default_chroma_color")]
    pub color: [u8; 4],
    #[serde(default = "default_similarity")]
    pub similarity: f32,
    #[serde(default = "default_smoothness")]
    pub smoothness: f32,
    #[serde(default = "default_spill")]
    pub spill: f32,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    #[serde(default)]
    pub gamma: f32,
    #[serde(default)]
    pub contrast: f32,
    #[serde(default)]
    pub brightness: f32,
    #[serde(default)]
    pub saturation: f32,
    #[serde(default)]
    pub hue_shift: f32,
    #[serde(default = "default_sharpness")]
    pub sharpness: f32,
    #[serde(default = "default_corner_radius")]
    pub radius: f32,
    #[serde(default = "default_border_width")]
    pub border_width: f32,
    #[serde(default)]
    pub lut_path: String,
    #[serde(default = "default_one")]
    pub lut_amount: f32,
}

fn default_true() -> bool {
    true
}
fn default_one() -> f32 {
    1.0
}
fn default_chroma_color() -> [u8; 4] {
    [0, 255, 0, 255]
}
fn default_similarity() -> f32 {
    35.0
}
fn default_smoothness() -> f32 {
    8.0
}
fn default_spill() -> f32 {
    10.0
}
fn default_opacity() -> f32 {
    100.0
}
fn default_sharpness() -> f32 {
    0.08
}
fn default_corner_radius() -> f32 {
    24.0
}
fn default_border_width() -> f32 {
    4.0
}
fn default_color_source_rgba() -> [u8; 4] {
    [30, 64, 175, 255]
}
fn default_text_font_family() -> String {
    "Segoe UI".into()
}
fn default_text_font_size() -> u32 {
    48
}
fn default_text_color() -> [u8; 4] {
    [255, 255, 255, 255]
}
fn default_text_outline_color() -> [u8; 4] {
    [0, 0, 0, 220]
}
fn default_slideshow_interval() -> f32 {
    5.0
}
fn default_audio_monitor_type() -> i32 {
    1
}
fn default_record_format() -> String {
    "mp4".into()
}

impl VisualFilterConfig {
    pub fn new(id: String, kind: VisualFilterKind) -> Self {
        let color = match kind {
            VisualFilterKind::Border => [225, 29, 72, 255],
            _ => [0, 255, 0, 255],
        };
        Self {
            id,
            name: kind.label().into(),
            kind,
            enabled: true,
            color,
            similarity: 35.0,
            smoothness: 8.0,
            spill: 10.0,
            opacity: 100.0,
            gamma: 0.0,
            contrast: 0.0,
            brightness: 0.0,
            saturation: 0.0,
            hue_shift: 0.0,
            sharpness: 0.08,
            radius: 24.0,
            border_width: 4.0,
            lut_path: String::new(),
            lut_amount: 1.0,
        }
    }

    pub fn to_bridge_json(&self) -> Value {
        let rgb =
            ((self.color[0] as u32) << 16) | ((self.color[1] as u32) << 8) | (self.color[2] as u32);
        json!({
            "id": self.id,
            "kind": self.kind.bridge_key(),
            "enabled": self.enabled,
            "color": rgb,
            "similarity": self.similarity,
            "smoothness": self.smoothness,
            "spill": self.spill,
            "opacity": self.opacity,
            "gamma": self.gamma,
            "contrast": self.contrast,
            "brightness": self.brightness,
            "saturation": self.saturation,
            "hueShift": self.hue_shift,
            "sharpness": self.sharpness,
            "radius": self.radius,
            "width": self.border_width,
            "filePath": self.lut_path,
            "amount": self.lut_amount,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObsLayer {
    pub id: String,
    pub name: String,
    pub kind: LayerKind,
    pub source_key: String,
    pub payload: Value,
    pub image_path: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub source_width: f32,
    pub source_height: f32,
    pub crop_left: f32,
    pub crop_top: f32,
    pub crop_right: f32,
    pub crop_bottom: f32,
    pub visible: bool,
    pub locked: bool,
    pub flip_h: bool,
    pub flip_v: bool,
    pub show_cursor: bool,
    pub force_winrt: bool,
    pub forbid_game_inject: bool,
    pub camera_fps: i32,
    #[serde(default)]
    pub filters: Vec<VisualFilterConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(default)]
    pub group_collapsed: bool,
    #[serde(default = "default_color_source_rgba")]
    pub color_rgba: [u8; 4],
    #[serde(default)]
    pub text_content: String,
    #[serde(default = "default_text_font_family")]
    pub text_font_family: String,
    #[serde(default = "default_text_font_size")]
    pub text_font_size: u32,
    #[serde(default)]
    pub text_bold: bool,
    #[serde(default)]
    pub text_italic: bool,
    #[serde(default = "default_text_color")]
    pub text_color: [u8; 4],
    #[serde(default)]
    pub text_bg_color: [u8; 4],
    #[serde(default = "default_true")]
    pub text_outline: bool,
    #[serde(default = "default_text_outline_color")]
    pub text_outline_color: [u8; 4],
    #[serde(default)]
    pub media_path: String,
    #[serde(default = "default_true")]
    pub media_loop: bool,
    #[serde(default = "default_true")]
    pub media_hard_decode: bool,
    #[serde(default)]
    pub media_restart_on_active: bool,
    #[serde(default = "default_one")]
    pub media_volume: f32,
    #[serde(default)]
    pub media_muted: bool,
    #[serde(default)]
    pub slideshow_paths: Vec<String>,
    #[serde(default = "default_slideshow_interval")]
    pub slideshow_interval_sec: f32,
    #[serde(default = "default_true")]
    pub slideshow_loop: bool,
    #[serde(default)]
    pub slideshow_index: usize,
    #[serde(default)]
    pub nested_scene_id: String,
}

impl Default for ObsLayer {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            kind: LayerKind::Monitor,
            source_key: String::new(),
            payload: json!({}),
            image_path: String::new(),
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
            source_width: 1920.0,
            source_height: 1080.0,
            crop_left: 0.0,
            crop_top: 0.0,
            crop_right: 0.0,
            crop_bottom: 0.0,
            visible: true,
            locked: false,
            flip_h: false,
            flip_v: false,
            show_cursor: true,
            force_winrt: true,
            forbid_game_inject: false,
            camera_fps: 30,
            filters: Vec::new(),
            group_id: None,
            group_collapsed: false,
            color_rgba: default_color_source_rgba(),
            text_content: String::new(),
            text_font_family: default_text_font_family(),
            text_font_size: default_text_font_size(),
            text_bold: false,
            text_italic: false,
            text_color: default_text_color(),
            text_bg_color: [0, 0, 0, 0],
            text_outline: true,
            text_outline_color: default_text_outline_color(),
            media_path: String::new(),
            media_loop: true,
            media_hard_decode: true,
            media_restart_on_active: false,
            media_volume: 1.0,
            media_muted: false,
            slideshow_paths: Vec::new(),
            slideshow_interval_sec: default_slideshow_interval(),
            slideshow_loop: true,
            slideshow_index: 0,
            nested_scene_id: String::new(),
        }
    }
}

impl ObsLayer {
    pub fn to_bridge_json(&self) -> Value {
        let filters: Vec<Value> = self
            .filters
            .iter()
            .map(VisualFilterConfig::to_bridge_json)
            .collect();
        let active_image = if self.kind == LayerKind::ImageSlideshow
            && let Some(p) = self
                .slideshow_paths
                .get(self.slideshow_index)
                .or_else(|| self.slideshow_paths.first())
        {
            p.clone()
        } else {
            self.image_path.clone()
        };
        json!({
            "id": self.id,
            "name": self.name,
            "kind": self.kind.bridge_key(),
            "sourceKey": self.source_key,
            "payload": self.payload,
            "imagePath": active_image,
            "mediaPath": self.media_path,
            "mediaLoop": self.media_loop,
            "mediaHardDecode": self.media_hard_decode,
            "mediaRestartOnActive": self.media_restart_on_active,
            "mediaVolume": self.media_volume,
            "mediaMuted": self.media_muted,
            "x": self.x,
            "y": self.y,
            "width": self.width,
            "height": self.height,
            "sourceWidth": self.source_width,
            "sourceHeight": self.source_height,
            "cropLeft": self.crop_left,
            "cropTop": self.crop_top,
            "cropRight": self.crop_right,
            "cropBottom": self.crop_bottom,
            "visible": self.visible,
            "locked": self.locked,
            "flipH": self.flip_h,
            "flipV": self.flip_v,
            "showCursor": self.show_cursor,
            "forceWinrt": self.force_winrt,
            "forbidGameInject": self.forbid_game_inject,
            "cameraFps": self.camera_fps,
            "filters": filters,
        })
    }

    pub fn fit_to_canvas(&mut self, canvas_w: f32, canvas_h: f32) {
        let eff_w = (self.source_width - self.crop_left - self.crop_right).max(16.0);
        let eff_h = (self.source_height - self.crop_top - self.crop_bottom).max(16.0);
        let scale = (canvas_w / eff_w).min(canvas_h / eff_h);
        self.width = (eff_w * scale).round();
        self.height = (eff_h * scale).round();
        self.x = ((canvas_w - self.width) * 0.5).round();
        self.y = ((canvas_h - self.height) * 0.5).round();
    }

    pub fn fill_to_canvas(&mut self, canvas_w: f32, canvas_h: f32) {
        let src_w = self.source_width.max(16.0);
        let src_h = self.source_height.max(16.0);
        let cw = canvas_w.max(16.0);
        let ch = canvas_h.max(16.0);
        let src_aspect = src_w / src_h;
        let canvas_aspect = cw / ch;

        self.x = 0.0;
        self.y = 0.0;
        self.width = cw;
        self.height = ch;
        self.crop_left = 0.0;
        self.crop_right = 0.0;
        self.crop_top = 0.0;
        self.crop_bottom = 0.0;

        if (src_aspect - canvas_aspect).abs() > 1e-4 {
            if src_aspect > canvas_aspect {
                let vis_w = (src_h * canvas_aspect).clamp(16.0, src_w);
                let crop_each = ((src_w - vis_w) * 0.5).max(0.0);
                self.crop_left = crop_each;
                self.crop_right = crop_each;
            } else {
                let vis_h = (src_w / canvas_aspect).clamp(16.0, src_h);
                let crop_each = ((src_h - vis_h) * 0.5).max(0.0);
                self.crop_top = crop_each;
                self.crop_bottom = crop_each;
            }
        }
    }

    pub fn apply_default_framing(&mut self, canvas_w: f32, canvas_h: f32) {
        self.crop_left = 0.0;
        self.crop_top = 0.0;
        self.crop_right = 0.0;
        self.crop_bottom = 0.0;
        if self.kind == LayerKind::Game
            && should_fill_new_game_layer(self.source_width, self.source_height, canvas_w, canvas_h)
        {
            self.fill_to_canvas(canvas_w, canvas_h);
        } else {
            self.fit_to_canvas(canvas_w, canvas_h);
        }
    }

    pub fn stretch_to_canvas(&mut self, canvas_w: f32, canvas_h: f32) {
        self.x = 0.0;
        self.y = 0.0;
        self.width = canvas_w;
        self.height = canvas_h;
    }

    pub fn center_on_canvas(&mut self, canvas_w: f32, canvas_h: f32) {
        self.x = ((canvas_w - self.width) * 0.5).round();
        self.y = ((canvas_h - self.height) * 0.5).round();
    }

    pub fn reset_crop_and_transform(&mut self, canvas_w: f32, canvas_h: f32) {
        self.crop_left = 0.0;
        self.crop_top = 0.0;
        self.crop_right = 0.0;
        self.crop_bottom = 0.0;
        self.flip_h = false;
        self.flip_v = false;
        self.fit_to_canvas(canvas_w, canvas_h);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObsScene {
    pub id: String,
    pub name: String,
    // Ordered bottom-to-top (index 0 = background, last = top-most overlay)
    pub layers: Vec<ObsLayer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioChannelKind {
    Mic,
    Speaker,
    App,
}

impl AudioChannelKind {
    pub fn bridge_key(self) -> &'static str {
        match self {
            Self::Mic => "mic",
            Self::Speaker => "speaker",
            Self::App => "app",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mic => "Microphone",
            Self::Speaker => "Desktop Audio",
            Self::App => "App Audio",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AppAudioTarget {
    #[serde(default)]
    pub pid: u64,
    #[serde(default, rename = "exeName")]
    pub exe_name: String,
    #[serde(default, rename = "windowTitle")]
    pub window_title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameTag {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoostCard {
    pub id: String,
    pub task_id: String,
    pub name: String,
    pub status: i64,
    pub expire_time: i64,
    pub effective_duration_sec: i64,
    pub card_source: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncedLayerInfo {
    pub id: String,
    pub source_width: f32,
    pub source_height: f32,
    pub method: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SceneTransitionKind {
    Cut,
    #[default]
    Fade,
    Slide,
    Swipe,
    FadeToColor,
}

impl SceneTransitionKind {
    pub fn bridge_key(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Fade => "fade",
            Self::Slide => "slide",
            Self::Swipe => "swipe",
            Self::FadeToColor => "fade_to_color",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cut => "Cut",
            Self::Fade => "Fade",
            Self::Slide => "Slide",
            Self::Swipe => "Swipe",
            Self::FadeToColor => "Fade to Color",
        }
    }

    pub const ALL: [Self; 5] = [
        Self::Cut,
        Self::Fade,
        Self::Slide,
        Self::Swipe,
        Self::FadeToColor,
    ];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneTransitionConfig {
    #[serde(default)]
    pub kind: SceneTransitionKind,
    #[serde(default = "default_transition_ms")]
    pub duration_ms: u32,
    #[serde(default)]
    pub direction: i32,
    #[serde(default)]
    pub color: [u8; 4],
}

fn default_transition_ms() -> u32 {
    300
}

impl Default for SceneTransitionConfig {
    fn default() -> Self {
        Self {
            kind: SceneTransitionKind::Fade,
            duration_ms: 300,
            direction: 0,
            color: [0, 0, 0, 255],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionLayerDraw {
    pub rect: Rect,
    pub uv: Rect,
    pub alpha: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionComposite {
    pub from: Option<TransitionLayerDraw>,
    pub to: Option<TransitionLayerDraw>,
    pub overlay_color: Option<([u8; 3], f32)>,
}

/// Smooth ease-in-out sine matching MediaSDK's `TRANSITION_PROGRESS_FUNCTION_EASE_IN_OUT_SINE`.
pub fn ease_in_out_sine(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    0.5 * (1.0 - (std::f32::consts::PI * x).cos())
}

/// Computes pure frame-by-frame compositing geometry for OBS-style scene transitions.
pub fn compute_transition_composite(
    stage: Rect,
    kind: SceneTransitionKind,
    direction: i32,
    color: [u8; 4],
    raw_progress: f32,
) -> TransitionComposite {
    let full_uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    let full = |alpha: f32| TransitionLayerDraw {
        rect: stage,
        uv: full_uv,
        alpha,
    };
    let raw = raw_progress.clamp(0.0, 1.0);
    if raw >= 1.0 || kind == SceneTransitionKind::Cut {
        return TransitionComposite {
            from: None,
            to: Some(full(1.0)),
            overlay_color: None,
        };
    }

    match kind {
        SceneTransitionKind::Cut => TransitionComposite {
            from: None,
            to: Some(full(1.0)),
            overlay_color: None,
        },
        SceneTransitionKind::Fade => {
            let p = ease_in_out_sine(raw);
            TransitionComposite {
                from: Some(full(1.0)),
                to: Some(full(p)),
                overlay_color: None,
            }
        }
        SceneTransitionKind::FadeToColor => {
            let rgb = [color[0], color[1], color[2]];
            if raw < 0.5 {
                let k = ease_in_out_sine(raw * 2.0);
                TransitionComposite {
                    from: Some(full(1.0)),
                    to: None,
                    overlay_color: Some((rgb, k)),
                }
            } else {
                let k = ease_in_out_sine((raw - 0.5) * 2.0);
                TransitionComposite {
                    from: None,
                    to: Some(full(1.0)),
                    overlay_color: Some((rgb, 1.0 - k)),
                }
            }
        }
        SceneTransitionKind::Slide => {
            let p = ease_in_out_sine(raw);
            let w = stage.width();
            let h = stage.height();
            let (dx, dy) = match direction {
                1 => (w, 0.0),  // Right
                2 => (0.0, -h), // Up
                3 => (0.0, h),  // Down
                _ => (-w, 0.0), // Left
            };
            TransitionComposite {
                from: Some(TransitionLayerDraw {
                    rect: stage.translate(Vec2::new(dx * p, dy * p)),
                    uv: full_uv,
                    alpha: 1.0,
                }),
                to: Some(TransitionLayerDraw {
                    rect: stage.translate(Vec2::new(dx * (p - 1.0), dy * (p - 1.0))),
                    uv: full_uv,
                    alpha: 1.0,
                }),
                overlay_color: None,
            }
        }
        SceneTransitionKind::Swipe => {
            let p = ease_in_out_sine(raw);
            let w = stage.width();
            let h = stage.height();
            let to = if p > 0.0005 {
                let (rect, uv) = match direction {
                    1 => (
                        // Right: reveal left -> right
                        Rect::from_min_max(stage.min, Pos2::new(stage.min.x + w * p, stage.max.y)),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(p, 1.0)),
                    ),
                    2 => (
                        // Up: reveal bottom -> top
                        Rect::from_min_max(Pos2::new(stage.min.x, stage.max.y - h * p), stage.max),
                        Rect::from_min_max(Pos2::new(0.0, 1.0 - p), Pos2::new(1.0, 1.0)),
                    ),
                    3 => (
                        // Down: reveal top -> bottom
                        Rect::from_min_max(stage.min, Pos2::new(stage.max.x, stage.min.y + h * p)),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, p)),
                    ),
                    _ => (
                        // Left: reveal right -> left
                        Rect::from_min_max(Pos2::new(stage.max.x - w * p, stage.min.y), stage.max),
                        Rect::from_min_max(Pos2::new(1.0 - p, 0.0), Pos2::new(1.0, 1.0)),
                    ),
                };
                Some(TransitionLayerDraw {
                    rect,
                    uv,
                    alpha: 1.0,
                })
            } else {
                None
            };
            TransitionComposite {
                from: Some(full(1.0)),
                to,
                overlay_color: None,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AudioMixerLayout {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CanvasZoomMode {
    ScaleToWindow,
    Manual(f32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioFilterClipboard {
    pub ans_option: i32,
    pub agc_option: i32,
    pub aec_option: i32,
    pub mono: bool,
    pub sync_offset_ms: u32,
    pub balance: f32,
    pub monitor_type: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObsAudioChannel {
    pub id: String,
    pub name: String,
    pub kind: AudioChannelKind,
    pub device_id: String,
    pub device_payload: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<AppAudioTarget>,
    pub volume: f32, // 0.0 .. 2.0 (1.0 = 0.0 dB / 100%)
    pub muted: bool,
    pub sync_offset_ms: u32,
    pub mono: bool,
    pub ans_option: i32, // 0=Off, 1=Low, 2=Med, 3=High, 5=Auto
    pub agc_option: i32, // 0=Auto, 1=Off, 2=On
    #[serde(default)]
    pub aec_option: i32, // 0=Off, 1=On, 2=Auto
    #[serde(default)]
    pub balance: f32, // -1.0 (Left) .. 0.0 (Center) .. +1.0 (Right)
    #[serde(default = "default_audio_monitor_type")]
    pub monitor_type: i32, // 1=Monitor Off (Stream Only), 2=Monitor Only, 3=Monitor and Output
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub hidden: bool,
}

impl Default for ObsAudioChannel {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            kind: AudioChannelKind::Mic,
            device_id: DEFAULT_AUDIO_DEVICE_ID.into(),
            device_payload: default_audio_device_payload("Default"),
            target: None,
            volume: 1.0,
            muted: false,
            sync_offset_ms: 0,
            mono: false,
            ans_option: 0,
            agc_option: 1,
            aec_option: 0,
            balance: 0.0,
            monitor_type: 1,
            locked: false,
            hidden: false,
        }
    }
}

impl ObsAudioChannel {
    pub fn copy_filters(&self) -> AudioFilterClipboard {
        AudioFilterClipboard {
            ans_option: self.ans_option,
            agc_option: self.agc_option,
            aec_option: self.aec_option,
            mono: self.mono,
            sync_offset_ms: self.sync_offset_ms,
            balance: self.balance,
            monitor_type: self.monitor_type,
        }
    }

    pub fn paste_filters(&mut self, clip: &AudioFilterClipboard) {
        self.ans_option = clip.ans_option;
        self.agc_option = clip.agc_option;
        self.aec_option = clip.aec_option;
        self.mono = clip.mono;
        self.sync_offset_ms = clip.sync_offset_ms;
        self.balance = clip.balance.clamp(-1.0, 1.0);
        self.monitor_type = clip.monitor_type.clamp(1, 3);
    }
    pub fn effective_app_target(&self) -> Option<AppAudioTarget> {
        if self.kind != AudioChannelKind::App {
            return None;
        }
        if let Some(target) = &self.target {
            return Some(target.clone());
        }
        let target =
            app_target_from_audio_payload(&self.device_payload, &self.device_id, &self.name);
        if target.exe_name.is_empty() && target.pid == 0 && target.window_title.is_empty() {
            None
        } else {
            Some(target)
        }
    }

    pub fn to_bridge_json(&self) -> Value {
        let mut dev = self.device_payload.clone();
        if !dev.is_object() {
            dev = json!({});
        }
        if let Some(obj) = dev.as_object_mut() {
            if self.device_id == DEFAULT_AUDIO_DEVICE_ID {
                obj.insert("id".into(), Value::String(DEFAULT_AUDIO_DEVICE_ID.into()));
                if obj
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .is_empty()
                {
                    obj.insert("name".into(), Value::String("Default".into()));
                }
            } else if !self.device_id.is_empty()
                && obj
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .is_empty()
            {
                obj.insert("id".into(), Value::String(self.device_id.clone()));
            }
        }
        let mut out = json!({
            "id": self.id,
            "name": self.name,
            "kind": self.kind.bridge_key(),
            "device": dev,
            "volume": self.volume,
            "muted": self.muted,
            "syncOffsetMs": self.sync_offset_ms,
            "mono": self.mono,
            "ansOption": self.ans_option,
            "agcOption": self.agc_option,
            "aecOption": self.aec_option,
            "balance": self.balance,
            "monitorType": self.monitor_type,
        });
        if self.kind == AudioChannelKind::App
            && let Some(target) = self.effective_app_target()
            && let Some(obj) = out.as_object_mut()
        {
            obj.insert(
                "target".into(),
                json!({
                    "pid": target.pid,
                    "exeName": target.exe_name,
                    "windowTitle": target.window_title,
                }),
            );
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObsProfile {
    pub scenes: Vec<ObsScene>,
    pub active_scene_idx: usize,
    pub audio_channels: Vec<ObsAudioChannel>,
    #[serde(default)]
    pub audio_default_migrated: bool,
    pub room_title: String,
    pub is_game_topic: bool,
    pub game_tag_id: String,
    #[serde(default)]
    pub game_tag_name: String,
    #[serde(default)]
    pub cached_game_tags: Vec<GameTag>,
    pub is_portrait: bool,
    pub width: i32,
    pub height: i32,
    pub fps: i32,
    pub bitrate_kbps: i32,
    pub audio_bitrate_kbps: i32,
    pub video_codec_name: String,
    pub auto_adapt_enabled: bool,
    pub preview_enabled: bool,
    pub probe_upload_mbps: f64,
    #[serde(default)]
    pub last_nickname: String,
    #[serde(default)]
    pub last_uid: String,
    #[serde(default)]
    pub transition: SceneTransitionConfig,
    #[serde(default)]
    pub mixer_layout: AudioMixerLayout,
    #[serde(default)]
    pub record_output_dir: String,
    #[serde(default = "default_record_format")]
    pub record_format: String,
    #[serde(default)]
    pub record_bitrate_kbps: i32,
    #[serde(default)]
    pub eco_mode: bool,
    #[serde(default = "default_true")]
    pub show_live_feed: bool,
    #[serde(default)]
    pub live_feed_settings: LiveFeedSettings,
    #[serde(default)]
    pub hotkeys: HotkeyMap,
}

pub const MAX_LIVE_FEED_ITEMS: usize = 300;
const MAX_LIKED_USER_CACHE: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveFeedKind {
    Chat,
    HostChat,
    Gift,
    Follow,
    Share,
    Like,
    Join,
    Subscribe,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LiveFeedFilter {
    #[default]
    All,
    Chat,
    Gifts,
    Activity,
}

impl LiveFeedFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Chat, Self::Gifts, Self::Activity];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Chat => "Chat",
            Self::Gifts => "Gifts",
            Self::Activity => "Activity",
        }
    }

    pub fn matches(self, kind: LiveFeedKind) -> bool {
        match self {
            Self::All => true,
            Self::Chat => matches!(kind, LiveFeedKind::Chat | LiveFeedKind::HostChat),
            Self::Gifts => matches!(kind, LiveFeedKind::Gift),
            Self::Activity => matches!(
                kind,
                LiveFeedKind::Follow
                    | LiveFeedKind::Share
                    | LiveFeedKind::Like
                    | LiveFeedKind::Join
                    | LiveFeedKind::Subscribe
                    | LiveFeedKind::System
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveFeedSettings {
    #[serde(default)]
    pub filter: LiveFeedFilter,
    #[serde(default)]
    pub light_cards: bool,
    #[serde(default = "default_true")]
    pub auto_scroll: bool,
    #[serde(default = "default_true")]
    pub show_chat: bool,
    #[serde(default = "default_true")]
    pub show_gifts: bool,
    #[serde(default = "default_true")]
    pub show_follows_shares: bool,
    #[serde(default = "default_true")]
    pub show_likes: bool,
    #[serde(default = "default_true")]
    pub show_joins: bool,
}

impl Default for LiveFeedSettings {
    fn default() -> Self {
        Self {
            filter: LiveFeedFilter::All,
            light_cards: false,
            auto_scroll: true,
            show_chat: true,
            show_gifts: true,
            show_follows_shares: true,
            show_likes: true,
            show_joins: true,
        }
    }
}

impl LiveFeedSettings {
    pub fn matches(&self, kind: LiveFeedKind) -> bool {
        if !self.filter.matches(kind) {
            return false;
        }
        match kind {
            LiveFeedKind::Chat | LiveFeedKind::HostChat => self.show_chat,
            LiveFeedKind::Gift => self.show_gifts,
            LiveFeedKind::Follow | LiveFeedKind::Share | LiveFeedKind::Subscribe => {
                self.show_follows_shares
            }
            LiveFeedKind::Like => self.show_likes,
            LiveFeedKind::Join => self.show_joins,
            LiveFeedKind::System => true,
        }
    }

    pub fn is_filtered(&self) -> bool {
        self.filter != LiveFeedFilter::All
            || !self.show_chat
            || !self.show_gifts
            || !self.show_follows_shares
            || !self.show_likes
            || !self.show_joins
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveFeedItem {
    pub id: String,
    pub kind: LiveFeedKind,
    pub user_id: String,
    pub username: String,
    pub display_id: String,
    pub text: String,
    pub gift_id: String,
    pub gift_name: String,
    pub group_id: String,
    pub count: u64,
    pub diamonds: u64,
    pub repeat_end: bool,
    pub avatar_url: String,
    pub avatar_fallback_urls: Vec<String>,
    pub is_follower: bool,
    pub badge_level: u32,
    pub fan_tier: String,
}

#[derive(Debug, Clone, Default)]
pub struct LiveFeedState {
    pub items: VecDeque<LiveFeedItem>,
    liked_users: VecDeque<String>,
    pub viewer_count: u64,
    pub total_likes: u64,
    pub total_diamonds: u64,
    pub follow_count: u64,
    pub share_count: u64,
    pub connected: bool,
    pub transport: String,
    pub unread_while_scrolled: usize,
    next_seq: u64,
}

impl LiveFeedState {
    fn gen_id(&mut self, prefix: &str) -> String {
        self.next_seq = self.next_seq.saturating_add(1);
        format!("{prefix}_{}", self.next_seq)
    }
    pub fn reset_for_new_room(&mut self) {
        self.items.clear();
        self.liked_users.clear();
        self.viewer_count = 0;
        self.total_likes = 0;
        self.total_diamonds = 0;
        self.follow_count = 0;
        self.share_count = 0;
        self.connected = false;
        self.transport.clear();
        self.unread_while_scrolled = 0;
    }

    pub fn clear_messages(&mut self) {
        self.items.clear();
        self.liked_users.clear();
        self.unread_while_scrolled = 0;
    }

    fn push_bounded(&mut self, item: LiveFeedItem) {
        if self.items.len() >= MAX_LIVE_FEED_ITEMS {
            self.items.pop_front();
        }
        self.items.push_back(item);
    }

    pub fn push_host_chat(&mut self, nickname: &str, avatar_url: &str, content: &str) {
        let text = content.trim();
        if text.is_empty() {
            return;
        }
        let user = if nickname.trim().is_empty() {
            "Host"
        } else {
            nickname.trim()
        };
        let id = self.gen_id("host_chat");
        self.push_bounded(LiveFeedItem {
            id,
            kind: LiveFeedKind::HostChat,
            user_id: String::new(),
            username: user.to_string(),
            display_id: String::new(),
            text: text.to_string(),
            gift_id: String::new(),
            gift_name: String::new(),
            group_id: String::new(),
            count: 1,
            diamonds: 0,
            repeat_end: true,
            avatar_url: avatar_url.trim().to_string(),
            avatar_fallback_urls: Vec::new(),
            is_follower: false,
            badge_level: 0,
            fan_tier: String::new(),
        });
    }

    pub fn ingest_im_events(&mut self, data: &Value, host_uid: &str) -> usize {
        if let Some(v) = data["viewerCount"].as_u64() {
            self.viewer_count = v;
        }
        if let Some(l) = data["totalLikes"].as_u64()
            && l >= self.total_likes
        {
            self.total_likes = l;
        }
        if let Some(t) = data["transport"].as_str()
            && !t.is_empty()
        {
            self.transport = t.to_string();
            self.connected = true;
        }

        let Some(events) = data["events"].as_array() else {
            return 0;
        };
        let mut added = 0usize;

        for ev in events {
            let kind_str = ev["kind"].as_str().unwrap_or("");
            let msg_id = ev["msgId"].as_str().unwrap_or("").to_string();
            let user_id = ev["userId"].as_str().unwrap_or("").to_string();
            let username = ev["username"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Viewer")
                .trim()
                .to_string();
            let display_id = ev["displayId"].as_str().unwrap_or("").trim().to_string();
            let text = ev["text"].as_str().unwrap_or("").trim().to_string();
            let avatar_url = ev["avatarUrl"].as_str().unwrap_or("").trim().to_string();
            let avatar_fallback_urls: Vec<String> = ev["avatarUrls"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && *s != avatar_url.as_str())
                        .take(3)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let is_follower = ev["isFollower"].as_bool().unwrap_or(false);
            let badge_level = ev["badgeLevel"].as_u64().unwrap_or(0).min(999) as u32;
            let fan_tier = ev["fanTier"].as_str().unwrap_or("").trim().to_string();

            match kind_str {
                "chat" => {
                    if text.is_empty() {
                        continue;
                    }
                    // Host's own replies are already shown optimistically on send
                    if !host_uid.is_empty() && user_id == host_uid {
                        continue;
                    }
                    let id = if msg_id.is_empty() {
                        self.gen_id("chat")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::Chat,
                        user_id,
                        username,
                        display_id,
                        text,
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count: 1,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url,
                        avatar_fallback_urls,
                        is_follower,
                        badge_level,
                        fan_tier,
                    });
                    added += 1;
                }
                "gift" => {
                    let gift_id = ev["giftId"].as_str().unwrap_or("").to_string();
                    let gift_name = ev["giftName"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("Gift")
                        .trim()
                        .to_string();
                    let group_id = ev["groupId"].as_str().unwrap_or("").to_string();
                    let count = ev["count"].as_u64().unwrap_or(1).max(1);
                    let diamonds = ev["diamonds"].as_u64().unwrap_or(0);
                    let repeat_end = ev["repeatEnd"].as_bool().unwrap_or(false);
                    let is_combo = ev["isCombo"].as_bool().unwrap_or(false);

                    // Merge live combo streak in-place when same sender + gift + group is still active
                    let merged = if is_combo {
                        self.items
                            .iter_mut()
                            .rev()
                            .take(40)
                            .find(|it| {
                                it.kind == LiveFeedKind::Gift
                                    && !it.repeat_end
                                    && it.user_id == user_id
                                    && it.gift_id == gift_id
                                    && (group_id.is_empty() || it.group_id == group_id)
                            })
                            .map(|existing| {
                                let delta_diamonds = diamonds.saturating_sub(existing.diamonds);
                                self.total_diamonds =
                                    self.total_diamonds.saturating_add(delta_diamonds);
                                existing.count = existing.count.max(count);
                                existing.diamonds = existing.diamonds.max(diamonds);
                                existing.repeat_end = repeat_end;
                                if existing.avatar_url.is_empty() && !avatar_url.is_empty() {
                                    existing.avatar_url = avatar_url.clone();
                                    existing.avatar_fallback_urls = avatar_fallback_urls.clone();
                                }
                            })
                            .is_some()
                    } else {
                        false
                    };

                    if !merged {
                        self.total_diamonds = self.total_diamonds.saturating_add(diamonds);
                        let id = if msg_id.is_empty() {
                            self.gen_id("gift")
                        } else {
                            msg_id
                        };
                        self.push_bounded(LiveFeedItem {
                            id,
                            kind: LiveFeedKind::Gift,
                            user_id,
                            username,
                            display_id,
                            text: format!("sent {gift_name}"),
                            gift_id,
                            gift_name,
                            group_id,
                            count,
                            diamonds,
                            repeat_end: repeat_end || !is_combo,
                            avatar_url,
                            avatar_fallback_urls,
                            is_follower,
                            badge_level,
                            fan_tier,
                        });
                        added += 1;
                    }
                }
                "follow" => {
                    self.follow_count = self.follow_count.saturating_add(1);
                    let id = if msg_id.is_empty() {
                        self.gen_id("follow")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::Follow,
                        user_id,
                        username,
                        display_id,
                        text: "followed you".into(),
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count: 1,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url,
                        avatar_fallback_urls,
                        is_follower: true,
                        badge_level,
                        fan_tier,
                    });
                    added += 1;
                }
                "share" => {
                    self.share_count = self.share_count.saturating_add(1);
                    let id = if msg_id.is_empty() {
                        self.gen_id("share")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::Share,
                        user_id,
                        username,
                        display_id,
                        text: "shared the LIVE".into(),
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count: 1,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url,
                        avatar_fallback_urls,
                        is_follower,
                        badge_level,
                        fan_tier,
                    });
                    added += 1;
                }
                "like" => {
                    let count = ev["count"].as_u64().unwrap_or(1).max(1);
                    if let Some(tot) = ev["totalLikes"].as_u64()
                        && tot >= self.total_likes
                    {
                        self.total_likes = tot;
                    }
                    // Match OG 8504.a255e9e0.js: show each liker once per 300-user window
                    let like_key = if !user_id.is_empty() {
                        user_id.clone()
                    } else {
                        username.clone()
                    };
                    if self.liked_users.iter().any(|u| u == &like_key) {
                        continue;
                    }
                    if self.liked_users.len() >= MAX_LIKED_USER_CACHE {
                        self.liked_users.pop_front();
                    }
                    self.liked_users.push_back(like_key);
                    let id = if msg_id.is_empty() {
                        self.gen_id("like")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::Like,
                        user_id,
                        username,
                        display_id,
                        text: "liked the LIVE".into(),
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url,
                        avatar_fallback_urls,
                        is_follower,
                        badge_level,
                        fan_tier,
                    });
                    added += 1;
                }
                "join" => {
                    let count = ev["count"].as_u64().unwrap_or(0);
                    let id = if msg_id.is_empty() {
                        self.gen_id("join")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::Join,
                        user_id,
                        username,
                        display_id,
                        text: "joined".into(),
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url,
                        avatar_fallback_urls,
                        is_follower,
                        badge_level,
                        fan_tier,
                    });
                    added += 1;
                }
                "subscribe" => {
                    let months = ev["count"].as_u64().unwrap_or(1).max(1);
                    let txt = if text.is_empty() {
                        if months > 1 {
                            format!("subscribed ({months} months)")
                        } else {
                            "subscribed".into()
                        }
                    } else {
                        text
                    };
                    let id = if msg_id.is_empty() {
                        self.gen_id("sub")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::Subscribe,
                        user_id,
                        username,
                        display_id,
                        text: txt,
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count: months,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url,
                        avatar_fallback_urls,
                        is_follower: true,
                        badge_level,
                        fan_tier,
                    });
                    added += 1;
                }
                "system" => {
                    if text.is_empty() {
                        continue;
                    }
                    let id = if msg_id.is_empty() {
                        self.gen_id("sys")
                    } else {
                        msg_id
                    };
                    self.push_bounded(LiveFeedItem {
                        id,
                        kind: LiveFeedKind::System,
                        user_id: String::new(),
                        username: "TikTok LIVE".into(),
                        display_id: String::new(),
                        text,
                        gift_id: String::new(),
                        gift_name: String::new(),
                        group_id: String::new(),
                        count: 0,
                        diamonds: 0,
                        repeat_end: true,
                        avatar_url: String::new(),
                        avatar_fallback_urls: Vec::new(),
                        is_follower: false,
                        badge_level: 0,
                        fan_tier: String::new(),
                    });
                    added += 1;
                }
                _ => {}
            }
        }
        added
    }

    pub fn populate_demo_preview(&mut self) {
        self.reset_for_new_room();
        self.connected = true;
        self.transport = "ws".into();
        self.viewer_count = 148;
        self.total_likes = 2450;
        let sample = json!({
            "transport": "ws",
            "viewerCount": 148,
            "totalLikes": 2450,
            "events": [
                { "kind": "share", "msgId": "d5", "userId": "14", "username": "Budi", "text": "shared the LIVE", "badgeLevel": 8 },
                { "kind": "subscribe", "msgId": "d7", "userId": "16", "username": "Tia", "count": 3, "text": "subscribed (3 months)", "fanTier": "III", "isFollower": true },
                { "kind": "join", "msgId": "d1", "userId": "11", "username": "Raka", "text": "joined" },
                { "kind": "chat", "msgId": "d3", "userId": "11", "username": "Raka", "text": "Gas mabar Minecraft bang, lancar banget streamnya!", "badgeLevel": 21 },
                { "kind": "follow", "msgId": "d2", "userId": "12", "username": "Dika", "text": "followed the host", "badgeLevel": 21, "fanTier": "IV", "isFollower": true },
                { "kind": "like", "msgId": "d6", "userId": "15", "username": "Sari", "count": 30, "totalLikes": 2480 },
                { "kind": "gift", "msgId": "d4", "userId": "13", "username": "Nadia", "giftId": "5655", "giftName": "Rose", "count": 15, "diamonds": 15, "isCombo": true, "repeatEnd": true, "groupId": "g1", "badgeLevel": 15 }
            ]
        });
        let _ = self.ingest_im_events(&sample, "");
        self.push_host_chat("hayyzeed", "", "Makasih gift & follow-nya guys!");
    }
}

pub fn format_compact_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HotkeyAction {
    ToggleStream,
    ToggleRecord,
    ToggleStudioMode,
    StudioTransition,
    ToggleEcoMode,
    TogglePreview,
    ToggleMuteMic,
    ToggleMuteDesktop,
    FillSource,
    ToggleSourceVisible,
    ToggleSourceLock,
    DuplicateSource,
    RemoveSource,
    RenameScene,
    Undo,
    Redo,
}

impl HotkeyAction {
    pub const ALL: [Self; 16] = [
        Self::ToggleStream,
        Self::ToggleRecord,
        Self::ToggleStudioMode,
        Self::StudioTransition,
        Self::ToggleEcoMode,
        Self::TogglePreview,
        Self::ToggleMuteMic,
        Self::ToggleMuteDesktop,
        Self::FillSource,
        Self::ToggleSourceVisible,
        Self::ToggleSourceLock,
        Self::DuplicateSource,
        Self::RemoveSource,
        Self::RenameScene,
        Self::Undo,
        Self::Redo,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ToggleStream => "Start / Stop Streaming",
            Self::ToggleRecord => "Start / Stop Recording",
            Self::ToggleStudioMode => "Toggle Studio Mode",
            Self::StudioTransition => "Transition Scene",
            Self::ToggleEcoMode => "Toggle Eco Mode",
            Self::TogglePreview => "Toggle Preview",
            Self::ToggleMuteMic => "Mute / Unmute Mic",
            Self::ToggleMuteDesktop => "Mute / Unmute Desktop Audio",
            Self::FillSource => "Fill Source to Canvas",
            Self::ToggleSourceVisible => "Show / Hide Source",
            Self::ToggleSourceLock => "Lock / Unlock Source",
            Self::DuplicateSource => "Duplicate Source",
            Self::RemoveSource => "Remove Source",
            Self::RenameScene => "Rename Scene",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub key: String,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub shift: bool,
}

impl HotkeyBinding {
    pub fn new(key: impl Into<String>, ctrl: bool, alt: bool, shift: bool) -> Self {
        Self {
            key: key.into(),
            ctrl,
            alt,
            shift,
        }
    }

    pub fn display_label(&self) -> String {
        let mut parts = Vec::with_capacity(4);
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        parts.push(self.key.as_str());
        parts.join("+")
    }

    pub fn matches(&self, key_token: &str, ctrl: bool, alt: bool, shift: bool) -> bool {
        self.ctrl == ctrl
            && self.alt == alt
            && self.shift == shift
            && self.key.eq_ignore_ascii_case(key_token)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyMap {
    #[serde(default)]
    pub toggle_stream: Option<HotkeyBinding>,
    #[serde(default)]
    pub toggle_record: Option<HotkeyBinding>,
    #[serde(default)]
    pub toggle_studio_mode: Option<HotkeyBinding>,
    #[serde(default)]
    pub studio_transition: Option<HotkeyBinding>,
    #[serde(default)]
    pub toggle_eco_mode: Option<HotkeyBinding>,
    #[serde(default)]
    pub toggle_preview: Option<HotkeyBinding>,
    #[serde(default)]
    pub toggle_mute_mic: Option<HotkeyBinding>,
    #[serde(default)]
    pub toggle_mute_desktop: Option<HotkeyBinding>,
    #[serde(default = "default_hk_fill")]
    pub fill_source: Option<HotkeyBinding>,
    #[serde(default = "default_hk_visible")]
    pub toggle_source_visible: Option<HotkeyBinding>,
    #[serde(default = "default_hk_lock")]
    pub toggle_source_lock: Option<HotkeyBinding>,
    #[serde(default = "default_hk_duplicate")]
    pub duplicate_source: Option<HotkeyBinding>,
    #[serde(default = "default_hk_remove")]
    pub remove_source: Option<HotkeyBinding>,
    #[serde(default = "default_hk_rename_scene")]
    pub rename_scene: Option<HotkeyBinding>,
    #[serde(default = "default_hk_undo")]
    pub undo: Option<HotkeyBinding>,
    #[serde(default = "default_hk_redo")]
    pub redo: Option<HotkeyBinding>,
}

fn default_hk_fill() -> Option<HotkeyBinding> {
    Some(HotkeyBinding::new("F", false, false, false))
}
fn default_hk_visible() -> Option<HotkeyBinding> {
    Some(HotkeyBinding::new("H", false, false, false))
}
fn default_hk_lock() -> Option<HotkeyBinding> {
    Some(HotkeyBinding::new("L", false, false, false))
}
fn default_hk_duplicate() -> Option<HotkeyBinding> {
    Some(HotkeyBinding::new("D", true, false, false))
}
fn default_hk_remove() -> Option<HotkeyBinding> {
    Some(HotkeyBinding::new("Delete", false, false, false))
}
fn default_hk_rename_scene() -> Option<HotkeyBinding> {
    Some(HotkeyBinding::new("F2", false, false, false))
}
fn default_hk_undo() -> Option<HotkeyBinding> {
    Some(HotkeyBinding::new("Z", true, false, false))
}
fn default_hk_redo() -> Option<HotkeyBinding> {
    Some(HotkeyBinding::new("Y", true, false, false))
}

impl Default for HotkeyMap {
    fn default() -> Self {
        Self {
            toggle_stream: None,
            toggle_record: None,
            toggle_studio_mode: None,
            studio_transition: None,
            toggle_eco_mode: None,
            toggle_preview: None,
            toggle_mute_mic: None,
            toggle_mute_desktop: None,
            fill_source: default_hk_fill(),
            toggle_source_visible: default_hk_visible(),
            toggle_source_lock: default_hk_lock(),
            duplicate_source: default_hk_duplicate(),
            remove_source: default_hk_remove(),
            rename_scene: default_hk_rename_scene(),
            undo: default_hk_undo(),
            redo: default_hk_redo(),
        }
    }
}

impl HotkeyMap {
    pub fn get(&self, action: HotkeyAction) -> Option<&HotkeyBinding> {
        match action {
            HotkeyAction::ToggleStream => self.toggle_stream.as_ref(),
            HotkeyAction::ToggleRecord => self.toggle_record.as_ref(),
            HotkeyAction::ToggleStudioMode => self.toggle_studio_mode.as_ref(),
            HotkeyAction::StudioTransition => self.studio_transition.as_ref(),
            HotkeyAction::ToggleEcoMode => self.toggle_eco_mode.as_ref(),
            HotkeyAction::TogglePreview => self.toggle_preview.as_ref(),
            HotkeyAction::ToggleMuteMic => self.toggle_mute_mic.as_ref(),
            HotkeyAction::ToggleMuteDesktop => self.toggle_mute_desktop.as_ref(),
            HotkeyAction::FillSource => self.fill_source.as_ref(),
            HotkeyAction::ToggleSourceVisible => self.toggle_source_visible.as_ref(),
            HotkeyAction::ToggleSourceLock => self.toggle_source_lock.as_ref(),
            HotkeyAction::DuplicateSource => self.duplicate_source.as_ref(),
            HotkeyAction::RemoveSource => self.remove_source.as_ref(),
            HotkeyAction::RenameScene => self.rename_scene.as_ref(),
            HotkeyAction::Undo => self.undo.as_ref(),
            HotkeyAction::Redo => self.redo.as_ref(),
        }
    }

    pub fn set(&mut self, action: HotkeyAction, binding: Option<HotkeyBinding>) {
        // Avoid duplicate conflicts: unbind any other action using the same chord
        if let Some(ref b) = binding {
            for other in HotkeyAction::ALL {
                if other != action
                    && self
                        .get(other)
                        .is_some_and(|cur| cur.matches(&b.key, b.ctrl, b.alt, b.shift))
                {
                    *self.slot_mut(other) = None;
                }
            }
        }
        *self.slot_mut(action) = binding;
    }

    fn slot_mut(&mut self, action: HotkeyAction) -> &mut Option<HotkeyBinding> {
        match action {
            HotkeyAction::ToggleStream => &mut self.toggle_stream,
            HotkeyAction::ToggleRecord => &mut self.toggle_record,
            HotkeyAction::ToggleStudioMode => &mut self.toggle_studio_mode,
            HotkeyAction::StudioTransition => &mut self.studio_transition,
            HotkeyAction::ToggleEcoMode => &mut self.toggle_eco_mode,
            HotkeyAction::TogglePreview => &mut self.toggle_preview,
            HotkeyAction::ToggleMuteMic => &mut self.toggle_mute_mic,
            HotkeyAction::ToggleMuteDesktop => &mut self.toggle_mute_desktop,
            HotkeyAction::FillSource => &mut self.fill_source,
            HotkeyAction::ToggleSourceVisible => &mut self.toggle_source_visible,
            HotkeyAction::ToggleSourceLock => &mut self.toggle_source_lock,
            HotkeyAction::DuplicateSource => &mut self.duplicate_source,
            HotkeyAction::RemoveSource => &mut self.remove_source,
            HotkeyAction::RenameScene => &mut self.rename_scene,
            HotkeyAction::Undo => &mut self.undo,
            HotkeyAction::Redo => &mut self.redo,
        }
    }

    pub fn match_action(
        &self,
        key_token: &str,
        ctrl: bool,
        alt: bool,
        shift: bool,
    ) -> Option<HotkeyAction> {
        HotkeyAction::ALL.into_iter().find(|&action| {
            self.get(action)
                .is_some_and(|b| b.matches(key_token, ctrl, alt, shift))
        })
    }
}

pub fn egui_key_to_token(key: eframe::egui::Key) -> Option<&'static str> {
    use eframe::egui::Key;
    match key {
        Key::A => Some("A"),
        Key::B => Some("B"),
        Key::C => Some("C"),
        Key::D => Some("D"),
        Key::E => Some("E"),
        Key::F => Some("F"),
        Key::G => Some("G"),
        Key::H => Some("H"),
        Key::I => Some("I"),
        Key::J => Some("J"),
        Key::K => Some("K"),
        Key::L => Some("L"),
        Key::M => Some("M"),
        Key::N => Some("N"),
        Key::O => Some("O"),
        Key::P => Some("P"),
        Key::Q => Some("Q"),
        Key::R => Some("R"),
        Key::S => Some("S"),
        Key::T => Some("T"),
        Key::U => Some("U"),
        Key::V => Some("V"),
        Key::W => Some("W"),
        Key::X => Some("X"),
        Key::Y => Some("Y"),
        Key::Z => Some("Z"),
        Key::Num0 => Some("0"),
        Key::Num1 => Some("1"),
        Key::Num2 => Some("2"),
        Key::Num3 => Some("3"),
        Key::Num4 => Some("4"),
        Key::Num5 => Some("5"),
        Key::Num6 => Some("6"),
        Key::Num7 => Some("7"),
        Key::Num8 => Some("8"),
        Key::Num9 => Some("9"),
        Key::F1 => Some("F1"),
        Key::F2 => Some("F2"),
        Key::F3 => Some("F3"),
        Key::F4 => Some("F4"),
        Key::F5 => Some("F5"),
        Key::F6 => Some("F6"),
        Key::F7 => Some("F7"),
        Key::F8 => Some("F8"),
        Key::F9 => Some("F9"),
        Key::F10 => Some("F10"),
        Key::F11 => Some("F11"),
        Key::F12 => Some("F12"),
        Key::Delete => Some("Delete"),
        Key::Backspace => Some("Backspace"),
        Key::Space => Some("Space"),
        Key::Insert => Some("Insert"),
        Key::Home => Some("Home"),
        Key::End => Some("End"),
        Key::PageUp => Some("PageUp"),
        Key::PageDown => Some("PageDown"),
        Key::Minus => Some("-"),
        Key::Equals => Some("="),
        Key::OpenBracket => Some("["),
        Key::CloseBracket => Some("]"),
        Key::Backslash => Some("\\"),
        Key::Semicolon => Some(";"),
        Key::Quote => Some("'"),
        Key::Comma => Some(","),
        Key::Period => Some("."),
        Key::Slash => Some("/"),
        Key::Backtick => Some("`"),
        _ => None,
    }
}

impl Default for ObsProfile {
    fn default() -> Self {
        Self {
            scenes: vec![ObsScene {
                id: "scene_1".into(),
                name: "Scene 1".into(),
                layers: Vec::new(),
            }],
            active_scene_idx: 0,
            audio_channels: Vec::new(),
            audio_default_migrated: false,
            room_title: "Live Stream".into(),
            is_game_topic: true,
            game_tag_id: String::new(),
            game_tag_name: String::new(),
            cached_game_tags: Vec::new(),
            is_portrait: false,
            width: 1920,
            height: 1080,
            fps: 60,
            bitrate_kbps: 6000,
            audio_bitrate_kbps: 160,
            video_codec_name: "h264".into(),
            auto_adapt_enabled: true,
            preview_enabled: true,
            probe_upload_mbps: 10.0,
            last_nickname: String::new(),
            last_uid: String::new(),
            transition: SceneTransitionConfig::default(),
            mixer_layout: AudioMixerLayout::Horizontal,
            record_output_dir: String::new(),
            record_format: default_record_format(),
            record_bitrate_kbps: 0,
            eco_mode: false,
            show_live_feed: true,
            live_feed_settings: LiveFeedSettings::default(),
            hotkeys: HotkeyMap::default(),
        }
    }
}

/// Default audio channels created on fresh install so both system output and mic input
/// automatically follow the active Windows default devices without manual setup.
pub fn default_initial_audio_channels() -> Vec<ObsAudioChannel> {
    vec![
        ObsAudioChannel {
            id: "aud_spk_default".into(),
            name: "Desktop Audio".into(),
            kind: AudioChannelKind::Speaker,
            device_id: DEFAULT_AUDIO_DEVICE_ID.into(),
            device_payload: default_audio_device_payload("Default"),
            ans_option: 0,
            agc_option: 1,
            ..ObsAudioChannel::default()
        },
        ObsAudioChannel {
            id: "aud_mic_default".into(),
            name: "Mic/Aux".into(),
            kind: AudioChannelKind::Mic,
            device_id: DEFAULT_AUDIO_DEVICE_ID.into(),
            device_payload: default_audio_device_payload("Default"),
            ans_option: 0,
            agc_option: 1,
            ..ObsAudioChannel::default()
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimePowerInput {
    pub minimized: bool,
    pub focused: bool,
    pub preview_enabled: bool,
    pub has_visible_layers: bool,
    pub has_audio_channels: bool,
    pub is_live: bool,
    pub is_recording: bool,
    pub eco_mode: bool,
    pub busy_or_polling: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeCadence {
    pub preview_interval_ms: Option<u64>,
    pub peaks_interval_ms: Option<u64>,
    pub repaint_interval_ms: Option<u64>,
    pub drop_preview_buffers: bool,
    pub preview_paused_by_eco: bool,
    pub allow_mediasdk_snapshot: bool,
    pub fast_preview_scale: bool,
    pub max_preview_dim: u32,
}

/// Computes adaptive polling and repaint intervals so preview stays fluid and comfortable to
/// watch (50-60 FPS focused, 30-36 FPS on a 2nd monitor via 2ms fast CPU GDI BitBlt), while
/// skipping GPU-stalling MediaSDK snapshot readbacks during unfocused live gaming.
pub fn compute_runtime_cadence(input: RuntimePowerInput) -> RuntimeCadence {
    if input.minimized {
        let repaint = if input.is_live || input.is_recording || input.busy_or_polling {
            Some(1000)
        } else {
            None
        };
        return RuntimeCadence {
            preview_interval_ms: None,
            peaks_interval_ms: None,
            repaint_interval_ms: repaint,
            drop_preview_buffers: true,
            preview_paused_by_eco: false,
            allow_mediasdk_snapshot: false,
            fast_preview_scale: true,
            max_preview_dim: 0,
        };
    }

    let preview_paused_by_eco =
        input.eco_mode && input.preview_enabled && (input.is_live || input.is_recording);
    let preview_active =
        input.preview_enabled && input.has_visible_layers && !preview_paused_by_eco;

    let preview_interval_ms = if !preview_active {
        None
    } else if input.eco_mode {
        Some(if input.focused { 200 } else { 600 })
    } else if input.is_live || input.is_recording {
        // Fluid 50 FPS focused / ~36 FPS 2nd-monitor gaming using fast unoccluded GDI BitBlt (~2ms CPU, 0% GPU)
        Some(if input.focused { 20 } else { 28 })
    } else if !input.focused {
        // Keep 2nd-monitor preview smooth (~30 FPS) even before going live
        Some(33)
    } else {
        Some(16)
    };

    let peaks_interval_ms = if !input.has_audio_channels {
        None
    } else if input.eco_mode {
        Some(if input.focused { 250 } else { 500 })
    } else if !input.focused {
        Some(180)
    } else {
        Some(100)
    };

    let mut repaint_ms: Option<u64> = None;
    for candidate in [
        preview_interval_ms,
        peaks_interval_ms,
        if input.busy_or_polling {
            Some(150)
        } else {
            None
        },
        if input.is_live || input.is_recording {
            Some(500)
        } else {
            None
        },
    ]
    .into_iter()
    .flatten()
    {
        repaint_ms = Some(repaint_ms.map_or(candidate, |cur| cur.min(candidate)));
    }

    let max_preview_dim = if input.eco_mode {
        640
    } else if input.is_live || input.is_recording {
        if input.focused { 1024 } else { 960 }
    } else if !input.focused {
        1280
    } else {
        1920
    };
    let drop_preview_buffers = !input.preview_enabled || preview_paused_by_eco;
    // Never trigger MediaSDK GPU-to-disk JPEG CreateSnapshot while unfocused during active
    // streaming/recording (protects 3D games / heavy shaders from GPU pipeline stalls).
    let allow_mediasdk_snapshot =
        preview_active && (input.focused || !(input.is_live || input.is_recording));
    let fast_preview_scale =
        input.is_live || input.is_recording || input.eco_mode || !input.focused;

    RuntimeCadence {
        preview_interval_ms,
        peaks_interval_ms,
        repaint_interval_ms: repaint_ms,
        drop_preview_buffers,
        preview_paused_by_eco,
        allow_mediasdk_snapshot,
        fast_preview_scale,
        max_preview_dim,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamSyncAction {
    None,
    /// Temporarily adjust MediaSDK ABR offset (negative kbps drains send queue; 0 restores full target).
    SetAbrOffset(i32),
    /// Flush stale RTMP/RTMPQ send buffer by reconnecting ingest on the exact same LIVE room.
    ResyncStream {
        reason: String,
        delay_ms: i64,
    },
    /// Auto-resync exhausted after repeated network drops; end live cleanly.
    GiveUpDisconnect(String),
}

#[derive(Debug, Clone, Default)]
pub struct StreamSyncMonitor {
    delay_high_streak: u32,
    stall_streak: u32,
    healthy_streak: u32,
    abr_throttled: bool,
    consecutive_resyncs: u32,
}

impl StreamSyncMonitor {
    pub const MAX_CONSECUTIVE_RESYNCS: u32 = 5;
    pub const RESYNC_COOLDOWN_SECS: u64 = 25;

    pub fn evaluate(
        &mut self,
        is_streaming: bool,
        package_delay_ms: i64,
        send_bitrate_kbps: f64,
        enc_fps: f64,
        last_resync_elapsed_secs: u64,
        last_error: &str,
    ) -> StreamSyncAction {
        let can_resync = last_resync_elapsed_secs >= Self::RESYNC_COOLDOWN_SECS
            && self.consecutive_resyncs < Self::MAX_CONSECUTIVE_RESYNCS;

        if !is_streaming {
            self.delay_high_streak = 0;
            self.stall_streak = 0;
            self.healthy_streak = 0;
            if self.consecutive_resyncs < Self::MAX_CONSECUTIVE_RESYNCS {
                return StreamSyncAction::ResyncStream {
                    reason: if last_error.trim().is_empty() {
                        "signal drop".into()
                    } else {
                        last_error.trim().to_string()
                    },
                    delay_ms: package_delay_ms.max(0),
                };
            }
            return StreamSyncAction::GiveUpDisconnect(if last_error.trim().is_empty() {
                "Stream disconnected after retry limit".into()
            } else {
                last_error.trim().to_string()
            });
        }

        let delay = package_delay_ms.max(0);
        let stalled = enc_fps >= 5.0 && send_bitrate_kbps < 80.0;

        if delay >= 4000 {
            self.delay_high_streak = self.delay_high_streak.saturating_add(1);
            self.healthy_streak = 0;
        } else {
            self.delay_high_streak = 0;
        }

        if stalled {
            self.stall_streak = self.stall_streak.saturating_add(1);
            self.healthy_streak = 0;
        } else {
            self.stall_streak = 0;
        }

        // Immediate flush on extreme send-queue backlog (>=7s), sustained backlog (>=4s for 2 ticks),
        // or stalled upload (<80 kbps for 3 ticks while encoder keeps producing frames).
        if can_resync && (delay >= 7000 || self.delay_high_streak >= 2) {
            self.delay_high_streak = 0;
            self.stall_streak = 0;
            return StreamSyncAction::ResyncStream {
                reason: format!("high delay ({:.1}s)", delay as f64 / 1000.0),
                delay_ms: delay,
            };
        }
        if can_resync && self.stall_streak >= 3 {
            self.stall_streak = 0;
            self.delay_high_streak = 0;
            return StreamSyncAction::ResyncStream {
                reason: "upload stall".into(),
                delay_ms: delay,
            };
        }

        // Stage 1: shed bitrate proactively via ABRConfig when backlog hits >=1.5s, restore once <0.8s.
        if delay >= 1500 && !self.abr_throttled {
            self.abr_throttled = true;
            return StreamSyncAction::SetAbrOffset(-600);
        }
        if delay < 800 && !stalled {
            self.healthy_streak = self.healthy_streak.saturating_add(1);
            if self.healthy_streak >= 10 {
                self.consecutive_resyncs = 0;
            }
            if self.abr_throttled {
                self.abr_throttled = false;
                return StreamSyncAction::SetAbrOffset(0);
            }
        }

        StreamSyncAction::None
    }

    pub fn record_resync_attempt(&mut self, succeeded: bool) {
        self.delay_high_streak = 0;
        self.stall_streak = 0;
        self.healthy_streak = 0;
        self.abr_throttled = false;
        if succeeded {
            self.consecutive_resyncs = self.consecutive_resyncs.saturating_add(1);
        } else {
            self.consecutive_resyncs = Self::MAX_CONSECUTIVE_RESYNCS;
        }
    }
}

/// Returns true only when live stream telemetry indicates real sustained encoding/CPU/network
/// stress (not merely 95-99% 3D shader GPU usage while dedicated NVENC hardware holds full FPS).
pub fn is_live_stream_genuinely_stressed(
    enc_fps: f64,
    target_fps: i32,
    cpu_pct: f64,
    send_bitrate_kbps: f64,
    target_bitrate_kbps: i32,
) -> bool {
    let fps_stressed = target_fps > 0 && enc_fps > 0.5 && enc_fps < (target_fps as f64) * 0.82;
    let cpu_stressed = cpu_pct >= 93.0;
    let net_stressed = target_bitrate_kbps > 0
        && send_bitrate_kbps > 1.0
        && send_bitrate_kbps < (target_bitrate_kbps as f64) * 0.45;
    fps_stressed || cpu_stressed || net_stressed
}

/// Scales the stage physical preview target down to `max_dim` when Eco mode caps preview resolution.
pub fn effective_preview_target_size(
    stage_phys: Option<(u32, u32)>,
    canvas_w: i32,
    canvas_h: i32,
    max_dim: u32,
) -> Option<(u32, u32)> {
    let base = stage_phys.or(if canvas_w > 0 && canvas_h > 0 {
        Some((canvas_w as u32, canvas_h as u32))
    } else {
        None
    })?;
    let cap = max_dim.max(64);
    let longest = base.0.max(base.1);
    if longest <= cap {
        return Some(base);
    }
    let scale = (cap as f32) / (longest as f32);
    let w = ((base.0 as f32 * scale).round() as u32).max(64);
    let h = ((base.1 as f32 * scale).round() as u32).max(64);
    Some((w, h))
}

#[derive(Debug, Clone)]
pub struct SourceCandidate {
    pub kind: LayerKind,
    pub key: String,
    pub label: String,
    pub source_width: f32,
    pub source_height: f32,
    pub payload: Value,
}

#[derive(Debug, Clone)]
pub struct AudioCandidate {
    pub kind: AudioChannelKind,
    pub id: String,
    pub label: String,
    pub payload: Value,
}

#[derive(Debug, Clone)]
pub struct EncoderCandidate {
    pub label: String,
    pub codec: String,
}

#[derive(Debug, Clone, Default)]
pub struct HardwareCatalog {
    pub monitors: Vec<SourceCandidate>,
    pub games: Vec<SourceCandidate>,
    pub windows: Vec<SourceCandidate>,
    pub cameras: Vec<SourceCandidate>,
    pub mics: Vec<AudioCandidate>,
    pub speakers: Vec<AudioCandidate>,
    pub app_audios: Vec<AudioCandidate>,
    pub encoders: Vec<EncoderCandidate>,
    pub default_mic_id: String,
    pub default_speaker_id: String,
    pub app_audio_supported: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragHandle {
    MoveInside,
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

pub fn compute_stage_rect(viewport: Rect, canvas_w: f32, canvas_h: f32) -> Rect {
    let pad = 14.0_f32;
    let avail_w = (viewport.width() - pad * 2.0).max(64.0);
    let avail_h = (viewport.height() - pad * 2.0).max(64.0);
    let scale = (avail_w / canvas_w.max(1.0)).min(avail_h / canvas_h.max(1.0));
    let stage_w = canvas_w * scale;
    let stage_h = canvas_h * scale;
    let center = viewport.center();
    Rect::from_center_size(center, Vec2::new(stage_w, stage_h))
}

pub fn snap_rect_to_physical_pixels(rect: Rect, pixels_per_point: f32) -> (Rect, (u32, u32)) {
    let ppp = if pixels_per_point.is_finite() && pixels_per_point > 0.0 {
        pixels_per_point
    } else {
        1.0
    };
    let min_px_x = (rect.min.x * ppp).round();
    let min_px_y = (rect.min.y * ppp).round();
    let max_px_x = (rect.max.x * ppp).round().max(min_px_x + 1.0);
    let max_px_y = (rect.max.y * ppp).round().max(min_px_y + 1.0);

    let snapped = Rect::from_min_max(
        Pos2::new(min_px_x / ppp, min_px_y / ppp),
        Pos2::new(max_px_x / ppp, max_px_y / ppp),
    );
    let phys_w = (max_px_x - min_px_x).round().max(1.0) as u32;
    let phys_h = (max_px_y - min_px_y).round().max(1.0) as u32;
    (snapped, (phys_w, phys_h))
}

#[cfg(test)]
pub fn compute_physical_stage_rect(
    viewport: Rect,
    canvas_w: f32,
    canvas_h: f32,
    pixels_per_point: f32,
) -> (Rect, (u32, u32)) {
    let raw = compute_stage_rect(viewport, canvas_w, canvas_h);
    snap_rect_to_physical_pixels(raw, pixels_per_point)
}

pub fn compute_zoomed_stage_rect(
    viewport: Rect,
    canvas_w: f32,
    canvas_h: f32,
    zoom: CanvasZoomMode,
    pan: Vec2,
    pixels_per_point: f32,
) -> (Rect, (u32, u32), f32) {
    let cw = canvas_w.max(1.0);
    let ch = canvas_h.max(1.0);
    let (raw, scale) = match zoom {
        CanvasZoomMode::ScaleToWindow => {
            let r = compute_stage_rect(viewport, cw, ch);
            let s = (r.width() / cw).clamp(0.05, 4.0);
            (r, s)
        }
        CanvasZoomMode::Manual(z) => {
            let s = if z.is_finite() {
                z.clamp(0.15, 3.0)
            } else {
                1.0
            };
            let stage_w = cw * s;
            let stage_h = ch * s;
            let center = viewport.center() + pan;
            (
                Rect::from_center_size(center, Vec2::new(stage_w, stage_h)),
                s,
            )
        }
    };
    let (snapped, phys) = snap_rect_to_physical_pixels(raw, pixels_per_point);
    (snapped, phys, scale)
}

/// Maps a normalized linear peak (0.0 .. 1.0) into OBS dB meter space (-60.0 .. 0.0 dB).
pub fn linear_peak_to_db(peak: f32) -> f32 {
    if !peak.is_finite() || peak <= 0.001 {
        return -60.0;
    }
    (20.0 * peak.clamp(0.001, 1.0).log10()).clamp(-60.0, 0.0)
}

/// Maps a dB value (-60.0 .. 0.0) to a linear OBS meter fill fraction (0.0 .. 1.0).
pub fn db_to_meter_fraction(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    ((db.clamp(-60.0, 0.0) + 60.0) / 60.0).clamp(0.0, 1.0)
}

/// Flattens a scene's layers for rendering and MediaSDK sync:
/// expands NestedScene references (cycle-safe, max depth 4), applies parent Group visibility
/// and lock flags onto member layers, and omits non-renderable Group headers.
pub fn flatten_scene_layers(scenes: &[ObsScene], scene_idx: usize) -> Vec<ObsLayer> {
    fn visit(
        scenes: &[ObsScene],
        scene_idx: usize,
        parent_visible: bool,
        id_prefix: &str,
        visited: &mut HashSet<String>,
        depth: usize,
        out: &mut Vec<ObsLayer>,
    ) {
        if depth > 4 {
            return;
        }
        let Some(scene) = scenes.get(scene_idx) else {
            return;
        };
        if !visited.insert(scene.id.clone()) {
            return;
        }
        let mut group_visibility: std::collections::HashMap<&str, bool> =
            std::collections::HashMap::new();
        for layer in &scene.layers {
            if layer.kind == LayerKind::Group {
                group_visibility.insert(layer.id.as_str(), layer.visible);
            }
        }
        for layer in &scene.layers {
            if layer.kind == LayerKind::Group {
                continue;
            }
            let group_vis = layer
                .group_id
                .as_deref()
                .and_then(|gid| group_visibility.get(gid).copied())
                .unwrap_or(true);
            let effective_vis = parent_visible && group_vis && layer.visible;
            if layer.kind == LayerKind::NestedScene {
                if let Some(target_idx) = scenes.iter().position(|s| s.id == layer.nested_scene_id)
                {
                    let nested_prefix = if id_prefix.is_empty() {
                        format!("{}_", layer.id)
                    } else {
                        format!("{id_prefix}{}_", layer.id)
                    };
                    visit(
                        scenes,
                        target_idx,
                        effective_vis,
                        &nested_prefix,
                        visited,
                        depth + 1,
                        out,
                    );
                }
                continue;
            }
            let mut resolved = layer.clone();
            if !id_prefix.is_empty() {
                resolved.id = format!("{id_prefix}{}", resolved.id);
            }
            resolved.visible = effective_vis;
            if resolved.kind == LayerKind::ImageSlideshow
                && let Some(p) = resolved
                    .slideshow_paths
                    .get(resolved.slideshow_index)
                    .or_else(|| resolved.slideshow_paths.first())
            {
                resolved.image_path = p.clone();
            }
            out.push(resolved);
        }
        visited.remove(&scene.id);
    }

    let mut out = Vec::new();
    let mut visited = HashSet::new();
    visit(scenes, scene_idx, true, "", &mut visited, 0, &mut out);
    out
}

pub fn canvas_to_screen_rect(
    stage_rect: Rect,
    canvas_w: f32,
    canvas_h: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> Rect {
    let sx = stage_rect.width() / canvas_w.max(1.0);
    let sy = stage_rect.height() / canvas_h.max(1.0);
    let min = Pos2::new(stage_rect.min.x + x * sx, stage_rect.min.y + y * sy);
    let max = Pos2::new(min.x + w * sx, min.y + h * sy);
    Rect::from_min_max(min, max)
}

pub fn handle_positions(layer_screen_rect: Rect) -> [(DragHandle, Pos2); 8] {
    let r = layer_screen_rect;
    let cx = r.center().x;
    let cy = r.center().y;
    [
        (DragHandle::TopLeft, r.left_top()),
        (DragHandle::Top, Pos2::new(cx, r.top())),
        (DragHandle::TopRight, r.right_top()),
        (DragHandle::Left, Pos2::new(r.left(), cy)),
        (DragHandle::Right, Pos2::new(r.right(), cy)),
        (DragHandle::BottomLeft, r.left_bottom()),
        (DragHandle::Bottom, Pos2::new(cx, r.bottom())),
        (DragHandle::BottomRight, r.right_bottom()),
    ]
}

pub fn hit_test_handles(layer_screen_rect: Rect, pos: Pos2, radius: f32) -> Option<DragHandle> {
    for (h, p) in handle_positions(layer_screen_rect) {
        if p.distance(pos) <= radius {
            return Some(h);
        }
    }
    if layer_screen_rect.contains(pos) {
        return Some(DragHandle::MoveInside);
    }
    None
}

pub fn apply_handle_drag(
    layer: &mut ObsLayer,
    handle: DragHandle,
    delta_canvas: Vec2,
    canvas_w: f32,
    canvas_h: f32,
    snap_threshold: f32,
) {
    let min_size = 32.0_f32;
    match handle {
        DragHandle::MoveInside => {
            layer.x += delta_canvas.x;
            layer.y += delta_canvas.y;
            snap_layer_to_guides(layer, canvas_w, canvas_h, snap_threshold);
        }
        DragHandle::Right => {
            layer.width = (layer.width + delta_canvas.x).max(min_size);
        }
        DragHandle::Bottom => {
            layer.height = (layer.height + delta_canvas.y).max(min_size);
        }
        DragHandle::Left => {
            let new_w = (layer.width - delta_canvas.x).max(min_size);
            layer.x += layer.width - new_w;
            layer.width = new_w;
        }
        DragHandle::Top => {
            let new_h = (layer.height - delta_canvas.y).max(min_size);
            layer.y += layer.height - new_h;
            layer.height = new_h;
        }
        DragHandle::BottomRight => {
            layer.width = (layer.width + delta_canvas.x).max(min_size);
            layer.height = (layer.height + delta_canvas.y).max(min_size);
        }
        DragHandle::TopLeft => {
            let new_w = (layer.width - delta_canvas.x).max(min_size);
            let new_h = (layer.height - delta_canvas.y).max(min_size);
            layer.x += layer.width - new_w;
            layer.y += layer.height - new_h;
            layer.width = new_w;
            layer.height = new_h;
        }
        DragHandle::TopRight => {
            layer.width = (layer.width + delta_canvas.x).max(min_size);
            let new_h = (layer.height - delta_canvas.y).max(min_size);
            layer.y += layer.height - new_h;
            layer.height = new_h;
        }
        DragHandle::BottomLeft => {
            let new_w = (layer.width - delta_canvas.x).max(min_size);
            layer.x += layer.width - new_w;
            layer.width = new_w;
            layer.height = (layer.height + delta_canvas.y).max(min_size);
        }
    }
}

/// Canvas-space guide lines a layer snapped to: `x` is a vertical line, `y` a horizontal one.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SnapGuides {
    pub x: Option<f32>,
    pub y: Option<f32>,
}

pub fn snap_layer_to_guides(
    layer: &mut ObsLayer,
    canvas_w: f32,
    canvas_h: f32,
    threshold: f32,
) -> SnapGuides {
    let mut guides = SnapGuides::default();
    if threshold <= 0.0 {
        return guides;
    }
    if layer.x.abs() <= threshold {
        layer.x = 0.0;
        guides.x = Some(0.0);
    } else if (layer.x + layer.width - canvas_w).abs() <= threshold {
        layer.x = canvas_w - layer.width;
        guides.x = Some(canvas_w);
    } else if ((layer.x + layer.width * 0.5) - canvas_w * 0.5).abs() <= threshold {
        layer.x = (canvas_w - layer.width) * 0.5;
        guides.x = Some(canvas_w * 0.5);
    }

    if layer.y.abs() <= threshold {
        layer.y = 0.0;
        guides.y = Some(0.0);
    } else if (layer.y + layer.height - canvas_h).abs() <= threshold {
        layer.y = canvas_h - layer.height;
        guides.y = Some(canvas_h);
    } else if ((layer.y + layer.height * 0.5) - canvas_h * 0.5).abs() <= threshold {
        layer.y = (canvas_h - layer.height) * 0.5;
        guides.y = Some(canvas_h * 0.5);
    }
    guides
}

/// One drag frame. `raw` accumulates the unsnapped geometry so slow drags can leave a snap
/// line; `target` receives the raw geometry and is then snapped when moving.
pub fn apply_drag_step(
    raw: &mut ObsLayer,
    target: &mut ObsLayer,
    handle: DragHandle,
    delta_canvas: Vec2,
    canvas_w: f32,
    canvas_h: f32,
    snap_threshold: f32,
) -> SnapGuides {
    apply_handle_drag(raw, handle, delta_canvas, canvas_w, canvas_h, 0.0);
    target.x = raw.x;
    target.y = raw.y;
    target.width = raw.width;
    target.height = raw.height;
    if handle == DragHandle::MoveInside {
        snap_layer_to_guides(target, canvas_w, canvas_h, snap_threshold)
    } else {
        SnapGuides::default()
    }
}

pub fn nudge_layer(layer: &mut ObsLayer, dir_x: i32, dir_y: i32, fast: bool) {
    let step = if fast { 10.0 } else { 1.0 };
    layer.x += dir_x.signum() as f32 * step;
    layer.y += dir_y.signum() as f32 * step;
}

pub fn duplicate_layer(src: &ObsLayer, new_id: String) -> ObsLayer {
    let mut copy = src.clone();
    copy.id = new_id;
    copy.name = format!("{} Copy", layer_display_name(&src.name));
    copy.x += 20.0;
    copy.y += 20.0;
    copy.locked = false;
    copy
}

/// Strips a trailing " (1920x1080)" size suffix that device labels carry.
pub fn layer_display_name(name: &str) -> &str {
    let trimmed = name.trim_end();
    if let Some(open) = trimmed.rfind(" (")
        && let Some(inner) = trimmed[open + 2..].strip_suffix(')')
        && let Some((w, h)) = inner.split_once('x')
        && !w.is_empty()
        && !h.is_empty()
        && w.bytes().all(|b| b.is_ascii_digit())
        && h.bytes().all(|b| b.is_ascii_digit())
    {
        return &trimmed[..open];
    }
    trimmed
}

/// Sources list shows layers top-most first. Maps a drop slot in that display order
/// (0 = above the first row, len = below the last) to the final index in bottom-to-top order.
pub fn display_slot_to_layer_index(from_index: usize, slot: usize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let from_disp = len - 1 - from_index.min(len - 1);
    let slot = slot.min(len);
    let final_disp = if slot > from_disp { slot - 1 } else { slot };
    len - 1 - final_disp.min(len - 1)
}

pub fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from >= items.len() || to >= items.len() || from == to {
        return false;
    }
    let item = items.remove(from);
    items.insert(to, item);
    true
}

pub fn go_live_blocker(
    engine_ready: bool,
    busy: bool,
    logged_in: bool,
    layers: &[ObsLayer],
) -> Option<&'static str> {
    if !engine_ready {
        Some("Starting")
    } else if busy {
        Some("Please wait")
    } else if !logged_in {
        Some("Sign in first")
    } else if !layers.iter().any(|l| l.visible) {
        Some("Add a source")
    } else {
        None
    }
}

pub fn boost_use_blocker(
    logged_in: bool,
    is_live: bool,
    active_boost: bool,
    card_expired: bool,
) -> Option<&'static str> {
    if !logged_in {
        Some("Sign in first")
    } else if card_expired {
        Some("Expired")
    } else if active_boost {
        Some("Already active")
    } else if !is_live {
        Some("Go live first")
    } else {
        None
    }
}

pub fn format_boost_duration(secs: i64) -> String {
    if secs <= 0 {
        return String::new();
    }
    if secs < 60 {
        return format!("{secs}s");
    }
    if secs < 3600 {
        return format!("{}m", secs / 60);
    }
    let hours = secs / 3600;
    let rem_mins = (secs % 3600) / 60;
    if rem_mins == 0 {
        format!("{hours}h")
    } else {
        format!("{hours}h {rem_mins}m")
    }
}

pub fn format_boost_expiry(expire_unix: i64, now_unix: i64) -> String {
    if expire_unix <= 0 {
        return String::new();
    }
    let remaining = expire_unix.saturating_sub(now_unix);
    if remaining <= 0 {
        "Expired".to_string()
    } else if remaining < 60 {
        "<1m left".to_string()
    } else if remaining < 3600 {
        format!("{}m left", remaining / 60)
    } else if remaining < 86_400 {
        format!("{}h left", remaining / 3600)
    } else {
        format!("{}d left", remaining / 86_400)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkHealth {
    Unknown,
    Good,
    Fair,
    Poor,
}

/// Health from the latest stats tick: send bitrate against the target and frames dropped
/// since the previous tick. No ticks yet means no verdict.
pub fn link_health(
    send_kbps: f64,
    target_kbps: i32,
    drops_since_last: i64,
    ticks: u32,
) -> LinkHealth {
    if ticks == 0 || target_kbps <= 0 || !send_kbps.is_finite() {
        return LinkHealth::Unknown;
    }
    let ratio = send_kbps / f64::from(target_kbps);
    if ratio < 0.4 || drops_since_last > 30 {
        LinkHealth::Poor
    } else if ratio < 0.7 || drops_since_last > 0 {
        LinkHealth::Fair
    } else {
        LinkHealth::Good
    }
}

/// Bounded undo/redo of whole snapshots. `record` takes the state from before an edit.
pub struct UndoHistory<T> {
    undo: VecDeque<T>,
    redo: Vec<T>,
    cap: usize,
}

impl<T> UndoHistory<T> {
    pub fn new(cap: usize) -> Self {
        Self {
            undo: VecDeque::new(),
            redo: Vec::new(),
            cap: cap.max(1),
        }
    }

    pub fn record(&mut self, before: T) {
        self.undo.push_back(before);
        while self.undo.len() > self.cap {
            self.undo.pop_front();
        }
        self.redo.clear();
    }

    pub fn undo(&mut self, current: T) -> Option<T> {
        let prev = self.undo.pop_back()?;
        self.redo.push(current);
        Some(prev)
    }

    pub fn redo(&mut self, current: T) -> Option<T> {
        let next = self.redo.pop()?;
        self.undo.push_back(current);
        while self.undo.len() > self.cap {
            self.undo.pop_front();
        }
        Some(next)
    }

    #[cfg(test)]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    #[cfg(test)]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

/// Fader value from a pointer x position: 0.0 ..= 2.0 gain, snapped to whole percent.
pub fn fader_value_from_x(x: f32, track_min: f32, track_max: f32) -> f32 {
    let span = (track_max - track_min).max(1.0);
    let t = ((x - track_min) / span).clamp(0.0, 1.0);
    (t * 200.0).round() / 100.0
}

#[cfg(test)]
pub fn fader_step(volume: f32, notches: i32) -> f32 {
    let pct = (volume * 100.0).round() as i32 + notches * 5;
    (pct.clamp(0, 200) as f32) / 100.0
}

pub fn linear_gain_to_db_label(volume: f32, muted: bool) -> String {
    if muted || volume <= 0.0001 {
        "-inf dB".to_string()
    } else {
        let db = 20.0 * volume.log10();
        format!("{db:+.1} dB")
    }
}

pub fn decode_base64_bytes(input: &str) -> Option<Vec<u8>> {
    let clean = input
        .trim()
        .strip_prefix("data:image/png;base64,")
        .or_else(|| input.trim().strip_prefix("data:image/jpeg;base64,"))
        .unwrap_or_else(|| input.trim());
    if clean.is_empty() {
        return None;
    }

    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u32;

    for b in clean.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

pub fn default_audio_device_payload(name: &str) -> Value {
    json!({
        "id": DEFAULT_AUDIO_DEVICE_ID,
        "name": name,
    })
}

pub fn parse_json_u64(v: &Value) -> u64 {
    if let Some(n) = v.as_u64() {
        return n;
    }
    if let Some(n) = v.as_i64()
        && n >= 0
    {
        return n as u64;
    }
    v.as_str()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

pub fn parse_json_i64(v: &Value) -> i64 {
    if let Some(n) = v.as_i64() {
        return n;
    }
    if let Some(n) = v.as_u64() {
        return i64::try_from(n).unwrap_or(i64::MAX);
    }
    if let Some(f) = v.as_f64()
        && f.is_finite()
    {
        return f.round() as i64;
    }
    v.as_str()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .unwrap_or(0)
}

pub fn parse_json_id(v: &Value) -> String {
    v.as_str()
        .map(str::trim)
        .map(str::to_string)
        .or_else(|| v.as_i64().map(|n| n.to_string()))
        .or_else(|| v.as_u64().map(|n| n.to_string()))
        .unwrap_or_default()
}

pub fn parse_boost_cards(raw: &Value) -> Vec<BoostCard> {
    let Some(arr) = raw.get("cards").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let id = parse_json_id(&item["id"]);
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        let task_id = parse_json_id(&item["taskId"]);
        let raw_name = item["name"].as_str().unwrap_or("").trim();
        let name = if raw_name.is_empty() {
            "Boost Card".to_string()
        } else {
            raw_name.to_string()
        };
        let status = parse_json_i64(&item["status"]);
        let raw_expire = parse_json_i64(&item["expireTime"]);
        let expire_time = if raw_expire >= 1_000_000_000_000 {
            raw_expire / 1000
        } else {
            raw_expire.max(0)
        };
        let effective_duration_sec = parse_json_i64(&item["effectiveDurationSec"]).max(0);
        let card_source = parse_json_id(&item["cardSource"]);
        out.push(BoostCard {
            id,
            task_id,
            name,
            status,
            expire_time,
            effective_duration_sec,
            card_source,
        });
    }
    out
}

pub fn normalize_exe_name(raw: &str) -> String {
    raw.trim()
        .rsplit(['\\', '/'])
        .find(|seg| !seg.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_string()
}

pub fn app_target_from_source_payload(
    payload: &Value,
    fallback_title: &str,
) -> Option<AppAudioTarget> {
    let pid = parse_json_u64(&payload["pid"]).max(parse_json_u64(&payload["processId"]));
    let raw_exe = payload["executeName"]
        .as_str()
        .or_else(|| payload["exeName"].as_str())
        .or_else(|| payload["exe"].as_str())
        .unwrap_or("");
    let exe_name = normalize_exe_name(raw_exe);
    let window_title = payload["titleName"]
        .as_str()
        .or_else(|| payload["windowTitle"].as_str())
        .or_else(|| payload["title"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_title.trim())
        .to_string();
    if exe_name.is_empty() && pid == 0 {
        return None;
    }
    Some(AppAudioTarget {
        pid,
        exe_name,
        window_title,
    })
}

pub fn app_target_from_audio_payload(payload: &Value, id: &str, label: &str) -> AppAudioTarget {
    let mut pid = parse_json_u64(&payload["pid"]).max(parse_json_u64(&payload["processId"]));
    if pid == 0 {
        pid = id.trim().parse::<u64>().unwrap_or(0);
    }
    let raw_exe = payload["exeName"]
        .as_str()
        .or_else(|| payload["exe"].as_str())
        .or_else(|| payload["executeName"].as_str())
        .unwrap_or("");
    let exe_name = normalize_exe_name(raw_exe);
    let window_title = payload["windowTitle"]
        .as_str()
        .or_else(|| payload["titleName"].as_str())
        .or_else(|| payload["name"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| label.trim())
        .to_string();
    AppAudioTarget {
        pid,
        exe_name,
        window_title,
    }
}

/// One-time migration: moves the auto-created Desktop Audio channel (`aud_spk_*`)
/// onto the system default output device while leaving user-added channels untouched.
pub fn migrate_audio_defaults(profile: &mut ObsProfile) -> bool {
    if profile.audio_default_migrated {
        return false;
    }
    profile.audio_default_migrated = true;
    for ch in &mut profile.audio_channels {
        if ch.kind == AudioChannelKind::Speaker && ch.id.starts_with("aud_spk_") {
            ch.device_id = DEFAULT_AUDIO_DEVICE_ID.to_string();
            ch.device_payload = default_audio_device_payload("Default");
        }
    }
    true
}

pub fn resolve_audio_channel_device_label(
    ch: &ObsAudioChannel,
    catalog: &HardwareCatalog,
) -> String {
    match ch.kind {
        AudioChannelKind::Mic => {
            if ch.device_id == DEFAULT_AUDIO_DEVICE_ID {
                if !catalog.default_mic_id.is_empty()
                    && let Some(dev) = catalog
                        .mics
                        .iter()
                        .find(|m| m.id != DEFAULT_AUDIO_DEVICE_ID && m.id == catalog.default_mic_id)
                {
                    return dev.label.clone();
                }
                return "Default".to_string();
            }
            if let Some(dev) = catalog.mics.iter().find(|m| m.id == ch.device_id) {
                return dev.label.clone();
            }
        }
        AudioChannelKind::Speaker => {
            if ch.device_id == DEFAULT_AUDIO_DEVICE_ID {
                if !catalog.default_speaker_id.is_empty()
                    && let Some(dev) = catalog.speakers.iter().find(|s| {
                        s.id != DEFAULT_AUDIO_DEVICE_ID && s.id == catalog.default_speaker_id
                    })
                {
                    return dev.label.clone();
                }
                return "Default".to_string();
            }
            if let Some(dev) = catalog.speakers.iter().find(|s| s.id == ch.device_id) {
                return dev.label.clone();
            }
        }
        AudioChannelKind::App => {
            if let Some(dev) = catalog.app_audios.iter().find(|a| a.id == ch.device_id) {
                return dev.label.clone();
            }
            if let Some(target) = ch.effective_app_target() {
                if !target.exe_name.is_empty()
                    && let Some(dev) = catalog.app_audios.iter().find(|a| {
                        let cand_target =
                            app_target_from_audio_payload(&a.payload, &a.id, &a.label);
                        !cand_target.exe_name.is_empty()
                            && cand_target.exe_name.eq_ignore_ascii_case(&target.exe_name)
                    })
                {
                    return dev.label.clone();
                }
                if !target.exe_name.is_empty() {
                    return target.exe_name;
                }
                if !target.window_title.is_empty() {
                    return target.window_title;
                }
            }
        }
    }

    ch.device_payload["name"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(|| ch.device_id.clone(), str::to_string)
}

pub fn maybe_build_auto_app_audio(
    layer: &ObsLayer,
    existing_channels: &[ObsAudioChannel],
    app_audio_supported: bool,
    new_channel_id: String,
) -> Option<ObsAudioChannel> {
    if !app_audio_supported || !matches!(layer.kind, LayerKind::Game | LayerKind::Window) {
        return None;
    }
    let target = app_target_from_source_payload(&layer.payload, &layer.name)?;
    let already_exists = existing_channels.iter().any(|ch| {
        if ch.kind != AudioChannelKind::App {
            return false;
        }
        let Some(existing) = ch.effective_app_target() else {
            return false;
        };
        if !target.exe_name.is_empty() && !existing.exe_name.is_empty() {
            existing.exe_name.eq_ignore_ascii_case(&target.exe_name)
        } else {
            target.pid != 0 && existing.pid == target.pid
        }
    });
    if already_exists {
        return None;
    }

    let base_name = layer_display_name(&layer.name);
    let channel_name = if base_name.is_empty() {
        if !target.exe_name.is_empty() {
            format!("{} Audio", target.exe_name)
        } else {
            "App Audio".to_string()
        }
    } else {
        format!("{base_name} Audio")
    };
    let device_id = if !target.exe_name.is_empty() {
        format!("app:{}", target.exe_name.to_ascii_lowercase())
    } else {
        target.pid.to_string()
    };
    let dev_name = if !target.window_title.is_empty() {
        target.window_title.clone()
    } else {
        target.exe_name.clone()
    };
    let device_payload = json!({
        "id": if target.pid > 0 { target.pid.to_string() } else { device_id.clone() },
        "name": dev_name,
        "exe": target.exe_name,
        "pid": target.pid,
        "exeName": target.exe_name,
        "windowTitle": target.window_title,
    });

    Some(ObsAudioChannel {
        id: new_channel_id,
        name: channel_name,
        kind: AudioChannelKind::App,
        device_id,
        device_payload,
        target: Some(target),
        ..ObsAudioChannel::default()
    })
}

pub fn should_fill_new_game_layer(
    source_w: f32,
    source_h: f32,
    canvas_w: f32,
    canvas_h: f32,
) -> bool {
    if !source_w.is_finite()
        || !source_h.is_finite()
        || !canvas_w.is_finite()
        || !canvas_h.is_finite()
        || source_w <= 0.0
        || source_h <= 0.0
        || canvas_w <= 0.0
        || canvas_h <= 0.0
    {
        return false;
    }
    let src_aspect = source_w / source_h;
    let canvas_aspect = canvas_w / canvas_h;
    ((src_aspect - canvas_aspect).abs() / canvas_aspect) <= 0.05 + 1e-6
}

pub fn parse_synced_layers(raw: &Value) -> Vec<SyncedLayerInfo> {
    let Some(arr) = raw.get("layers").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let id = item["id"].as_str().unwrap_or("").trim();
        let w = item["sourceWidth"].as_f64().unwrap_or(0.0) as f32;
        let h = item["sourceHeight"].as_f64().unwrap_or(0.0) as f32;
        if id.is_empty() || !w.is_finite() || !h.is_finite() || w < 16.0 || h < 16.0 {
            continue;
        }
        let method = item["method"].as_str().unwrap_or("").trim().to_string();
        out.push(SyncedLayerInfo {
            id: id.to_string(),
            source_width: w,
            source_height: h,
            method,
        });
    }
    out
}

pub fn apply_synced_layer_sizes(
    layers: &mut [ObsLayer],
    synced: &[SyncedLayerInfo],
    just_added: &mut HashSet<String>,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<ObsLayer> {
    let mut updated = Vec::new();
    for info in synced {
        let Some(layer) = layers.iter_mut().find(|l| l.id == info.id) else {
            continue;
        };
        let size_changed = (layer.source_width - info.source_width).abs() > 0.5
            || (layer.source_height - info.source_height).abs() > 0.5;
        let prev_geom = (
            layer.x,
            layer.y,
            layer.width,
            layer.height,
            layer.crop_left,
            layer.crop_top,
            layer.crop_right,
            layer.crop_bottom,
        );
        layer.source_width = info.source_width;
        layer.source_height = info.source_height;

        let was_just_added = just_added.remove(&layer.id);
        if was_just_added && matches!(layer.kind, LayerKind::Game | LayerKind::Window) {
            layer.apply_default_framing(canvas_w, canvas_h);
        }

        let new_geom = (
            layer.x,
            layer.y,
            layer.width,
            layer.height,
            layer.crop_left,
            layer.crop_top,
            layer.crop_right,
            layer.crop_bottom,
        );
        if size_changed || new_geom != prev_geom {
            updated.push(layer.clone());
        }
    }
    updated
}

/// Applies a live source resolution update (e.g. Minecraft resizing 854x480 -> 1920x1009 -> 1920x1080)
/// while keeping Fit/Fill full-canvas framing aligned and leaving custom PiP placements untouched.
/// Returns `(source_changed, geometry_changed)`.
pub fn apply_runtime_layer_resize(
    layer: &mut ObsLayer,
    new_source_w: f32,
    new_source_h: f32,
    canvas_w: f32,
    canvas_h: f32,
) -> (bool, bool) {
    if !new_source_w.is_finite()
        || !new_source_h.is_finite()
        || new_source_w < 16.0
        || new_source_h < 16.0
    {
        return (false, false);
    }
    let source_changed = (layer.source_width - new_source_w).abs() > 1.5
        || (layer.source_height - new_source_h).abs() > 1.5;
    if !source_changed {
        return (false, false);
    }

    let cw = canvas_w.max(16.0);
    let ch = canvas_h.max(16.0);
    let has_crop = layer.crop_left > 0.5
        || layer.crop_top > 0.5
        || layer.crop_right > 0.5
        || layer.crop_bottom > 0.5;
    let was_fill = has_crop
        && layer.x.abs() <= 2.5
        && layer.y.abs() <= 2.5
        && (layer.width - cw).abs() <= 2.5
        && (layer.height - ch).abs() <= 2.5
        && (layer.crop_left - layer.crop_right).abs() <= 2.0
        && (layer.crop_top - layer.crop_bottom).abs() <= 2.0;
    let was_fit = !has_crop
        && (((cw - layer.width) * 0.5 - layer.x).abs() <= 3.0)
        && (((ch - layer.height) * 0.5 - layer.y).abs() <= 3.0)
        && ((layer.width - cw).abs() <= 3.0 || (layer.height - ch).abs() <= 3.0);

    let prev_geom = (
        layer.x,
        layer.y,
        layer.width,
        layer.height,
        layer.crop_left,
        layer.crop_top,
        layer.crop_right,
        layer.crop_bottom,
    );

    layer.source_width = new_source_w;
    layer.source_height = new_source_h;

    if was_fill {
        layer.fill_to_canvas(cw, ch);
    } else if was_fit {
        layer.fit_to_canvas(cw, ch);
    } else {
        let max_h_crop = (new_source_w - 16.0).max(0.0);
        let max_v_crop = (new_source_h - 16.0).max(0.0);
        layer.crop_left = layer.crop_left.clamp(0.0, max_h_crop);
        layer.crop_right = layer
            .crop_right
            .clamp(0.0, (max_h_crop - layer.crop_left).max(0.0));
        layer.crop_top = layer.crop_top.clamp(0.0, max_v_crop);
        layer.crop_bottom = layer
            .crop_bottom
            .clamp(0.0, (max_v_crop - layer.crop_top).max(0.0));
    }

    let new_geom = (
        layer.x,
        layer.y,
        layer.width,
        layer.height,
        layer.crop_left,
        layer.crop_top,
        layer.crop_right,
        layer.crop_bottom,
    );
    (true, new_geom != prev_geom)
}

pub fn parse_game_tags(raw: &Value) -> Vec<GameTag> {
    let Some(arr) = raw.get("tags").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let id = item["id"]
            .as_str()
            .map(str::trim)
            .map(str::to_string)
            .or_else(|| item["id"].as_i64().map(|n| n.to_string()))
            .or_else(|| item["id"].as_u64().map(|n| n.to_string()))
            .unwrap_or_default();
        let name = item["name"].as_str().unwrap_or("").trim().to_string();
        if id.is_empty() || name.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        out.push(GameTag { id, name });
    }
    out
}

pub fn filter_game_tags<'a>(tags: &'a [GameTag], query: &str) -> Vec<&'a GameTag> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return tags.iter().collect();
    }
    let mut prefix = Vec::new();
    let mut contains = Vec::new();
    for tag in tags {
        let lower = tag.name.to_ascii_lowercase();
        if lower.starts_with(&q) {
            prefix.push(tag);
        } else if lower.contains(&q) {
            contains.push(tag);
        }
    }
    prefix.extend(contains);
    prefix
}

fn normalize_match_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_space = true;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim().to_string()
}

fn contains_whole_phrase(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    let bytes = haystack.as_bytes();
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let end = abs + needle.len();
        let left_ok = abs == 0 || bytes[abs - 1] == b' ';
        let right_ok = end == bytes.len() || bytes[end] == b' ';
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn levenshtein_distance(a: &str, b: &str) -> usize {
    let a_bytes = a.as_bytes();
    let b_bytes = b.as_bytes();
    if a_bytes.is_empty() {
        return b_bytes.len();
    }
    if b_bytes.is_empty() {
        return a_bytes.len();
    }
    let mut prev: Vec<usize> = (0..=b_bytes.len()).collect();
    let mut curr = vec![0usize; b_bytes.len() + 1];
    for (i, &ca) in a_bytes.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in b_bytes.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_bytes.len()]
}

fn known_exe_tag_alias(exe_lower: &str) -> Option<&'static str> {
    match exe_lower {
        "javaw.exe" | "minecraft.windows.exe" | "minecraft.exe" => Some("minecraft"),
        "cs2.exe" => Some("counter strike 2"),
        "gta5.exe" => Some("grand theft auto v"),
        "r5apex.exe" => Some("apex legends"),
        "robloxplayerbeta.exe" => Some("roblox"),
        "tslgame.exe" => Some("pubg battlegrounds"),
        _ => None,
    }
}

pub fn match_game_tag<'a>(
    tags: &'a [GameTag],
    exe_name: &str,
    window_title: &str,
) -> Option<&'a GameTag> {
    if tags.is_empty() {
        return None;
    }
    let exe_base = normalize_exe_name(exe_name);
    let exe_lower = exe_base.to_ascii_lowercase();
    let exe_stem = exe_lower.strip_suffix(".exe").unwrap_or(&exe_lower);
    let exe_norm = normalize_match_text(exe_stem);
    let exe_compact = exe_norm.replace(' ', "");
    let title_norm = normalize_match_text(window_title);
    let title_compact = title_norm.replace(' ', "");
    let title_tokens: Vec<&str> = title_norm.split_whitespace().collect();
    let alias = known_exe_tag_alias(&exe_lower);

    let mut best: Option<(usize, &'a GameTag)> = None;
    for tag in tags {
        let tag_norm = normalize_match_text(&tag.name);
        if tag_norm.is_empty() {
            continue;
        }
        let tag_compact = tag_norm.replace(' ', "");
        let mut score = 0usize;

        if let Some(target_alias) = alias {
            if tag_norm == target_alias {
                score = score.max(1000);
            } else if tag_norm.starts_with(target_alias)
                && tag_norm.as_bytes().get(target_alias.len()) == Some(&b' ')
            {
                score = score.max(900);
            }
        }

        if !title_norm.is_empty() && title_norm == tag_norm {
            score = score.max(850);
        }
        if !exe_norm.is_empty() && exe_norm == tag_norm {
            score = score.max(820);
        }
        if tag_compact.len() >= 4 && !exe_compact.is_empty() && exe_compact == tag_compact {
            score = score.max(820);
        }
        if tag_norm.len() >= 3 && !title_norm.is_empty() {
            if title_norm.starts_with(&tag_norm)
                && title_norm
                    .as_bytes()
                    .get(tag_norm.len())
                    .is_none_or(|&b| b == b' ')
            {
                score = score.max(700 + tag_norm.len().min(50));
            } else if contains_whole_phrase(&title_norm, &tag_norm) {
                score = score.max(600 + tag_norm.len().min(50));
            }
        }
        if tag_compact.len() >= 4 && !exe_compact.is_empty() && exe_compact.contains(&tag_compact) {
            score = score.max(550 + tag_compact.len().min(50));
        }
        if title_norm.len() >= 4 && contains_whole_phrase(&tag_norm, &title_norm) {
            score = score.max(450 + title_norm.len().min(50));
        }

        if score == 0 && tag_compact.len() >= 5 {
            let tag_tokens: Vec<&str> = tag_norm.split_whitespace().collect();
            if !title_tokens.is_empty() && !tag_tokens.is_empty() {
                let matched_chars: usize = tag_tokens
                    .iter()
                    .filter(|tt| title_tokens.contains(tt))
                    .map(|tt| tt.len())
                    .sum();
                let total_chars: usize = tag_tokens.iter().map(|tt| tt.len()).sum();
                if total_chars > 0 && matched_chars >= 4 {
                    let ratio = (matched_chars as f32) / (total_chars as f32);
                    if ratio >= 0.70 {
                        score = score.max(300 + (ratio * 100.0) as usize);
                    }
                }
            }

            let candidates = [
                title_compact.as_str(),
                exe_compact.as_str(),
                title_tokens.first().copied().unwrap_or(""),
            ];
            for cand in candidates {
                if cand.len() < 5 {
                    continue;
                }
                let max_len = cand.len().max(tag_compact.len());
                if cand.len().abs_diff(tag_compact.len()) > 2 {
                    continue;
                }
                let dist = levenshtein_distance(cand, &tag_compact);
                let sim = 1.0 - (dist as f32) / (max_len as f32);
                if dist <= 2 && sim >= 0.80 {
                    score = score.max(250 + (sim * 100.0) as usize);
                }
            }
        }

        if score > 0 && best.is_none_or(|(best_score, _)| score > best_score) {
            best = Some((score, tag));
        }
    }
    best.map(|(_, tag)| tag)
}

pub fn build_create_room_params(title: &str, is_game_topic: bool, game_tag_id: &str) -> Value {
    let trimmed_tag = game_tag_id.trim();
    if is_game_topic {
        json!({
            "title": title,
            "isGameTopic": true,
            "hashtagId": GAMING_HASHTAG_ID,
            "gameTagId": if trimmed_tag.is_empty() { Value::Null } else { Value::String(trimmed_tag.to_string()) },
        })
    } else {
        json!({
            "title": title,
            "isGameTopic": false,
            "hashtagId": Value::Null,
            "gameTagId": Value::Null,
        })
    }
}

pub fn is_self_studio_window(title: &str, execute_name: &str) -> bool {
    let t = title.trim().to_ascii_lowercase();
    if t.contains("tiktok studio lite") || t.contains("tiktok live studio lite") {
        return true;
    }
    let base = execute_name
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    base == "tiktok-studio-lite.exe"
        || base.starts_with("tiktok-studio-lite.")
        || base == "mediasdk_server.exe"
        || base == "tiktok live studio.exe"
}

pub fn parse_hardware_catalog(raw: &Value) -> HardwareCatalog {
    let mut cat = HardwareCatalog {
        default_mic_id: raw
            .get("defaultMicId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string(),
        default_speaker_id: raw
            .get("defaultSpeakerId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string(),
        ..Default::default()
    };

    if let Some(monitors) = raw.get("monitors").and_then(Value::as_array) {
        for (i, m) in monitors.iter().enumerate() {
            let w = m["rect"]["width"].as_f64().unwrap_or(1920.0) as f32;
            let h = m["rect"]["height"].as_f64().unwrap_or(1080.0) as f32;
            let key = m["did"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map_or_else(|| format!("monitor_{i}"), str::to_string);
            cat.monitors.push(SourceCandidate {
                kind: LayerKind::Monitor,
                key,
                label: format!("Display {} ({}x{})", i + 1, w as i32, h as i32),
                source_width: w.max(64.0),
                source_height: h.max(64.0),
                payload: m.clone(),
            });
        }
    }

    if let Some(games) = raw.get("games").and_then(Value::as_array) {
        for (i, g) in games.iter().enumerate() {
            let exe = g["executeName"].as_str().unwrap_or("");
            let title = g["titleName"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| (!exe.trim().is_empty()).then_some(exe))
                .unwrap_or("Game")
                .trim();
            if is_self_studio_window(title, exe) {
                continue;
            }
            let w = g["windowSize"]["x"].as_f64().unwrap_or(1920.0) as f32;
            let h = g["windowSize"]["y"].as_f64().unwrap_or(1080.0) as f32;
            let hwnd = g["hwnd"]
                .as_str()
                .map(str::to_string)
                .or_else(|| g["hwnd"].as_u64().map(|n| n.to_string()))
                .unwrap_or_else(|| format!("game_{i}"));
            let exe_short = exe.rsplit(['\\', '/']).next().unwrap_or(exe).trim();
            let game_label = if exe_short.is_empty() || title.eq_ignore_ascii_case(exe_short) {
                title.to_string()
            } else {
                format!("[{exe_short}] {title}")
            };
            cat.games.push(SourceCandidate {
                kind: LayerKind::Game,
                key: format!("game_{hwnd}"),
                label: game_label,
                source_width: if w > 32.0 { w } else { 1920.0 },
                source_height: if h > 32.0 { h } else { 1080.0 },
                payload: g.clone(),
            });
        }
    }

    if let Some(windows) = raw.get("windows").and_then(Value::as_array) {
        for (i, wobj) in windows.iter().enumerate() {
            let title = wobj["titleName"].as_str().unwrap_or("").trim();
            let exe = wobj["executeName"].as_str().unwrap_or("");
            if title.is_empty() || is_self_studio_window(title, exe) {
                continue;
            }
            let w = wobj["windowSize"]["x"].as_f64().unwrap_or(1280.0) as f32;
            let h = wobj["windowSize"]["y"].as_f64().unwrap_or(720.0) as f32;
            let hwnd = wobj["hwnd"]
                .as_str()
                .map(str::to_string)
                .or_else(|| wobj["hwnd"].as_u64().map(|n| n.to_string()))
                .unwrap_or_else(|| format!("win_{i}"));
            let exe_short = exe.rsplit(['\\', '/']).next().unwrap_or(exe).trim();
            let label = if exe_short.is_empty() {
                title.to_string()
            } else {
                format!("[{exe_short}] {title}")
            };
            cat.windows.push(SourceCandidate {
                kind: LayerKind::Window,
                key: format!("win_{hwnd}"),
                label,
                source_width: if w > 32.0 { w } else { 1280.0 },
                source_height: if h > 32.0 { h } else { 720.0 },
                payload: wobj.clone(),
            });
        }
    }

    if let Some(cameras) = raw.get("cameras").and_then(Value::as_array) {
        for (i, cam) in cameras.iter().enumerate() {
            let name = cam["name"].as_str().unwrap_or("Camera").trim();
            let id = cam["id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map_or_else(|| format!("cam_{i}"), str::to_string);
            cat.cameras.push(SourceCandidate {
                kind: LayerKind::Camera,
                key: format!("cam_{id}"),
                label: name.to_string(),
                source_width: 1280.0,
                source_height: 720.0,
                payload: cam.clone(),
            });
        }
    }

    if let Some(mics) = raw.get("microphones").and_then(Value::as_array) {
        for (i, m) in mics.iter().enumerate() {
            let name = m["name"].as_str().unwrap_or("Microphone").trim();
            let id = m["id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map_or_else(|| format!("mic_{i}"), str::to_string);
            if id == DEFAULT_AUDIO_DEVICE_ID {
                continue;
            }
            cat.mics.push(AudioCandidate {
                kind: AudioChannelKind::Mic,
                id,
                label: name.to_string(),
                payload: m.clone(),
            });
        }
    }
    if !cat.mics.is_empty() || !cat.default_mic_id.is_empty() {
        cat.mics.insert(
            0,
            AudioCandidate {
                kind: AudioChannelKind::Mic,
                id: DEFAULT_AUDIO_DEVICE_ID.to_string(),
                label: "Default".to_string(),
                payload: default_audio_device_payload("Default"),
            },
        );
    }

    if let Some(speakers) = raw.get("speakers").and_then(Value::as_array) {
        for (i, s) in speakers.iter().enumerate() {
            let name = s["name"].as_str().unwrap_or("Speakers").trim();
            let id = s["id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map_or_else(|| format!("spk_{i}"), str::to_string);
            if id == DEFAULT_AUDIO_DEVICE_ID {
                continue;
            }
            cat.speakers.push(AudioCandidate {
                kind: AudioChannelKind::Speaker,
                id,
                label: name.to_string(),
                payload: s.clone(),
            });
        }
    }
    if !cat.speakers.is_empty() || !cat.default_speaker_id.is_empty() {
        cat.speakers.insert(
            0,
            AudioCandidate {
                kind: AudioChannelKind::Speaker,
                id: DEFAULT_AUDIO_DEVICE_ID.to_string(),
                label: "Default".to_string(),
                payload: default_audio_device_payload("Default"),
            },
        );
    }

    if let Some(apps) = raw.get("appAudios").and_then(Value::as_array) {
        for (i, a) in apps.iter().enumerate() {
            let exe_name = normalize_exe_name(
                a["exeName"]
                    .as_str()
                    .or_else(|| a["exe"].as_str())
                    .unwrap_or(""),
            );
            let title = a["windowTitle"]
                .as_str()
                .or_else(|| a["name"].as_str())
                .unwrap_or("")
                .trim();
            let display = if !title.is_empty() {
                title
            } else if !exe_name.is_empty() {
                exe_name.as_str()
            } else {
                continue;
            };
            let label = if !exe_name.is_empty()
                && !display
                    .to_ascii_lowercase()
                    .contains(&exe_name.to_ascii_lowercase())
            {
                format!("{display} ({exe_name})")
            } else {
                display.to_string()
            };
            let pid = parse_json_u64(&a["pid"]);
            let id = a["id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| (pid > 0).then(|| pid.to_string()))
                .or_else(|| {
                    (!exe_name.is_empty()).then(|| format!("app:{}", exe_name.to_ascii_lowercase()))
                })
                .unwrap_or_else(|| format!("app_aud_{i}"));
            cat.app_audios.push(AudioCandidate {
                kind: AudioChannelKind::App,
                id,
                label,
                payload: a.clone(),
            });
        }
    }

    cat.app_audio_supported = raw
        .get("appAudioSupported")
        .and_then(Value::as_bool)
        .unwrap_or(!cat.app_audios.is_empty());

    if let Some(encs) = raw.get("videoEncoders").and_then(Value::as_array) {
        for e in encs {
            let name = e["name"].as_str().unwrap_or("").trim();
            let codec = e["codec"].as_str().unwrap_or("h264").trim();
            let hw = e["hardware"].as_bool().unwrap_or(false);
            if !name.is_empty() {
                cat.encoders.push(EncoderCandidate {
                    label: format!(
                        "{} ({}, {})",
                        name,
                        codec.to_uppercase(),
                        if hw { "Hardware" } else { "Software" }
                    ),
                    codec: codec.to_string(),
                });
            }
        }
    }

    cat
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_decoder_handles_standard_and_data_uri_payloads() {
        let decoded = decode_base64_bytes("data:image/png;base64,SGVsbG8h").expect("valid base64");
        assert_eq!(decoded, b"Hello!");
    }

    #[test]
    fn layer_fit_and_magnetic_snap_preserve_obs_canvas_geometry() {
        let mut layer = ObsLayer {
            id: "l1".into(),
            name: "Cam".into(),
            kind: LayerKind::Camera,
            source_key: "c1".into(),
            x: 7.0,
            y: -6.0,
            width: 640.0,
            height: 360.0,
            source_width: 1280.0,
            source_height: 720.0,
            ..ObsLayer::default()
        };

        apply_handle_drag(
            &mut layer,
            DragHandle::MoveInside,
            Vec2::ZERO,
            1920.0,
            1080.0,
            12.0,
        );
        assert_eq!(layer.x, 0.0);
        assert_eq!(layer.y, 0.0);

        apply_handle_drag(
            &mut layer,
            DragHandle::BottomRight,
            Vec2::new(160.0, 90.0),
            1920.0,
            1080.0,
            0.0,
        );
        assert_eq!(layer.width, 800.0);
        assert_eq!(layer.height, 450.0);

        layer.fit_to_canvas(1080.0, 1920.0);
        assert_eq!(layer.width, 1080.0);
        assert_eq!(layer.height, 608.0);
        assert_eq!(layer.x, 0.0);
        assert_eq!(layer.y, 656.0);
    }

    #[test]
    fn profile_deserializes_legacy_json_and_persists_cached_account() {
        let mut legacy = serde_json::to_value(ObsProfile::default()).expect("to_value");
        if let Some(obj) = legacy.as_object_mut() {
            obj.remove("last_nickname");
            obj.remove("last_uid");
        }
        let parsed: ObsProfile = serde_json::from_value(legacy).expect("legacy profile");
        assert!(parsed.last_nickname.is_empty());
        assert!(parsed.last_uid.is_empty());
    }

    fn test_layer(id: &str, x: f32, y: f32, w: f32, h: f32) -> ObsLayer {
        ObsLayer {
            id: id.into(),
            name: format!("Layer {id}"),
            kind: LayerKind::Monitor,
            source_key: "m".into(),
            x,
            y,
            width: w,
            height: h,
            source_width: w,
            source_height: h,
            ..ObsLayer::default()
        }
    }

    #[test]
    fn undo_history_is_bounded_and_redo_clears_on_new_edit() {
        let mut h = UndoHistory::new(3);
        assert!(!h.can_undo());
        for before in 0..5 {
            h.record(before);
        }
        // Only the newest 3 "before" states survive: 2, 3, 4. Current state is 5.
        assert_eq!(h.undo(5), Some(4));
        assert_eq!(h.undo(4), Some(3));
        assert_eq!(h.undo(3), Some(2));
        assert_eq!(h.undo(2), None);
        assert!(h.can_redo());
        assert_eq!(h.redo(2), Some(3));
        assert_eq!(h.redo(3), Some(4));
        h.record(4);
        assert!(!h.can_redo());
        assert_eq!(h.redo(9), None);
        assert_eq!(h.undo(7), Some(4));
    }

    #[test]
    fn nudge_moves_one_or_ten_canvas_pixels() {
        let mut l = test_layer("a", 100.0, 50.0, 640.0, 360.0);
        nudge_layer(&mut l, 1, 0, false);
        assert_eq!((l.x, l.y), (101.0, 50.0));
        nudge_layer(&mut l, 0, -1, true);
        assert_eq!((l.x, l.y), (101.0, 40.0));
        nudge_layer(&mut l, -5, 3, false);
        assert_eq!((l.x, l.y), (100.0, 41.0));
    }

    #[test]
    fn snap_reports_guides_for_edges_and_center() {
        let mut l = test_layer("a", 5.0, 1070.0 - 360.0 + 4.0, 640.0, 360.0);
        let g = snap_layer_to_guides(&mut l, 1920.0, 1080.0, 12.0);
        assert_eq!(g.x, Some(0.0));
        assert_eq!(g.y, Some(1080.0));
        assert_eq!((l.x, l.y), (0.0, 720.0));

        let mut c = test_layer("b", 645.0, 355.0, 640.0, 360.0);
        let g = snap_layer_to_guides(&mut c, 1920.0, 1080.0, 12.0);
        assert_eq!(g.x, Some(960.0));
        assert_eq!(g.y, Some(540.0));
        assert_eq!((c.x, c.y), (640.0, 360.0));

        let mut far = test_layer("c", 300.0, 200.0, 640.0, 360.0);
        assert_eq!(
            snap_layer_to_guides(&mut far, 1920.0, 1080.0, 12.0),
            SnapGuides::default()
        );
    }

    #[test]
    fn slow_drag_can_leave_a_snap_line() {
        let mut target = test_layer("a", 0.0, 300.0, 640.0, 360.0);
        let mut raw = target.clone();
        // 4 px per frame: snapping on the target must not swallow the accumulated motion.
        let mut last = SnapGuides::default();
        for _ in 0..5 {
            last = apply_drag_step(
                &mut raw,
                &mut target,
                DragHandle::MoveInside,
                Vec2::new(4.0, 0.0),
                1920.0,
                1080.0,
                12.0,
            );
        }
        assert_eq!(raw.x, 20.0);
        assert_eq!(target.x, 20.0);
        assert_eq!(last.x, None);
    }

    #[test]
    fn layer_label_drops_device_size_suffix() {
        assert_eq!(layer_display_name("Display 1 (1920x1080)"), "Display 1");
        assert_eq!(layer_display_name("Camera (Front)"), "Camera (Front)");
        assert_eq!(layer_display_name("Game"), "Game");
        assert_eq!(layer_display_name("Clip (x)"), "Clip (x)");
        let d = duplicate_layer(&test_layer("a", 0.0, 0.0, 10.0, 10.0), "b".into());
        assert_eq!(d.id, "b");
        assert_eq!(d.name, "Layer a Copy");
        assert_eq!((d.x, d.y), (20.0, 20.0));
    }

    #[test]
    fn display_slot_maps_to_bottom_to_top_index() {
        // Layers bottom-to-top: [A, B, C]. Display shows C, B, A.
        let mut v = vec!['A', 'B', 'C'];
        // Drag A (index 0, shown last) to the very top slot.
        let to = display_slot_to_layer_index(0, 0, 3);
        assert!(move_item(&mut v, 0, to));
        assert_eq!(v, vec!['B', 'C', 'A']);
        // Drag A (now index 2, shown first) below the last row.
        let to = display_slot_to_layer_index(2, 3, 3);
        assert!(move_item(&mut v, 2, to));
        assert_eq!(v, vec!['A', 'B', 'C']);
        // Dropping onto its own slot is a no-op.
        let to = display_slot_to_layer_index(1, 1, 3);
        assert!(!move_item(&mut v, 1, to));
        assert_eq!(display_slot_to_layer_index(1, 2, 3), 1);
    }

    #[test]
    fn go_live_needs_engine_sign_in_and_a_visible_source() {
        let mut hidden = test_layer("a", 0.0, 0.0, 10.0, 10.0);
        hidden.visible = false;
        let shown = test_layer("b", 0.0, 0.0, 10.0, 10.0);
        assert_eq!(go_live_blocker(false, false, true, &[]), Some("Starting"));
        assert_eq!(
            go_live_blocker(true, true, true, std::slice::from_ref(&shown)),
            Some("Please wait")
        );
        assert_eq!(
            go_live_blocker(true, false, false, std::slice::from_ref(&shown)),
            Some("Sign in first")
        );
        assert_eq!(
            go_live_blocker(true, false, true, std::slice::from_ref(&hidden)),
            Some("Add a source")
        );
        assert_eq!(go_live_blocker(true, false, true, &[hidden, shown]), None);
    }

    #[test]
    fn link_health_uses_bitrate_ratio_and_new_drops() {
        assert_eq!(link_health(0.0, 6000, 0, 0), LinkHealth::Unknown);
        assert_eq!(link_health(5900.0, 6000, 0, 3), LinkHealth::Good);
        assert_eq!(link_health(5900.0, 6000, 4, 3), LinkHealth::Fair);
        assert_eq!(link_health(3600.0, 6000, 0, 3), LinkHealth::Fair);
        assert_eq!(link_health(1200.0, 6000, 0, 3), LinkHealth::Poor);
        assert_eq!(link_health(5900.0, 6000, 90, 3), LinkHealth::Poor);
    }

    #[test]
    fn fader_maps_pointer_and_wheel_steps() {
        assert_eq!(fader_value_from_x(0.0, 0.0, 200.0), 0.0);
        assert_eq!(fader_value_from_x(100.0, 0.0, 200.0), 1.0);
        assert_eq!(fader_value_from_x(500.0, 0.0, 200.0), 2.0);
        assert_eq!(fader_step(1.0, 1), 1.05);
        assert_eq!(fader_step(1.0, -3), 0.85);
        assert_eq!(fader_step(1.98, 2), 2.0);
        assert_eq!(fader_step(0.02, -1), 0.0);
    }

    #[test]
    fn physical_stage_rect_snaps_to_exact_device_pixels_across_dpi_scales() {
        let viewport = Rect::from_min_max(Pos2::new(10.3, 52.7), Pos2::new(1209.7, 468.3));
        for ppp in [1.0_f32, 1.25, 1.5, 2.0] {
            let (snapped, (phys_w, phys_h)) =
                compute_physical_stage_rect(viewport, 1920.0, 1080.0, ppp);
            let min_x_px = snapped.min.x * ppp;
            let min_y_px = snapped.min.y * ppp;
            let max_x_px = snapped.max.x * ppp;
            let max_y_px = snapped.max.y * ppp;

            assert!((min_x_px - min_x_px.round()).abs() < 1e-3);
            assert!((min_y_px - min_y_px.round()).abs() < 1e-3);
            assert!((max_x_px - max_x_px.round()).abs() < 1e-3);
            assert!((max_y_px - max_y_px.round()).abs() < 1e-3);
            assert_eq!(phys_w, (snapped.width() * ppp).round() as u32);
            assert_eq!(phys_h, (snapped.height() * ppp).round() as u32);
            assert!(phys_w >= 64 && phys_h >= 64);
        }
    }

    fn test_audio_channel(id: &str, kind: AudioChannelKind, dev_id: &str) -> ObsAudioChannel {
        ObsAudioChannel {
            id: id.into(),
            name: kind.label().into(),
            kind,
            device_id: dev_id.into(),
            device_payload: json!({ "id": dev_id, "name": format!("Dev {dev_id}") }),
            ..ObsAudioChannel::default()
        }
    }

    #[test]
    fn audio_default_migration_updates_auto_desktop_once_and_preserves_user_channels() {
        let mut profile = ObsProfile {
            audio_channels: vec![
                test_audio_channel("aud_mic_100_1", AudioChannelKind::Mic, "mic_vm"),
                test_audio_channel("aud_spk_100_2", AudioChannelKind::Speaker, "spk_cable"),
                test_audio_channel("aud_100_3", AudioChannelKind::Speaker, "spk_user_custom"),
            ],
            ..Default::default()
        };
        assert!(!profile.audio_default_migrated);

        assert!(migrate_audio_defaults(&mut profile));
        assert!(profile.audio_default_migrated);
        assert_eq!(profile.audio_channels[0].device_id, "mic_vm");
        assert_eq!(profile.audio_channels[1].device_id, DEFAULT_AUDIO_DEVICE_ID);
        assert_eq!(
            profile.audio_channels[1].to_bridge_json()["device"]["id"],
            DEFAULT_AUDIO_DEVICE_ID
        );
        assert_eq!(profile.audio_channels[2].device_id, "spk_user_custom");

        // User explicitly selects a specific speaker later; migration must not run again.
        profile.audio_channels[1].device_id = "spk_headphones".into();
        profile.audio_channels[1].device_payload =
            json!({ "id": "spk_headphones", "name": "Headphones" });
        assert!(!migrate_audio_defaults(&mut profile));
        assert_eq!(profile.audio_channels[1].device_id, "spk_headphones");
    }

    #[test]
    fn catalog_prepends_default_entry_and_resolves_default_device_labels() {
        let cat = parse_hardware_catalog(&json!({
            "defaultMicId": "mic_usb",
            "defaultSpeakerId": "spk_realtek",
            "appAudioSupported": true,
            "microphones": [
                { "id": "mic_vm", "name": "Voicemeeter Out" },
                { "id": "mic_usb", "name": "USB Condenser Mic" }
            ],
            "speakers": [
                { "id": "spk_cable", "name": "CABLE In 16ch" },
                { "id": "spk_realtek", "name": "Speakers (Realtek Audio)" }
            ],
            "appAudios": [
                { "id": "4242", "name": "Minecraft", "exe": "javaw.exe", "pid": 4242 }
            ]
        }));

        assert!(cat.app_audio_supported);
        assert_eq!(cat.mics[0].id, DEFAULT_AUDIO_DEVICE_ID);
        assert_eq!(cat.mics[0].label, "Default");
        assert_eq!(cat.speakers[0].id, DEFAULT_AUDIO_DEVICE_ID);
        assert_eq!(cat.speakers[0].label, "Default");
        assert_eq!(cat.app_audios.len(), 1);
        assert_eq!(cat.app_audios[0].label, "Minecraft (javaw.exe)");

        let def_mic =
            test_audio_channel("aud_mic_1", AudioChannelKind::Mic, DEFAULT_AUDIO_DEVICE_ID);
        let def_spk = test_audio_channel(
            "aud_spk_1",
            AudioChannelKind::Speaker,
            DEFAULT_AUDIO_DEVICE_ID,
        );
        let custom_spk = test_audio_channel("aud_2", AudioChannelKind::Speaker, "spk_cable");
        assert_eq!(
            resolve_audio_channel_device_label(&def_mic, &cat),
            "USB Condenser Mic"
        );
        assert_eq!(
            resolve_audio_channel_device_label(&def_spk, &cat),
            "Speakers (Realtek Audio)"
        );
        assert_eq!(
            resolve_audio_channel_device_label(&custom_spk, &cat),
            "CABLE In 16ch"
        );
    }

    #[test]
    fn app_audio_auto_add_binds_process_dedupes_exe_and_respects_support_flag() {
        let mut game = test_layer("g1", 0.0, 0.0, 1920.0, 1080.0);
        game.kind = LayerKind::Game;
        game.name = "Minecraft (1920x1080)".into();
        game.payload = json!({
            "pid": "4242",
            "executeName": "C:\\Program Files\\Java\\bin\\javaw.exe",
            "titleName": "Minecraft 1.21.4"
        });

        // Disabled when app audio is unsupported.
        assert!(maybe_build_auto_app_audio(&game, &[], false, "aud_app_1".into()).is_none());

        // Created for Game source.
        let ch = maybe_build_auto_app_audio(&game, &[], true, "aud_app_1".into())
            .expect("auto app audio channel");
        assert_eq!(ch.name, "Minecraft Audio");
        assert_eq!(ch.kind, AudioChannelKind::App);
        let target = ch.target.as_ref().expect("app target");
        assert_eq!(target.pid, 4242);
        assert_eq!(target.exe_name, "javaw.exe");
        assert_eq!(target.window_title, "Minecraft 1.21.4");
        let bridge_json = ch.to_bridge_json();
        assert_eq!(bridge_json["kind"], "app");
        assert_eq!(bridge_json["target"]["pid"], 4242);
        assert_eq!(bridge_json["target"]["exeName"], "javaw.exe");
        assert_eq!(bridge_json["target"]["windowTitle"], "Minecraft 1.21.4");

        // Deduplicated case-insensitively when another source uses the same exe.
        let mut second_mc = game.clone();
        second_mc.id = "g2".into();
        second_mc.kind = LayerKind::Window;
        second_mc.payload = json!({
            "pid": 9999,
            "executeName": "JAVAW.EXE",
            "titleName": "Minecraft Launcher"
        });
        assert!(
            maybe_build_auto_app_audio(
                &second_mc,
                std::slice::from_ref(&ch),
                true,
                "aud_app_2".into()
            )
            .is_none()
        );

        // Allowed for a different Window source exe.
        let mut notepad = test_layer("w1", 0.0, 0.0, 1000.0, 700.0);
        notepad.kind = LayerKind::Window;
        notepad.name = "Notepad".into();
        notepad.payload = json!({
            "pid": 5150,
            "executeName": "notepad.exe",
            "titleName": "notes.txt - Notepad"
        });
        let win_ch = maybe_build_auto_app_audio(
            &notepad,
            std::slice::from_ref(&ch),
            true,
            "aud_app_3".into(),
        )
        .expect("window app audio");
        assert_eq!(win_ch.name, "Notepad Audio");
        assert_eq!(
            win_ch.target.as_ref().expect("target").exe_name,
            "notepad.exe"
        );

        // Monitor / Camera / Image never auto-add app audio.
        let mon = test_layer("m1", 0.0, 0.0, 1920.0, 1080.0);
        assert!(maybe_build_auto_app_audio(&mon, &[], true, "aud_app_4".into()).is_none());
    }

    #[test]
    fn fill_to_canvas_covers_exact_canvas_with_symmetric_crop() {
        // Wider source (2560x1080) on 1920x1080 -> symmetric horizontal crop.
        let mut wide = test_layer("w", 100.0, 50.0, 640.0, 360.0);
        wide.source_width = 2560.0;
        wide.source_height = 1080.0;
        wide.fill_to_canvas(1920.0, 1080.0);
        assert_eq!(
            (wide.x, wide.y, wide.width, wide.height),
            (0.0, 0.0, 1920.0, 1080.0)
        );
        assert_eq!(wide.crop_left, 320.0);
        assert_eq!(wide.crop_right, 320.0);
        assert_eq!(wide.crop_top, 0.0);
        assert_eq!(wide.crop_bottom, 0.0);

        // Taller source (1920x1200) on 1920x1080 -> symmetric vertical crop.
        let mut tall = test_layer("t", 0.0, 0.0, 1920.0, 1200.0);
        tall.fill_to_canvas(1920.0, 1080.0);
        assert_eq!(
            (tall.x, tall.y, tall.width, tall.height),
            (0.0, 0.0, 1920.0, 1080.0)
        );
        assert_eq!(tall.crop_left, 0.0);
        assert_eq!(tall.crop_right, 0.0);
        assert_eq!(tall.crop_top, 60.0);
        assert_eq!(tall.crop_bottom, 60.0);

        // Landscape source (1920x1080) on portrait canvas (1080x1920) -> exact uniform cover.
        let mut port = test_layer("p", 0.0, 0.0, 1920.0, 1080.0);
        port.fill_to_canvas(1080.0, 1920.0);
        assert_eq!(
            (port.x, port.y, port.width, port.height),
            (0.0, 0.0, 1080.0, 1920.0)
        );
        assert_eq!(port.crop_left, port.crop_right);
        assert!((port.crop_left - 656.25).abs() < 1e-3);
        let clipped_w = port.source_width - port.crop_left - port.crop_right;
        let clipped_h = port.source_height - port.crop_top - port.crop_bottom;
        let scale_x = port.width / clipped_w;
        let scale_y = port.height / clipped_h;
        assert!((scale_x - scale_y).abs() < 1e-4);

        // Non-integer aspect (1000x700 on 1920x1080) -> symmetric top/bottom crop, uniform scale.
        let mut win = test_layer("win", 0.0, 0.0, 1000.0, 700.0);
        win.fill_to_canvas(1920.0, 1080.0);
        assert_eq!(win.crop_top, win.crop_bottom);
        assert_eq!((win.crop_left, win.crop_right), (0.0, 0.0));
        let eff_h = win.source_height - win.crop_top - win.crop_bottom;
        assert!((win.width / win.source_width - win.height / eff_h).abs() < 1e-4);
    }

    #[test]
    fn new_game_layer_aspect_rule_chooses_fill_within_five_percent_otherwise_fit() {
        assert!(should_fill_new_game_layer(1920.0, 1080.0, 1920.0, 1080.0));
        assert!(should_fill_new_game_layer(1280.0, 700.0, 1920.0, 1080.0)); // ~2.86% diff
        assert!(should_fill_new_game_layer(
            1866.6666, 1000.0, 1920.0, 1080.0
        )); // 5.0% diff
        assert!(!should_fill_new_game_layer(1920.0, 1200.0, 1920.0, 1080.0)); // 10% diff
        assert!(!should_fill_new_game_layer(1024.0, 768.0, 1920.0, 1080.0)); // 25% diff
        assert!(!should_fill_new_game_layer(1920.0, 1080.0, 1080.0, 1920.0)); // portrait

        let mut game_near = test_layer("g_near", 0.0, 0.0, 1920.0, 1080.0);
        game_near.kind = LayerKind::Game;
        let mut game_far = test_layer("g_far", 0.0, 0.0, 1920.0, 1080.0);
        game_far.kind = LayerKind::Game;
        let mut win_new = test_layer("w_new", 0.0, 0.0, 1280.0, 720.0);
        win_new.kind = LayerKind::Window;
        let mut existing = test_layer("w_old", 40.0, 50.0, 800.0, 600.0);
        existing.kind = LayerKind::Window;

        let mut layers = vec![game_near, game_far, win_new, existing];
        let mut just_added = HashSet::from([
            "g_near".to_string(),
            "g_far".to_string(),
            "w_new".to_string(),
        ]);
        let synced = parse_synced_layers(&json!({
            "layers": [
                { "id": "g_near", "sourceWidth": 1280, "sourceHeight": 700, "method": "game" },
                { "id": "g_far", "sourceWidth": 1024, "sourceHeight": 768, "method": "game" },
                { "id": "w_new", "sourceWidth": 1000, "sourceHeight": 700, "method": "wgc" },
                { "id": "w_old", "sourceWidth": 900, "sourceHeight": 650, "method": "wgc" }
            ]
        }));

        let updated =
            apply_synced_layer_sizes(&mut layers, &synced, &mut just_added, 1920.0, 1080.0);
        assert_eq!(updated.len(), 4);
        assert!(just_added.is_empty());

        // g_near -> Fill (covers canvas, symmetric horizontal crop).
        assert_eq!((layers[0].width, layers[0].height), (1920.0, 1080.0));
        assert!(layers[0].crop_left > 0.0 && layers[0].crop_left == layers[0].crop_right);

        // g_far (4:3) -> Fit (centered, no crop).
        assert_eq!((layers[1].width, layers[1].height), (1440.0, 1080.0));
        assert_eq!(layers[1].x, 240.0);
        assert_eq!(layers[1].crop_left, 0.0);

        // w_new (Window) -> Fit to client size (no borders).
        assert_eq!(
            (layers[2].source_width, layers[2].source_height),
            (1000.0, 700.0)
        );
        assert_eq!((layers[2].width, layers[2].height), (1543.0, 1080.0));
        assert_eq!(layers[2].crop_left, 0.0);

        // w_old -> updates source_width/height but keeps custom x/y/width/height.
        assert_eq!(
            (layers[3].source_width, layers[3].source_height),
            (900.0, 650.0)
        );
        assert_eq!(
            (layers[3].x, layers[3].y, layers[3].width, layers[3].height),
            (40.0, 50.0, 800.0, 600.0)
        );
    }

    #[test]
    fn game_tag_matching_handles_minecraft_exes_and_fuzzy_names() {
        let tags = parse_game_tags(&json!({
            "tags": [
                { "id": "71", "name": "Minecraft" },
                { "id": 72, "name": "VALORANT" },
                { "id": "73", "name": "Counter-Strike" },
                { "id": "74", "name": "Counter-Strike 2" },
                { "id": "75", "name": "Genshin Impact" },
                { "id": "76", "name": "Elden Ring" },
                { "id": "77", "name": "Fortnite" }
            ]
        }));
        assert_eq!(tags.len(), 7);

        // Minecraft aliases: javaw.exe and Minecraft.Windows.exe
        assert_eq!(
            match_game_tag(&tags, "C:\\Java\\bin\\javaw.exe", "Lunar Client 1.8.9")
                .map(|t| t.id.as_str()),
            Some("71")
        );
        assert_eq!(
            match_game_tag(&tags, "Minecraft.Windows.exe", "Minecraft").map(|t| t.id.as_str()),
            Some("71")
        );

        // Exact / normalized / exe compact / fuzzy matches
        assert_eq!(
            match_game_tag(&tags, "VALORANT-Win64-Shipping.exe", "VALORANT  ")
                .map(|t| t.id.as_str()),
            Some("72")
        );
        assert_eq!(
            match_game_tag(&tags, "cs2.exe", "Counter-Strike 2").map(|t| t.id.as_str()),
            Some("74")
        );
        assert_eq!(
            match_game_tag(&tags, "GenshinImpact.exe", "").map(|t| t.id.as_str()),
            Some("75")
        );
        assert_eq!(
            match_game_tag(&tags, "eldenring.exe", "ELDEN RING™").map(|t| t.id.as_str()),
            Some("76")
        );
        assert_eq!(
            match_game_tag(&tags, "unknown.exe", "Minecrft").map(|t| t.id.as_str()),
            Some("71")
        );
        assert_eq!(
            match_game_tag(&tags, "notepad.exe", "notes.txt - Notepad"),
            None
        );

        // Search filter ranks prefix hits before mid-string hits.
        let filtered = filter_game_tags(&tags, "mine");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "Minecraft");

        // createRoom params include hashtagId: 5 and gameTagId when is_game_topic is true.
        let p_game = build_create_room_params("Playing MC", true, "71");
        assert_eq!(p_game["hashtagId"], 5);
        assert_eq!(p_game["gameTagId"], "71");
        assert_eq!(p_game["isGameTopic"], true);

        let p_non_game = build_create_room_params("Chatting", false, "71");
        assert_eq!(p_non_game["hashtagId"], Value::Null);
        assert_eq!(p_non_game["gameTagId"], Value::Null);
        assert_eq!(p_non_game["isGameTopic"], false);
    }

    #[test]
    fn boost_cards_parser_normalizes_types_dedupes_and_skips_invalid() {
        let cards = parse_boost_cards(&json!({
            "ok": true,
            "statusCode": 0,
            "cards": [
                {
                    "id": "card_101",
                    "taskId": "task_9",
                    "name": "  Promote Card  ",
                    "status": 1,
                    "expireTime": 1_800_000_000,
                    "effectiveDurationSec": 900,
                    "cardSource": "activity"
                },
                {
                    "id": "card_101",
                    "taskId": "dup",
                    "name": "Duplicate"
                },
                {
                    "id": 202,
                    "taskId": 88,
                    "name": "",
                    "status": "2",
                    "expireTime": 1_800_000_000_000_i64,
                    "effectiveDurationSec": "3600",
                    "cardSource": 3
                },
                {
                    "id": "",
                    "name": "Missing ID"
                }
            ],
            "total": 2
        }));
        assert_eq!(cards.len(), 2);
        assert_eq!(
            cards[0],
            BoostCard {
                id: "card_101".into(),
                task_id: "task_9".into(),
                name: "Promote Card".into(),
                status: 1,
                expire_time: 1_800_000_000,
                effective_duration_sec: 900,
                card_source: "activity".into(),
            }
        );
        assert_eq!(
            cards[1],
            BoostCard {
                id: "202".into(),
                task_id: "88".into(),
                name: "Boost Card".into(),
                status: 2,
                expire_time: 1_800_000_000,
                effective_duration_sec: 3600,
                card_source: "3".into(),
            }
        );
        assert!(parse_boost_cards(&json!({})).is_empty());
    }

    #[test]
    fn boost_duration_and_expiry_format_compactly() {
        assert_eq!(format_boost_duration(0), "");
        assert_eq!(format_boost_duration(-10), "");
        assert_eq!(format_boost_duration(45), "45s");
        assert_eq!(format_boost_duration(900), "15m");
        assert_eq!(format_boost_duration(3600), "1h");
        assert_eq!(format_boost_duration(5400), "1h 30m");

        let now = 1_750_000_000;
        assert_eq!(format_boost_expiry(0, now), "");
        assert_eq!(format_boost_expiry(now, now), "Expired");
        assert_eq!(format_boost_expiry(now - 60, now), "Expired");
        assert_eq!(format_boost_expiry(now + 30, now), "<1m left");
        assert_eq!(format_boost_expiry(now + 15 * 60, now), "15m left");
        assert_eq!(format_boost_expiry(now + 5 * 3600 + 120, now), "5h left");
        assert_eq!(format_boost_expiry(now + 2 * 86_400 + 3600, now), "2d left");
    }

    #[test]
    fn boost_use_blocker_enforces_sign_in_expiry_active_and_live() {
        assert_eq!(
            boost_use_blocker(false, false, false, false),
            Some("Sign in first")
        );
        assert_eq!(boost_use_blocker(true, false, false, true), Some("Expired"));
        assert_eq!(
            boost_use_blocker(true, true, true, false),
            Some("Already active")
        );
        assert_eq!(
            boost_use_blocker(true, false, false, false),
            Some("Go live first")
        );
        assert_eq!(boost_use_blocker(true, true, false, false), None);
    }

    #[test]
    fn flatten_scene_layers_expands_nested_scenes_safely_and_applies_group_visibility() {
        let mut grp = test_layer("grp_1", 0.0, 0.0, 1920.0, 1080.0);
        grp.kind = LayerKind::Group;
        grp.visible = false;

        let mut child = test_layer("child_1", 10.0, 10.0, 400.0, 300.0);
        child.group_id = Some("grp_1".into());
        child.visible = true;

        let mut nested = test_layer("nest_1", 0.0, 0.0, 1920.0, 1080.0);
        nested.kind = LayerKind::NestedScene;
        nested.nested_scene_id = "scene_2".into();

        let mut cyclic = test_layer("cyc_1", 0.0, 0.0, 1920.0, 1080.0);
        cyclic.kind = LayerKind::NestedScene;
        cyclic.nested_scene_id = "scene_1".into();

        let sub_cam = test_layer("sub_cam", 100.0, 100.0, 320.0, 180.0);

        let scenes = vec![
            ObsScene {
                id: "scene_1".into(),
                name: "Main".into(),
                layers: vec![grp, child, nested],
            },
            ObsScene {
                id: "scene_2".into(),
                name: "Overlay".into(),
                layers: vec![sub_cam, cyclic],
            },
        ];

        let flat = flatten_scene_layers(&scenes, 0);
        assert_eq!(flat.len(), 2);
        assert_eq!(flat[0].id, "child_1");
        assert!(!flat[0].visible); // inherited hidden state from grp_1
        assert_eq!(flat[1].id, "nest_1_sub_cam");
        assert!(flat[1].visible);
    }

    #[test]
    fn audio_filter_clipboard_and_db_meter_math_preserve_obs_ranges() {
        let mut mic = test_audio_channel("m1", AudioChannelKind::Mic, "default");
        mic.ans_option = 3;
        mic.agc_option = 2;
        mic.aec_option = 1;
        mic.mono = true;
        mic.sync_offset_ms = 85;
        mic.balance = -0.25;
        mic.monitor_type = 3;

        let clip = mic.copy_filters();
        let mut dest = test_audio_channel("m2", AudioChannelKind::Speaker, "default");
        dest.paste_filters(&clip);
        assert_eq!(dest.ans_option, 3);
        assert_eq!(dest.aec_option, 1);
        assert_eq!(dest.sync_offset_ms, 85);
        assert_eq!(dest.monitor_type, 3);
        assert!((dest.balance - (-0.25)).abs() < 1e-6);

        assert!((linear_peak_to_db(0.0) - (-60.0)).abs() < 1e-5);
        assert!((linear_peak_to_db(1.0) - 0.0).abs() < 1e-5);
        assert!((db_to_meter_fraction(-60.0) - 0.0).abs() < 1e-5);
        assert!((db_to_meter_fraction(-30.0) - 0.5).abs() < 1e-5);
        assert!((db_to_meter_fraction(0.0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn visual_filter_config_serializes_bridge_json_for_all_supported_kinds() {
        let ck = VisualFilterConfig::new("f1".into(), VisualFilterKind::ChromaKey);
        let j = ck.to_bridge_json();
        assert_eq!(j["kind"], "chroma_key");
        assert_eq!(j["color"], 0x00ff00);
        assert_eq!(j["similarity"], 35.0);

        let mut cc = VisualFilterConfig::new("f2".into(), VisualFilterKind::ColorCorrection);
        cc.saturation = -50.0;
        let jc = cc.to_bridge_json();
        assert_eq!(jc["kind"], "color_correction");
        assert_eq!(jc["saturation"], -50.0);
    }

    #[test]
    fn runtime_cadence_pauses_when_minimized_and_throttles_for_eco_and_unfocused_gaming() {
        let base = RuntimePowerInput {
            minimized: false,
            focused: true,
            preview_enabled: true,
            has_visible_layers: true,
            has_audio_channels: true,
            is_live: false,
            is_recording: false,
            eco_mode: false,
            busy_or_polling: false,
        };

        // Focused offline: fluid ~60 FPS local preview
        let normal = compute_runtime_cadence(base);
        assert_eq!(normal.preview_interval_ms, Some(16));
        assert_eq!(normal.peaks_interval_ms, Some(100));
        assert!(normal.allow_mediasdk_snapshot);
        assert!(!normal.drop_preview_buffers);

        // Unfocused while live (2nd monitor gaming): fluid ~36 FPS fast GDI, zero MediaSDK GPU stalls
        let gaming = compute_runtime_cadence(RuntimePowerInput {
            focused: false,
            is_live: true,
            ..base
        });
        assert_eq!(gaming.preview_interval_ms, Some(28));
        assert_eq!(gaming.peaks_interval_ms, Some(180));
        assert!(!gaming.allow_mediasdk_snapshot);
        assert!(gaming.fast_preview_scale);
        assert_eq!(gaming.max_preview_dim, 960);

        // High 3D shader GPU usage alone must NOT trigger stress while NVENC holds steady FPS
        assert!(!is_live_stream_genuinely_stressed(
            59.0, 60, 52.0, 5800.0, 6000
        ));
        assert!(is_live_stream_genuinely_stressed(
            42.0, 60, 52.0, 5800.0, 6000
        ));
        assert!(is_live_stream_genuinely_stressed(
            59.0, 60, 95.0, 5800.0, 6000
        ));
        assert!(is_live_stream_genuinely_stressed(
            59.0, 60, 45.0, 1800.0, 6000
        ));

        // Eco mode while live: preview auto-paused and buffers dropped
        let eco_live = compute_runtime_cadence(RuntimePowerInput {
            eco_mode: true,
            is_live: true,
            ..base
        });
        assert_eq!(eco_live.preview_interval_ms, None);
        assert!(eco_live.drop_preview_buffers);
        assert!(eco_live.preview_paused_by_eco);

        // Minimized offline: 0 polling, 0 repaint, buffers dropped
        let min_idle = compute_runtime_cadence(RuntimePowerInput {
            minimized: true,
            ..base
        });
        assert_eq!(min_idle.preview_interval_ms, None);
        assert_eq!(min_idle.peaks_interval_ms, None);
        assert_eq!(min_idle.repaint_interval_ms, None);
        assert!(min_idle.drop_preview_buffers);

        // Idle offline with preview off & no audio: 0 repaint
        let idle = compute_runtime_cadence(RuntimePowerInput {
            preview_enabled: false,
            has_audio_channels: false,
            ..base
        });
        assert_eq!(idle.repaint_interval_ms, None);
        assert!(idle.drop_preview_buffers);

        // Eco preview cap keeps aspect ratio at max 640px
        assert_eq!(
            effective_preview_target_size(Some((1280, 720)), 1920, 1080, 640),
            Some((640, 360))
        );
        assert_eq!(
            effective_preview_target_size(Some((500, 281)), 1920, 1080, 640),
            Some((500, 281))
        );
    }

    #[test]
    fn default_initial_audio_channels_bind_input_and_output_to_system_default() {
        let channels = default_initial_audio_channels();
        assert_eq!(channels.len(), 2);
        assert_eq!(channels[0].kind, AudioChannelKind::Speaker);
        assert_eq!(channels[0].name, "Desktop Audio");
        assert_eq!(channels[0].device_id, DEFAULT_AUDIO_DEVICE_ID);
        assert_eq!(channels[1].kind, AudioChannelKind::Mic);
        assert_eq!(channels[1].name, "Mic/Aux");
        assert_eq!(channels[1].device_id, DEFAULT_AUDIO_DEVICE_ID);
        assert_eq!(channels[1].ans_option, 0);
        assert_eq!(channels[1].agc_option, 1);
    }

    #[test]
    fn hotkey_map_defaults_rebind_dedupes_and_roundtrips_json() {
        let mut hk = HotkeyMap::default();
        assert_eq!(
            hk.match_action("F", false, false, false),
            Some(HotkeyAction::FillSource)
        );
        assert_eq!(
            hk.match_action("D", true, false, false),
            Some(HotkeyAction::DuplicateSource)
        );
        assert_eq!(hk.get(HotkeyAction::ToggleStream), None);

        // Rebinding ToggleStream to F9 and ToggleRecord to F (conflicts with FillSource -> unbinds FillSource)
        hk.set(
            HotkeyAction::ToggleStream,
            Some(HotkeyBinding::new("F9", true, false, true)),
        );
        assert_eq!(
            hk.get(HotkeyAction::ToggleStream)
                .map(HotkeyBinding::display_label),
            Some("Ctrl+Shift+F9".to_string())
        );
        hk.set(
            HotkeyAction::ToggleRecord,
            Some(HotkeyBinding::new("F", false, false, false)),
        );
        assert_eq!(hk.get(HotkeyAction::FillSource), None);
        assert_eq!(
            hk.match_action("F", false, false, false),
            Some(HotkeyAction::ToggleRecord)
        );

        let raw = serde_json::to_string(&hk).expect("serialize");
        let parsed: HotkeyMap = serde_json::from_str(&raw).expect("deserialize");
        assert_eq!(parsed, hk);
    }

    #[test]
    fn parse_hardware_catalog_excludes_self_studio_windows_from_games_and_windows() {
        let raw = json!({
            "games": [
                { "hwnd": "1", "titleName": "TikTok LIVE Studio Lite", "executeName": "tiktok-studio-lite.exe" },
                { "hwnd": "2", "titleName": "Render Window", "executeName": "C:\\bin\\tiktok-studio-lite.exe" },
                { "hwnd": "3", "titleName": "Minecraft 1.21.4", "executeName": "javaw.exe" }
            ],
            "windows": [
                { "hwnd": "1", "titleName": "TikTok LIVE Studio Lite", "executeName": "tiktok-studio-lite.exe" },
                { "hwnd": "4", "titleName": "Discord", "executeName": "Discord.exe" }
            ]
        });
        let cat = parse_hardware_catalog(&raw);
        assert_eq!(cat.games.len(), 1);
        assert_eq!(cat.games[0].label, "[javaw.exe] Minecraft 1.21.4");
        assert_eq!(cat.windows.len(), 1);
        assert_eq!(cat.windows[0].label, "[Discord.exe] Discord");
    }

    #[test]
    fn live_feed_ingests_chat_gift_combos_follows_shares_likes_and_bounds_ring_buffer() {
        let mut feed = LiveFeedState::default();
        let batch1 = json!({
            "transport": "ws",
            "viewerCount": 42,
            "totalLikes": 120,
            "events": [
                { "kind": "chat", "msgId": "m1", "userId": "10", "username": "Raka", "text": "halo!" },
                { "kind": "chat", "msgId": "m_self", "userId": "999", "username": "Host", "text": "own echo" },
                { "kind": "gift", "msgId": "g1", "userId": "20", "username": "Nadia", "giftId": "5655", "giftName": "Rose", "count": 3, "diamonds": 3, "isCombo": true, "repeatEnd": false, "groupId": "grp1" },
                { "kind": "follow", "msgId": "f1", "userId": "30", "username": "Dika" },
                { "kind": "share", "msgId": "s1", "userId": "31", "username": "Budi" },
                { "kind": "like", "msgId": "l1", "userId": "32", "username": "Sari", "count": 10, "totalLikes": 130 },
                { "kind": "like", "msgId": "l2", "userId": "32", "username": "Sari", "count": 5, "totalLikes": 135 }
            ]
        });
        assert_eq!(feed.ingest_im_events(&batch1, "999"), 5);
        assert_eq!(feed.viewer_count, 42);
        assert_eq!(feed.total_likes, 135);
        assert_eq!(feed.total_diamonds, 3);
        assert_eq!(feed.follow_count, 1);
        assert_eq!(feed.share_count, 1);

        // Gift combo continuation merges in-place and adds only delta diamonds
        let batch2 = json!({
            "transport": "ws",
            "events": [
                { "kind": "gift", "msgId": "g2", "userId": "20", "username": "Nadia", "giftId": "5655", "giftName": "Rose", "count": 10, "diamonds": 10, "isCombo": true, "repeatEnd": true, "groupId": "grp1" }
            ]
        });
        assert_eq!(feed.ingest_im_events(&batch2, "999"), 0);
        assert_eq!(feed.total_diamonds, 10);
        let gift_item = feed
            .items
            .iter()
            .find(|i| i.kind == LiveFeedKind::Gift)
            .unwrap();
        assert_eq!(gift_item.count, 10);
        assert!(gift_item.repeat_end);

        // Ring buffer caps at MAX_LIVE_FEED_ITEMS
        for idx in 0..(MAX_LIVE_FEED_ITEMS + 25) {
            feed.push_host_chat("Host", "", &format!("msg {idx}"));
        }
        assert_eq!(feed.items.len(), MAX_LIVE_FEED_ITEMS);
        assert_eq!(format_compact_count(950), "950");
        assert_eq!(format_compact_count(2_450), "2.5K");
        assert_eq!(format_compact_count(1_250_000), "1.2M");
    }

    #[test]
    fn runtime_layer_resize_reframes_fit_and_fill_but_preserves_custom_pip() {
        let mut fit_game = test_layer("g1", 0.0, 0.0, 1280.0, 720.0);
        fit_game.kind = LayerKind::Game;
        fit_game.source_width = 854.0;
        fit_game.source_height = 480.0;
        fit_game.fit_to_canvas(1280.0, 720.0);
        // 854/480 = 1.7792 -> height rounds to 719 on 1280x720 (centered at y=1)
        assert_eq!(
            (fit_game.x, fit_game.y, fit_game.width, fit_game.height),
            (0.0, 1.0, 1280.0, 719.0)
        );

        // Minecraft maximizes from 854x480 -> 1920x1009 (windowed maximized)
        let (src_chg, geom_chg) =
            apply_runtime_layer_resize(&mut fit_game, 1920.0, 1009.0, 1280.0, 720.0);
        assert!(src_chg);
        assert!(geom_chg);
        assert_eq!(
            (fit_game.source_width, fit_game.source_height),
            (1920.0, 1009.0)
        );
        assert_eq!(
            (fit_game.x, fit_game.y, fit_game.width, fit_game.height),
            (0.0, 24.0, 1280.0, 673.0)
        );

        // Minecraft enters F11 fullscreen 1920x1080 -> snaps cleanly back to 1280x720
        let (src_chg2, geom_chg2) =
            apply_runtime_layer_resize(&mut fit_game, 1920.0, 1080.0, 1280.0, 720.0);
        assert!(src_chg2);
        assert!(geom_chg2);
        assert_eq!(
            (fit_game.x, fit_game.y, fit_game.width, fit_game.height),
            (0.0, 0.0, 1280.0, 720.0)
        );

        // Fill-mode layer recomputes symmetric crop cleanly
        let mut fill_game = test_layer("g2", 0.0, 0.0, 1280.0, 720.0);
        fill_game.kind = LayerKind::Game;
        fill_game.source_width = 854.0;
        fill_game.source_height = 448.0;
        fill_game.fill_to_canvas(1280.0, 720.0);
        assert!(fill_game.crop_left > 20.0);
        let (f_src, f_geom) =
            apply_runtime_layer_resize(&mut fill_game, 1920.0, 1080.0, 1280.0, 720.0);
        assert!(f_src);
        assert!(f_geom);
        assert_eq!((fill_game.crop_left, fill_game.crop_right), (0.0, 0.0));
        assert_eq!((fill_game.width, fill_game.height), (1280.0, 720.0));

        // Custom PiP box keeps its exact screen placement on source resize
        let mut pip_game = test_layer("g3", 820.0, 430.0, 400.0, 225.0);
        pip_game.kind = LayerKind::Game;
        pip_game.source_width = 854.0;
        pip_game.source_height = 480.0;
        let (p_src, p_geom) =
            apply_runtime_layer_resize(&mut pip_game, 1920.0, 1080.0, 1280.0, 720.0);
        assert!(p_src);
        assert!(!p_geom);
        assert_eq!(
            (pip_game.x, pip_game.y, pip_game.width, pip_game.height),
            (820.0, 430.0, 400.0, 225.0)
        );
    }

    #[test]
    fn stream_sync_monitor_sheds_bitrate_on_mild_delay_and_resyncs_on_severe_backlog_or_drop() {
        let mut mon = StreamSyncMonitor::default();
        // Normal low delay: no action
        assert_eq!(
            mon.evaluate(true, 300, 3500.0, 60.0, 60, ""),
            StreamSyncAction::None
        );
        // Mild delay >= 1500ms: immediately shed ABR offset to drain queue
        assert_eq!(
            mon.evaluate(true, 1800, 2200.0, 60.0, 60, ""),
            StreamSyncAction::SetAbrOffset(-600)
        );
        // Once queue drains < 800ms: restore full ABR target (offset 0)
        assert_eq!(
            mon.evaluate(true, 500, 3400.0, 60.0, 60, ""),
            StreamSyncAction::SetAbrOffset(0)
        );
        // Sustained severe backlog >= 4000ms for 2 consecutive ticks triggers full stream resync
        assert_eq!(
            mon.evaluate(true, 4500, 900.0, 60.0, 60, ""),
            StreamSyncAction::SetAbrOffset(-600)
        );
        assert!(matches!(
            mon.evaluate(true, 4800, 700.0, 60.0, 60, ""),
            StreamSyncAction::ResyncStream { delay_ms: 4800, .. }
        ));
        mon.record_resync_attempt(true);

        // Cooldown prevents thrashing immediately after resync
        assert_eq!(
            mon.evaluate(true, 7500, 500.0, 60.0, 5, ""),
            StreamSyncAction::SetAbrOffset(-600)
        );

        // Transient RTMP disconnect auto-resyncs on same room while under retry cap
        assert!(matches!(
            mon.evaluate(false, 0, 0.0, 0.0, 30, "network timeout"),
            StreamSyncAction::ResyncStream { .. }
        ));
    }

    #[test]
    fn transition_composite_handles_cut_fade_fade_to_color_slide_and_swipe() {
        let stage = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(800.0, 450.0));

        // Cut snaps immediately to incoming scene
        let cut = compute_transition_composite(stage, SceneTransitionKind::Cut, 0, [0; 4], 0.25);
        assert!(cut.from.is_none());
        assert_eq!(cut.to.unwrap().rect, stage);

        // Fade cross-dissolves smoothly at midpoint (0.5 -> alpha 0.5)
        let fade = compute_transition_composite(stage, SceneTransitionKind::Fade, 0, [0; 4], 0.5);
        assert_eq!(fade.from.unwrap().alpha, 1.0);
        assert!((fade.to.unwrap().alpha - 0.5).abs() < 1e-4);

        // FadeToColor dips through chosen RGB color at 0.5
        let col = [24, 120, 240, 255];
        let dip_in =
            compute_transition_composite(stage, SceneTransitionKind::FadeToColor, 0, col, 0.25);
        assert!(dip_in.from.is_some() && dip_in.to.is_none());
        let (rgb1, a1) = dip_in.overlay_color.unwrap();
        assert_eq!(rgb1, [24, 120, 240]);
        assert!((a1 - 0.5).abs() < 1e-4);

        let dip_out =
            compute_transition_composite(stage, SceneTransitionKind::FadeToColor, 0, col, 0.75);
        assert!(dip_out.from.is_none() && dip_out.to.is_some());
        let (rgb2, a2) = dip_out.overlay_color.unwrap();
        assert_eq!(rgb2, [24, 120, 240]);
        assert!((a2 - 0.5).abs() < 1e-4);

        // Slide Left keeps outgoing right edge welded to incoming left edge with zero gap
        let slide = compute_transition_composite(stage, SceneTransitionKind::Slide, 0, [0; 4], 0.5);
        let f_r = slide.from.unwrap().rect;
        let t_r = slide.to.unwrap().rect;
        assert!((f_r.max.x - t_r.min.x).abs() < 1e-3);
        assert!((t_r.min.x - (stage.min.x + 400.0)).abs() < 1e-3);

        // Swipe Right reveals left half with matching UV [0.0..0.5]
        let swipe = compute_transition_composite(stage, SceneTransitionKind::Swipe, 1, [0; 4], 0.5);
        let sw_to = swipe.to.unwrap();
        assert!((sw_to.rect.width() - 400.0).abs() < 1e-3);
        assert!((sw_to.uv.min.x - 0.0).abs() < 1e-4);
        assert!((sw_to.uv.max.x - 0.5).abs() < 1e-4);
    }
}
