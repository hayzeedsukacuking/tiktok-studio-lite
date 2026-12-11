#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod obs_icons;
mod obs_model;
mod obs_widgets;
mod source_render;
mod win_preview;

use crate::obs_icons::{
    ICON_IDLE, ObsIcon, icon_button, icon_label_button, paint_icon, segmented_icon_tab,
};
use crate::obs_model::{
    AudioCandidate, AudioChannelKind, AudioFilterClipboard, AudioMixerLayout, BoostCard,
    CanvasZoomMode, DEFAULT_AUDIO_DEVICE_ID, DragHandle, GameTag, HardwareCatalog, HotkeyAction,
    HotkeyBinding, HotkeyMap, LayerKind, LinkHealth, LiveFeedFilter, LiveFeedKind, LiveFeedState,
    ObsAudioChannel, ObsLayer, ObsProfile, ObsScene, RuntimeCadence, RuntimePowerInput,
    SceneTransitionKind, SnapGuides, SourceCandidate, StreamSyncAction, StreamSyncMonitor,
    SyncedLayerInfo, TransitionComposite, TransitionLayerDraw, UndoHistory, VisualFilterConfig,
    VisualFilterKind, app_target_from_audio_payload, app_target_from_source_payload,
    apply_drag_step, apply_runtime_layer_resize, apply_synced_layer_sizes, boost_use_blocker,
    build_create_room_params, canvas_to_screen_rect, compute_runtime_cadence,
    compute_transition_composite, compute_zoomed_stage_rect, decode_base64_bytes,
    default_initial_audio_channels, display_slot_to_layer_index, duplicate_layer,
    effective_preview_target_size, egui_key_to_token, filter_game_tags, flatten_scene_layers,
    format_boost_duration, format_boost_expiry, format_compact_count, go_live_blocker,
    handle_positions, hit_test_handles, is_live_stream_genuinely_stressed, layer_display_name,
    linear_gain_to_db_label, link_health, match_game_tag, maybe_build_auto_app_audio,
    migrate_audio_defaults, move_item, nudge_layer, parse_boost_cards, parse_game_tags,
    parse_hardware_catalog, parse_json_i64, parse_json_id, parse_synced_layers,
    resolve_audio_channel_device_label,
};
use crate::obs_widgets::{
    AddSourceChoice, AudioMenuAction, OBS_BLUE_ACCENT, OBS_BLUE_SELECTED, audio_dots_menu_items,
    obs_horizontal_fader, obs_vertical_fader, paint_obs_db_meter_horizontal,
    paint_obs_db_meter_vertical, sources_add_popup_menu,
};
use crate::source_render::{TextRenderSpec, render_color_source_png, render_text_gdi_png};
use crate::win_preview::{
    OfficialBrandIcon, OwnedWin32WindowIcons, PreviewImageCache, WinMultimediaTimerGuard,
    attach_parent_console_if_needed, augment_catalog_with_win32_windows, compose_local_obs_preview,
    decode_avatar_bytes_to_color_image, decode_image_bytes_to_color_image,
    disable_current_process_eco_qos, enable_per_monitor_dpi_awareness,
    load_image_file_to_color_image, load_official_tiktok_icon, optimize_media_child_processes,
    preview_frame_fingerprint, set_current_thread_below_normal, trim_process_working_set,
};
use eframe::egui::{
    self, Align, Color32, ColorImage, CornerRadius, FontId, Id, Layout, Margin, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2,
};
use qrcode::QrCode;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use studio_core::algorithm::{
    AutoAdaptDecision, LiveHealthMetrics, StartStreamInput, build_http_dns_request,
    build_start_stream_config, compute_clock_offset_ms, evaluate_auto_adapt, recommend_profile,
};
use studio_core::bridge_client::{
    BridgeClient, ENGINE_NOT_INSTALLED_ERR, is_standalone_runtime_ready, staged_runtime_version,
};
use studio_core::engine_updater::{
    EngineDownloadProgress, EngineReleaseInfo, EngineUpdateCheck, check_latest_tiktok_engine,
    ensure_windows_start_menu_shortcut, install_or_update_engine_from_cdn,
};
use studio_core::runtime_guard::check_no_conflicting_tiktok_studio;
use studio_core::session_import::{copy_original_session_storage, default_original_tiktok_appdata};

// Broadcast Studio Color System
const BG_STAGE: Color32 = Color32::from_rgb(11, 13, 17); // #0B0D11
const BG_CANVAS: Color32 = Color32::from_rgb(7, 8, 11); // #07080B
const BG_CHROME: Color32 = Color32::from_rgb(15, 18, 24); // #0F1218
const BG_DOCK: Color32 = Color32::from_rgb(19, 23, 31); // #13171F
const BG_SURFACE: Color32 = Color32::from_rgb(25, 30, 40); // #191E28
const BG_INPUT: Color32 = Color32::from_rgb(15, 19, 26); // #0F131A
const BG_ROW_HOVER: Color32 = Color32::from_rgb(28, 35, 48); // #1C2330
const BG_ROW_SELECTED: Color32 = Color32::from_rgb(33, 41, 56); // #212938

const BORDER_DOCK: Color32 = Color32::from_rgb(35, 41, 54); // #232936
const BORDER_SUBTLE: Color32 = Color32::from_rgb(29, 35, 46); // #1D232E
const BORDER_CONTROL: Color32 = Color32::from_rgb(44, 53, 70); // #2C3546
const BORDER_SELECTED: Color32 = Color32::from_rgb(62, 76, 100); // #3E4C64

const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 245, 249); // #F1F5F9
const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 163, 184); // #94A3B8
const TEXT_MUTED: Color32 = Color32::from_rgb(100, 116, 139); // #64748B

const ACCENT_CRIMSON: Color32 = Color32::from_rgb(225, 29, 72); // #E11D48
const STATE_EMERALD: Color32 = Color32::from_rgb(16, 185, 129); // #10B981
const STATE_AMBER: Color32 = Color32::from_rgb(245, 158, 11); // #F59E0B
const STATE_RED: Color32 = Color32::from_rgb(239, 68, 68); // #EF4444

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Stream,
    Output,
    Video,
    Audio,
    AutoAdapt,
    Hotkeys,
}

const UNDO_STEPS: usize = 50;
const DOCK_BUTTON_H: f32 = 26.0;

const TRANSFORM_BAR_BUTTONS: [(&str, &str); 7] = [
    ("Fit", "Fit to canvas"),
    ("Fill", "Fill canvas (F)"),
    ("Stretch", "Stretch to canvas"),
    ("Center", "Center on canvas"),
    ("Flip H", "Flip horizontal"),
    ("Flip V", "Flip vertical"),
    ("Reset", "Reset transform"),
];
const TRANSFORM_BAR_ACTIONS: [LayerAction; 7] = [
    LayerAction::Fit,
    LayerAction::Fill,
    LayerAction::Stretch,
    LayerAction::Center,
    LayerAction::FlipH,
    LayerAction::FlipV,
    LayerAction::Reset,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LayerAction {
    Properties,
    Filters,
    CopyFilters,
    PasteFilters,
    Fit,
    Fill,
    Stretch,
    Center,
    FlipH,
    FlipV,
    Reset,
    Duplicate,
    ToggleVisible,
    ToggleLock,
    MoveUp,
    MoveDown,
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ConfirmAction {
    EndLive,
    RemoveScene(usize),
    ConsumeBoostCard { card_id: String, task_id: String },
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shortcut {
    Remove,
    Nudge { dx: i32, dy: i32, fast: bool },
    Duplicate,
    Undo,
    Redo,
    RenameScene,
    SwitchScene(usize),
    Fill,
    ToggleVisible,
    ToggleLock,
    Escape,
}

#[cfg(test)]
fn map_shortcut(key: egui::Key, mods: egui::Modifiers) -> Option<Shortcut> {
    use egui::Key;
    let ctrl = mods.command || mods.ctrl;
    if mods.alt {
        return None;
    }
    if ctrl {
        return match key {
            Key::Z if mods.shift => Some(Shortcut::Redo),
            Key::Z => Some(Shortcut::Undo),
            Key::Y => Some(Shortcut::Redo),
            Key::D if !mods.shift => Some(Shortcut::Duplicate),
            _ => None,
        };
    }
    let fast = mods.shift;
    match key {
        Key::Delete => Some(Shortcut::Remove),
        Key::ArrowLeft => Some(Shortcut::Nudge {
            dx: -1,
            dy: 0,
            fast,
        }),
        Key::ArrowRight => Some(Shortcut::Nudge { dx: 1, dy: 0, fast }),
        Key::ArrowUp => Some(Shortcut::Nudge {
            dx: 0,
            dy: -1,
            fast,
        }),
        Key::ArrowDown => Some(Shortcut::Nudge { dx: 0, dy: 1, fast }),
        Key::Escape => Some(Shortcut::Escape),
        _ if mods.shift => None,
        Key::F2 => Some(Shortcut::RenameScene),
        Key::F => Some(Shortcut::Fill),
        Key::H => Some(Shortcut::ToggleVisible),
        Key::L => Some(Shortcut::ToggleLock),
        Key::Num1 => Some(Shortcut::SwitchScene(0)),
        Key::Num2 => Some(Shortcut::SwitchScene(1)),
        Key::Num3 => Some(Shortcut::SwitchScene(2)),
        Key::Num4 => Some(Shortcut::SwitchScene(3)),
        Key::Num5 => Some(Shortcut::SwitchScene(4)),
        Key::Num6 => Some(Shortcut::SwitchScene(5)),
        Key::Num7 => Some(Shortcut::SwitchScene(6)),
        Key::Num8 => Some(Shortcut::SwitchScene(7)),
        Key::Num9 => Some(Shortcut::SwitchScene(8)),
        _ => None,
    }
}

#[derive(Debug, Clone)]
struct SceneSnapshot {
    scenes: Vec<ObsScene>,
    active_scene_idx: usize,
}

enum WorkerMsg {
    BridgeReady {
        client: Arc<BridgeClient>,
        ping: Value,
        auth: Option<Value>,
    },
    AuthUpdated(Value),
    QrReady {
        qr_url: String,
        qr_png_base64: String,
        token: String,
        client_secret: String,
    },
    QrPollState {
        status: String,
        auth: Option<Value>,
    },
    HardwareLoaded(Box<HardwareCatalog>),
    GameTagsLoaded(Vec<GameTag>),
    BoostCardsLoaded(Vec<BoostCard>),
    BoostCardConsumed {
        task_id: String,
        end_time: i64,
    },
    BoostedUsersUpdated(i64),
    PreviewFrameReady {
        scene_gen: u64,
        image: ColorImage,
    },
    ProgramPreviewFrameReady {
        scene_gen: u64,
        image: ColorImage,
    },
    AudioPeaksUpdated(HashMap<String, [f32; 2]>),
    ImageFilePicked {
        for_edit_layer_id: Option<String>,
        path: String,
    },
    MediaFilePicked {
        for_edit_layer_id: Option<String>,
        path: String,
    },
    SlideshowImagesPicked {
        layer_id: String,
        paths: Vec<String>,
    },
    LutFilePicked {
        layer_id: String,
        filter_id: String,
        path: String,
    },
    RecordFolderPicked(String),
    RecordingStarted {
        stream_id: String,
        output_path: String,
    },
    RecordingStopped(String),
    SceneSynced(Vec<SyncedLayerInfo>),
    LiveStarted {
        room_id: String,
        stream_id: String,
    },
    LiveStopped,
    LiveDropped(String),
    ChatSent {
        content: String,
        ok: bool,
        error: Option<String>,
    },
    AvatarLoaded {
        url: String,
        image: Option<ColorImage>,
    },
    StreamSyncState(Option<String>),
    TelemetryTick {
        send_bitrate_kbps: f64,
        enc_fps: f64,
        total_drops: i64,
        delay_ms: i64,
        cpu_percent: f64,
        gpu_percent: f64,
        adapt: Option<AutoAdaptDecision>,
    },
    EngineNotInstalled,
    EngineUpdateChecked {
        result: Result<EngineUpdateCheck, String>,
        auto_install: bool,
    },
    EngineDownloadProgress(EngineDownloadProgress),
    EngineInstallFinished(Result<String, String>),
    Error(String),
}

fn resolve_project_root() -> PathBuf {
    if let Ok(env_root) = std::env::var("TTL_PROJECT_ROOT") {
        let p = PathBuf::from(env_root);
        if p.join("bridge").exists() {
            return p;
        }
    }
    if let Ok(cwd) = std::env::current_dir()
        && cwd.join("bridge").exists()
    {
        return cwd;
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent();
        while let Some(dir) = cur {
            if dir.join("bridge").exists() {
                return dir.to_path_buf();
            }
            cur = dir.parent();
        }
    }
    PathBuf::from(".")
}

fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn next_unique_id(prefix: &str) -> String {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{}_{}", now_unix_ms(), n)
}

fn userdata_dir(project_root: &Path) -> PathBuf {
    std::env::var("TTL_USERDATA_DIR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map_or_else(|| project_root.join(".userdata"), PathBuf::from)
}

fn profile_file_path(project_root: &Path) -> PathBuf {
    userdata_dir(project_root).join("obs_studio_profile.json")
}

const APP_WINDOW_TITLE: &str = "TikTok LIVE Studio Lite";

fn load_saved_profile(project_root: &Path) -> (ObsProfile, bool) {
    let path = profile_file_path(project_root);
    if !path.exists() {
        let fresh = ObsProfile {
            audio_channels: default_initial_audio_channels(),
            audio_default_migrated: true,
            ..ObsProfile::default()
        };
        return (fresh, false);
    }
    if let Ok(raw) = std::fs::read_to_string(path)
        && let Ok(mut prof) = serde_json::from_str::<ObsProfile>(raw.trim_start_matches('\u{feff}'))
    {
        if prof.scenes.is_empty() {
            prof.scenes.push(ObsScene {
                id: "scene_1".into(),
                name: "Scene 1".into(),
                layers: Vec::new(),
            });
        }
        if prof.active_scene_idx >= prof.scenes.len() {
            prof.active_scene_idx = 0;
        }
        return (prof, true);
    }
    (ObsProfile::default(), false)
}

fn save_profile_to_disk(project_root: &Path, profile: &ObsProfile) {
    let dir = userdata_dir(project_root);
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(txt) = serde_json::to_string_pretty(profile) {
        let _ = std::fs::write(profile_file_path(project_root), txt);
    }
}

fn format_account_handle(nickname: &str, uid: &str) -> String {
    let clean_nick = nickname.trim().trim_start_matches('@');
    if !clean_nick.is_empty() {
        format!("@{clean_nick}")
    } else {
        let clean_uid = uid.trim().trim_start_matches('@');
        if !clean_uid.is_empty() {
            format!("@{clean_uid}")
        } else {
            "Account".to_string()
        }
    }
}

fn run_headless_self_check(project_root: &Path) -> Result<(), String> {
    let client = BridgeClient::spawn_official_headless(project_root)?;
    let ping = client.call("bridge.ping", json!({}), Duration::from_secs(10))?;
    if !ping["pong"].as_bool().unwrap_or(false) {
        return Err("bridge.ping did not return pong=true".into());
    }
    if !ping["ttnetReady"].as_bool().unwrap_or(false) {
        return Err("Network transport failed to initialize in bridge".into());
    }
    if !ping["metaSecReady"].as_bool().unwrap_or(false) {
        return Err("Request signing failed to initialize in bridge".into());
    }

    let auth = client.call("auth.getStatus", json!({}), Duration::from_secs(12))?;
    let qr_check = match client.call("auth.getQrCode", json!({}), Duration::from_secs(15)) {
        Ok(qr) => {
            let tok = qr["data"]["token"].as_str().unwrap_or("");
            let sec = qr["data"]["clientSecret"].as_str().unwrap_or("");
            let url = qr["data"]["qrcode_index_url"].as_str().unwrap_or("");
            let poll = if !tok.is_empty() {
                client
                    .call(
                        "auth.checkQrConnect",
                        json!({ "token": tok, "clientSecret": sec }),
                        Duration::from_secs(12),
                    )
                    .unwrap_or_else(|e| json!({ "error": e }))
            } else {
                json!({})
            };
            json!({
                "hasToken": !tok.is_empty(),
                "hasClientSecret": !sec.is_empty(),
                "hasCleanUrl": url.starts_with("http"),
                "pollStatus": poll["data"]["status"],
                "pollDomain": poll["data"]["domain"],
            })
        }
        Err(e) => json!({ "error": e }),
    };

    let sources = client.call("mediasdk.listSources", json!({}), Duration::from_secs(40))?;
    let catalog = parse_hardware_catalog(&sources);

    let encoders_check = match client.call(
        "mediasdk.selfCheckEncoders",
        json!({}),
        Duration::from_secs(20),
    ) {
        Ok(enc) => enc,
        Err(err) => json!({ "supported": false, "error": err }),
    };

    let sample_layers = if let Some(m) = catalog.monitors.first() {
        vec![json!({
            "id": "selfcheck_mon",
            "kind": "monitor",
            "sourceKey": m.key,
            "payload": m.payload,
            "x": 0.0,
            "y": 0.0,
            "width": 1920.0,
            "height": 1080.0,
            "sourceWidth": m.source_width,
            "sourceHeight": m.source_height,
            "visible": true,
            "showCursor": true,
        })]
    } else {
        vec![]
    };
    let has_sample_layers = !sample_layers.is_empty();
    let obs_sync = client.call(
        "mediasdk.syncObsScene",
        json!({
            "width": 1920,
            "height": 1080,
            "fps": 60,
            "previewEnabled": has_sample_layers,
            "layers": sample_layers,
            "audioChannels": [],
        }),
        Duration::from_secs(20),
    )?;

    let canvas_pixels_check = if has_sample_layers {
        match client.call(
            "mediasdk.verifyCanvasPixels",
            json!({}),
            Duration::from_secs(15),
        ) {
            Ok(val) => val,
            Err(err) => {
                if err.contains("Unknown") || err.contains("Unsupported") {
                    json!({ "supported": false, "error": err })
                } else {
                    json!({ "ok": false, "error": err })
                }
            }
        }
    } else {
        json!({ "skipped": true, "reason": "no monitor sources enumerated" })
    };

    if has_sample_layers && canvas_pixels_check["ok"].as_bool() == Some(false) {
        client.shutdown();
        return Err(format!(
            "Canvas pixel verification failed: {canvas_pixels_check}"
        ));
    }

    let prof = recommend_profile(8_500_000.0, false)?;
    let stream_cfg = build_start_stream_config(&StartStreamInput {
        stream_id: "selfcheck_stream".into(),
        room_id: "selfcheck_room".into(),
        uid: "selfcheck_uid".into(),
        now_ms: now_unix_ms(),
        primary_push_url: "rtmpq://push-quic.tiktokcdn.com/live/selfcheck".into(),
        fallback_rtmp_url: "rtmp://push-rtmp.tiktokcdn.com/live/selfcheck".into(),
        rtmp_push_url_params: r#"{"quic":{"enable_bbr":1}}"#.into(),
        bitrate_kbps: prof.bitrate_kbps,
        audio_bitrate_kbps: 160,
        audio_codec_name: "FDK_AAC".into(),
        width: prof.width,
        height: prof.height,
        is_game_topic: true,
        net_mode: 0,
        cdn_ips: "203.0.113.1".into(),
    })?;
    let adapt = evaluate_auto_adapt(&LiveHealthMetrics {
        cpu_usage: 0.45,
        memory_usage: 0.50,
        gpu3d_usage: 0.40,
        render_no_stutter_ratio: 1.0,
        encode_no_stutter_ratio: 1.0,
        push_no_stutter_ratio: 1.0,
        current_width: prof.width,
        current_height: prof.height,
        current_fps: prof.fps,
        current_bitrate_kbps: prof.bitrate_kbps,
        is_portrait: false,
    })?;

    let ping_after = client.call("bridge.ping", json!({}), Duration::from_secs(5))?;
    client.shutdown();
    if !ping_after["mediaSdkReady"].as_bool().unwrap_or(false) {
        return Err("Media engine did not stay active after device enumeration".into());
    }

    let report = json!({
        "selfCheck": "PASS",
        "bridgePing": ping_after,
        "authStatus": auth,
        "multiRegionQrCheck": qr_check,
        "obsSceneSync": obs_sync,
        "canvasPixelsCheck": canvas_pixels_check,
        "encodersCheck": encoders_check,
        "enumeratedSources": {
            "monitors": catalog.monitors.len(),
            "windows": catalog.windows.len(),
            "games": catalog.games.len(),
            "cameras": catalog.cameras.len(),
            "microphones": catalog.mics.len(),
            "speakers": catalog.speakers.len(),
            "videoEncoders": catalog.encoders.len(),
        },
        "verifiedAlgorithms": {
            "recommendedProfile": prof,
            "primaryStreamType": stream_cfg["streamInfo"]["type"],
            "audioCodecName": stream_cfg["audioCodec"]["codecName"],
            "autoAdaptAction": adapt.action,
        }
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".into())
    );
    Ok(())
}

struct ActiveCanvasDrag {
    layer_id: String,
    handle: DragHandle,
    last_bridge_push: Instant,
    raw_layer: ObsLayer,
}

#[derive(Debug, Clone, Default)]
struct ActiveBoostHandle {
    task_id: String,
    end_time: i64,
}

fn optimize_bridge_response_pids(resp: &Value) {
    let mut pids = Vec::with_capacity(2);
    for key in ["pid", "bridgePid", "mediaServerPid"] {
        if let Some(p) = resp[key].as_u64()
            && p > 0
            && p <= u32::MAX as u64
            && !pids.contains(&(p as u32))
        {
            pids.push(p as u32);
        }
    }
    if !pids.is_empty() {
        let _ = optimize_media_child_processes(&pids);
    }
}

struct PreviewJob {
    preview_gen: u64,
    program_gen: u64,
    canvas_w: i32,
    canvas_h: i32,
    target_phys_size: Option<(u32, u32)>,
    studio_mode: bool,
    layers: Vec<ObsLayer>,
    prog_layers: Option<Vec<ObsLayer>>,
    has_camera_or_media: bool,
    has_mediasdk_capture_layer: bool,
    allow_mediasdk_snapshot: bool,
    fast_scale: bool,
    client_opt: Option<Arc<BridgeClient>>,
}

struct ActiveTransitionAnim {
    kind: SceneTransitionKind,
    duration_ms: u32,
    direction: i32,
    color: [u8; 4],
    target_program: bool,
    from_texture: Option<TextureHandle>,
    created_at: Instant,
    started_at: Option<Instant>,
}

fn paint_stage_with_transition(
    painter: &egui::Painter,
    stage_rect: Rect,
    from_tex: Option<&TextureHandle>,
    to_tex: Option<&TextureHandle>,
    composite: TransitionComposite,
) {
    let tr_painter = painter.with_clip_rect(stage_rect);
    let draw_surface = |draw: TransitionLayerDraw, tex: Option<&TextureHandle>| {
        let a = (draw.alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        if a == 0 {
            return;
        }
        if let Some(t) = tex {
            tr_painter.image(
                t.id(),
                draw.rect,
                draw.uv,
                Color32::from_rgba_unmultiplied(255, 255, 255, a),
            );
        } else {
            tr_painter.rect_filled(
                draw.rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(BG_CANVAS.r(), BG_CANVAS.g(), BG_CANVAS.b(), a),
            );
        }
    };

    if let Some(from_draw) = composite.from {
        draw_surface(from_draw, from_tex);
    }
    if let Some(to_draw) = composite.to {
        draw_surface(to_draw, to_tex);
    }
    if let Some(([r, g, b], alpha)) = composite.overlay_color {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        if a > 0 {
            tr_painter.rect_filled(
                stage_rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(r, g, b, a),
            );
        }
    }
}

fn spawn_preview_worker(
    cache: Arc<std::sync::Mutex<PreviewImageCache>>,
    inflight: Arc<AtomicBool>,
    tx: mpsc::Sender<WorkerMsg>,
    egui_ctx: egui::Context,
) -> mpsc::SyncSender<PreviewJob> {
    let (job_tx, job_rx) = mpsc::sync_channel::<PreviewJob>(1);
    let _ = thread::Builder::new()
        .name("ttl-preview-worker".into())
        .spawn(move || {
            set_current_thread_below_normal();
            let mut last_mediasdk_snap = Instant::now() - Duration::from_secs(10);
            let mut last_preview_sig: Option<(u64, usize, usize, u64)> = None;
            let mut last_program_sig: Option<(u64, usize, usize, u64)> = None;
            while let Ok(job) = job_rx.recv() {
                let (req_w, req_h) = job
                    .target_phys_size
                    .map(|(w, h)| (w.clamp(160, 1920), h.clamp(90, 1920)))
                    .unwrap_or((1280, 720));

                let mut frame_img = None;
                let local_res =
                    if job.has_camera_or_media && !job.studio_mode && job.client_opt.is_some() {
                        None
                    } else if let Ok(mut guard) = cache.lock() {
                        compose_local_obs_preview(
                            job.canvas_w,
                            job.canvas_h,
                            &job.layers,
                            &mut guard,
                            job.target_phys_size,
                            job.fast_scale,
                        )
                    } else {
                        None
                    };

                // MediaSDK GPU-to-disk snapshot is only a fallback for camera/media or occluded
                // windows where local GDI capture failed, and is skipped during unfocused live gaming.
                let snap_cooldown_ms = if job.has_camera_or_media { 150 } else { 300 };
                let snap_cooldown_ok = job.allow_mediasdk_snapshot
                    && last_mediasdk_snap.elapsed() >= Duration::from_millis(snap_cooldown_ms);
                let should_query_mediasdk = snap_cooldown_ok
                    && !job.studio_mode
                    && job.has_mediasdk_capture_layer
                    && (job.has_camera_or_media
                        || local_res
                            .as_ref()
                            .is_none_or(|res| res.needs_mediasdk_fallback));

                if should_query_mediasdk && let Some(client) = &job.client_opt {
                    last_mediasdk_snap = Instant::now();
                    if let Ok(snap) = client.call(
                        "mediasdk.capturePreviewFrame",
                        json!({ "maxWidth": req_w, "maxHeight": req_h, "jpegQuality": 78 }),
                        Duration::from_millis(2400),
                    ) && snap["ok"].as_bool().unwrap_or(false)
                        && let Some(p) = snap["path"].as_str()
                    {
                        frame_img =
                            load_image_file_to_color_image(Path::new(p), job.target_phys_size);
                    }
                }

                if frame_img.is_none()
                    && let Some(res) = local_res
                    && (!res.needs_mediasdk_fallback
                        || !job.has_mediasdk_capture_layer
                        || job.studio_mode)
                {
                    frame_img = Some(res.image);
                }

                let mut sent_any = false;
                if let Some(p_layers) = job.prog_layers {
                    let mut prog_img = None;
                    if job.allow_mediasdk_snapshot
                        && last_mediasdk_snap.elapsed() >= Duration::from_millis(300)
                        && let Some(client) = &job.client_opt
                    {
                        last_mediasdk_snap = Instant::now();
                        if let Ok(snap) = client.call(
                            "mediasdk.capturePreviewFrame",
                            json!({ "maxWidth": req_w, "maxHeight": req_h, "jpegQuality": 78 }),
                            Duration::from_millis(1800),
                        ) && snap["ok"].as_bool().unwrap_or(false)
                            && let Some(p) = snap["path"].as_str()
                        {
                            prog_img =
                                load_image_file_to_color_image(Path::new(p), job.target_phys_size);
                        }
                    }
                    if prog_img.is_none()
                        && let Ok(mut guard) = cache.lock()
                        && let Some(res) = compose_local_obs_preview(
                            job.canvas_w,
                            job.canvas_h,
                            &p_layers,
                            &mut guard,
                            job.target_phys_size,
                            job.fast_scale,
                        )
                    {
                        prog_img = Some(res.image);
                    }
                    if let Some(img) = prog_img {
                        let sig = (
                            job.program_gen,
                            img.size[0],
                            img.size[1],
                            preview_frame_fingerprint(&img),
                        );
                        if last_program_sig != Some(sig) {
                            last_program_sig = Some(sig);
                            let _ = tx.send(WorkerMsg::ProgramPreviewFrameReady {
                                scene_gen: job.program_gen,
                                image: img,
                            });
                            sent_any = true;
                        }
                    }
                }

                if let Some(img) = frame_img {
                    let sig = (
                        job.preview_gen,
                        img.size[0],
                        img.size[1],
                        preview_frame_fingerprint(&img),
                    );
                    if last_preview_sig != Some(sig) {
                        last_preview_sig = Some(sig);
                        let _ = tx.send(WorkerMsg::PreviewFrameReady {
                            scene_gen: job.preview_gen,
                            image: img,
                        });
                        sent_any = true;
                    }
                }
                inflight.store(false, Ordering::SeqCst);
                if sent_any {
                    egui_ctx.request_repaint();
                }
            }
        });
    job_tx
}

fn spawn_audio_peaks_worker(
    inflight: Arc<AtomicBool>,
    tx: mpsc::Sender<WorkerMsg>,
) -> mpsc::SyncSender<Arc<BridgeClient>> {
    let (req_tx, req_rx) = mpsc::sync_channel::<Arc<BridgeClient>>(1);
    let _ = thread::Builder::new()
        .name("ttl-peaks-worker".into())
        .spawn(move || {
            let mut prev_nonzero = false;
            while let Ok(client) = req_rx.recv() {
                if let Ok(res) = client.call(
                    "mediasdk.getAudioPeaks",
                    json!({}),
                    Duration::from_millis(900),
                ) && let Some(obj) = res.get("peaks").and_then(Value::as_object)
                {
                    let mut map = HashMap::with_capacity(obj.len());
                    let mut any_nonzero = false;
                    for (k, v) in obj {
                        let l = v
                            .get(0)
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0)
                            .clamp(0.0, 1.0) as f32;
                        let r = v
                            .get(1)
                            .and_then(Value::as_f64)
                            .unwrap_or(l as f64)
                            .clamp(0.0, 1.0) as f32;
                        if l > 0.0005 || r > 0.0005 {
                            any_nonzero = true;
                        }
                        map.insert(k.clone(), [l, r]);
                    }
                    if any_nonzero || prev_nonzero {
                        let _ = tx.send(WorkerMsg::AudioPeaksUpdated(map));
                    }
                    prev_nonzero = any_nonzero;
                }
                inflight.store(false, Ordering::SeqCst);
            }
        });
    req_tx
}

fn spawn_avatar_worker(
    tx: mpsc::Sender<WorkerMsg>,
    egui_ctx: egui::Context,
) -> mpsc::SyncSender<(Arc<BridgeClient>, String, Vec<String>)> {
    let (req_tx, req_rx) = mpsc::sync_channel::<(Arc<BridgeClient>, String, Vec<String>)>(96);
    let _ = thread::Builder::new()
        .name("ttl-avatar-worker".into())
        .spawn(move || {
            set_current_thread_below_normal();
            while let Ok((client, url, fallback_urls)) = req_rx.recv() {
                let image = client
                    .call(
                        "im.fetchAvatar",
                        json!({ "url": url, "fallbackUrls": fallback_urls }),
                        Duration::from_millis(9000),
                    )
                    .ok()
                    .filter(|res| res["ok"].as_bool().unwrap_or(false))
                    .and_then(|res| res["pngBase64"].as_str().map(str::to_string))
                    .and_then(|b64| decode_base64_bytes(&b64))
                    .and_then(|bytes| decode_avatar_bytes_to_color_image(&bytes));
                let _ = tx.send(WorkerMsg::AvatarLoaded { url, image });
                egui_ctx.request_repaint();
            }
        });
    req_tx
}

struct StudioLiteApp {
    project_root: PathBuf,
    tx: mpsc::Sender<WorkerMsg>,
    rx: mpsc::Receiver<WorkerMsg>,
    bridge: Option<Arc<BridgeClient>>,

    // Window & Taskbar Icon (loaded at runtime from local TikTok LIVE Studio installation)
    win32_window_icons: Option<OwnedWin32WindowIcons>,
    win32_icons_applied: bool,

    // Runtime & Account state
    busy_label: Option<String>,
    error_banner: Option<String>,
    ttnet_ready: bool,
    metasec_ready: bool,
    mediasdk_ready: bool,
    logged_in: bool,
    uid: String,
    nickname: String,
    host_avatar_url: String,

    // Account Modal
    show_account_modal: bool,
    qr_texture: Option<TextureHandle>,
    qr_token: Option<String>,
    qr_client_secret: String,
    qr_scan_status: String,
    qr_poll_inflight: Arc<AtomicBool>,
    last_qr_poll: Instant,

    // Scenes, Sources, Audio Mixer, Output Profile
    profile: ObsProfile,
    catalog: HardwareCatalog,
    selected_layer_id: Option<String>,
    active_drag: Option<ActiveCanvasDrag>,
    show_canvas_grid: bool,

    // Live Preview & VU Meter Workers (2 persistent reusable threads, zero per-tick OS thread churn)
    preview_texture: Option<TextureHandle>,
    program_preview_texture: Option<TextureHandle>,
    preview_scene_gen: u64,
    program_scene_gen: u64,
    preview_tex_slot: u8,
    program_tex_slot: u8,
    preview_inflight: Arc<AtomicBool>,
    preview_worker_tx: mpsc::SyncSender<PreviewJob>,
    last_preview_tick: Instant,
    last_stage_phys_size: Option<(u32, u32)>,
    local_image_cache: Arc<std::sync::Mutex<PreviewImageCache>>,
    preview_buffers_trimmed: bool,
    preview_paused_by_eco: bool,
    audio_peaks: HashMap<String, [f32; 2]>,
    peaks_inflight: Arc<AtomicBool>,
    peaks_worker_tx: mpsc::SyncSender<Arc<BridgeClient>>,
    last_peaks_tick: Instant,
    sync_inflight: Arc<AtomicBool>,
    scene_synced_once: bool,
    preview_frames_after_sync: u32,
    scene_dirty: bool,
    last_scene_sync: Instant,
    last_slideshow_tick: Instant,
    auto_screenshot_path: Option<PathBuf>,
    auto_screenshot_requested: bool,
    startup_instant: Instant,

    // OBS Studio Mode, Canvas Zoom, & Transitions
    studio_mode: bool,
    program_scene_idx: usize,
    active_transition: Option<ActiveTransitionAnim>,
    canvas_zoom: CanvasZoomMode,
    canvas_pan: Vec2,
    last_canvas_scale: f32,

    // Local Recording (MediaSDK STREAM_RECORD_FFMPEG)
    is_recording: bool,
    record_started_at: Option<Instant>,
    record_output_path: String,
    active_record_stream_id: String,

    // Modals & Clipboards
    show_manage_broadcast_modal: bool,
    show_advanced_audio_modal: bool,
    show_add_source_modal: bool,
    add_source_kind: LayerKind,
    add_source_idx: usize,
    add_source_name: String,
    add_source_image_path: String,
    add_source_media_path: String,
    add_source_color: [u8; 4],
    add_source_text: String,
    add_source_nested_scene_idx: usize,

    edit_source_layer_id: Option<String>,
    edit_source_filters_layer_id: Option<String>,
    selected_visual_filter_id: Option<String>,
    visual_filter_clipboard: Vec<VisualFilterConfig>,
    show_add_audio_modal: bool,
    add_audio_kind: AudioChannelKind,
    add_audio_kind_locked: bool,
    add_audio_idx: usize,
    add_audio_name: String,
    edit_audio_channel_id: Option<String>,
    edit_audio_filters_channel_id: Option<String>,
    audio_filter_clipboard: Option<AudioFilterClipboard>,
    audio_rename_id: Option<String>,
    audio_rename_buf: String,
    audio_rename_needs_focus: bool,

    scene_rename_idx: Option<usize>,
    scene_rename_buf: String,
    scene_rename_needs_focus: bool,

    show_settings_modal: bool,
    settings_tab: SettingsTab,
    capturing_hotkey: Option<HotkeyAction>,
    pending_confirm: Option<ConfirmAction>,
    pending_auto_frame_layers: HashSet<String>,

    // Boost Cards
    show_boost_cards_modal: bool,
    boost_cards: Vec<BoostCard>,
    boost_cards_inflight: Arc<AtomicBool>,
    boost_cards_fetched_session: bool,
    boost_consume_inflight: Arc<AtomicBool>,
    active_boost_task_id: Option<String>,
    active_boost_end_time: i64,
    active_boost_shared: Arc<std::sync::Mutex<Option<ActiveBoostHandle>>>,
    boosted_users: i64,

    // Game Category Picker
    game_tags_inflight: Arc<AtomicBool>,
    game_tags_fetched_session: bool,
    game_tag_search: String,
    pending_game_tag_match: Option<(String, String)>,

    // Undo / redo of scene, source and transform edits
    history: UndoHistory<SceneSnapshot>,
    history_baseline: SceneSnapshot,
    history_hold_until: Instant,
    snap_guides: SnapGuides,
    source_row_drag: Option<String>,

    // Live Broadcast Telemetry
    is_live: bool,
    live_stop_flag: Option<Arc<AtomicBool>>,
    active_room_id: String,
    active_stream_id: String,
    live_started_at: Option<Instant>,
    telemetry_bitrate_kbps: f64,
    telemetry_fps: f64,
    telemetry_drops: i64,
    telemetry_delay_ms: i64,
    telemetry_cpu_pct: f64,
    telemetry_gpu_pct: f64,
    stream_sync_status: Option<String>,
    health_ticks: u32,
    health_prev_drops: Option<i64>,
    health_drop_delta: i64,

    // Live Feed (Comments, Follows, Gifts, Shares, Likes, Joins, Subscribes)
    live_feed: LiveFeedState,
    live_feed_settings_open: bool,
    live_chat_draft: String,
    live_chat_sending: bool,
    avatar_worker_tx: mpsc::SyncSender<(Arc<BridgeClient>, String, Vec<String>)>,
    avatar_textures: HashMap<String, TextureHandle>,
    avatar_pending: HashSet<String>,
    avatar_failed: HashMap<String, (Instant, u8)>,
    // Standalone Engine Status & Direct TikTok CDN Updater
    engine_version: Option<String>,
    engine_standalone: bool,
    engine_bootstrap_open: bool,
    engine_check_inflight: bool,
    engine_update_info: Option<EngineUpdateCheck>,
    engine_status_text: String,
    engine_download_inflight: bool,
    engine_auto_bootstrap_attempted: bool,
    engine_download_cancel: Arc<AtomicBool>,
    engine_download_progress: Option<EngineDownloadProgress>,
    _win_timer_guard: WinMultimediaTimerGuard,
}

impl StudioLiteApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        project_root: PathBuf,
        brand_icon: Option<OfficialBrandIcon>,
        auto_screenshot_path: Option<PathBuf>,
        auto_open_modal: Option<String>,
    ) -> Self {
        configure_studio_theme(&cc.egui_ctx);
        let win32_window_icons = brand_icon
            .as_ref()
            .and_then(|icon| OwnedWin32WindowIcons::load_from_ico(&icon.ico_path));
        let win32_icons_applied = win32_window_icons
            .as_ref()
            .is_some_and(|icons| icons.apply_to_window_titled(APP_WINDOW_TITLE));
        let (tx, rx) = mpsc::channel();
        let (mut profile, loaded_from_disk) = load_saved_profile(&project_root);
        if loaded_from_disk && migrate_audio_defaults(&mut profile) {
            save_profile_to_disk(&project_root, &profile);
        }

        let cached_nick = profile.last_nickname.trim().to_string();
        let cached_uid = profile.last_uid.trim().to_string();
        let cached_logged_in = !cached_nick.is_empty() || !cached_uid.is_empty();
        let history_baseline = SceneSnapshot {
            scenes: profile.scenes.clone(),
            active_scene_idx: profile.active_scene_idx,
        };

        let initial_program_scene_idx = profile.active_scene_idx;
        let preview_inflight = Arc::new(AtomicBool::new(false));
        let peaks_inflight = Arc::new(AtomicBool::new(false));
        let local_image_cache = Arc::new(std::sync::Mutex::new(PreviewImageCache::default()));

        let preview_worker_tx = spawn_preview_worker(
            Arc::clone(&local_image_cache),
            Arc::clone(&preview_inflight),
            tx.clone(),
            cc.egui_ctx.clone(),
        );
        let peaks_worker_tx = spawn_audio_peaks_worker(Arc::clone(&peaks_inflight), tx.clone());
        let avatar_worker_tx = spawn_avatar_worker(tx.clone(), cc.egui_ctx.clone());
        let auto_open_boost = auto_open_modal
            .as_deref()
            .is_some_and(|m| m.eq_ignore_ascii_case("boost"));
        let auto_open_add_source = auto_open_modal
            .as_deref()
            .is_some_and(|m| m.eq_ignore_ascii_case("add_source"));
        let auto_open_add_audio_locked = auto_open_modal
            .as_deref()
            .is_some_and(|m| m.eq_ignore_ascii_case("add_audio_locked"));
        let auto_open_add_audio = auto_open_add_audio_locked
            || auto_open_modal
                .as_deref()
                .is_some_and(|m| m.eq_ignore_ascii_case("add_audio"));
        let auto_open_broadcast = auto_open_modal
            .as_deref()
            .is_some_and(|m| m.eq_ignore_ascii_case("manage_broadcast"));
        let auto_open_hotkeys = auto_open_modal
            .as_deref()
            .is_some_and(|m| m.eq_ignore_ascii_case("hotkeys"));
        let auto_open_live_feed_gear = auto_open_modal
            .as_deref()
            .is_some_and(|m| m.eq_ignore_ascii_case("live_feed_gear"));
        let auto_demo_live_feed = auto_open_live_feed_gear
            || auto_open_modal
                .as_deref()
                .is_some_and(|m| m.eq_ignore_ascii_case("live_feed_demo"));
        let mut initial_live_feed = LiveFeedState::default();
        if auto_demo_live_feed {
            initial_live_feed.populate_demo_preview();
        }
        let win_timer_guard = WinMultimediaTimerGuard::acquire_1ms();
        let _ = disable_current_process_eco_qos();

        let app = Self {
            project_root: project_root.clone(),
            tx: tx.clone(),
            rx,
            bridge: None,
            win32_window_icons,
            win32_icons_applied,
            busy_label: Some("Starting...".into()),
            error_banner: None,
            ttnet_ready: false,
            metasec_ready: false,
            mediasdk_ready: false,
            logged_in: cached_logged_in,
            uid: cached_uid,
            nickname: cached_nick,
            host_avatar_url: String::new(),
            show_account_modal: false,
            qr_texture: None,
            qr_token: None,
            qr_client_secret: String::new(),
            qr_scan_status: String::new(),
            qr_poll_inflight: Arc::new(AtomicBool::new(false)),
            last_qr_poll: Instant::now(),
            profile,
            catalog: HardwareCatalog::default(),
            selected_layer_id: None,
            active_drag: None,
            show_canvas_grid: true,
            preview_texture: None,
            program_preview_texture: None,
            preview_scene_gen: 0,
            program_scene_gen: 0,
            preview_tex_slot: 0,
            program_tex_slot: 0,
            preview_inflight,
            preview_worker_tx,
            last_preview_tick: Instant::now(),
            last_stage_phys_size: None,
            local_image_cache,
            preview_buffers_trimmed: false,
            preview_paused_by_eco: false,
            audio_peaks: HashMap::new(),
            peaks_inflight,
            peaks_worker_tx,
            last_peaks_tick: Instant::now(),
            sync_inflight: Arc::new(AtomicBool::new(false)),
            scene_synced_once: false,
            preview_frames_after_sync: 0,
            scene_dirty: false,
            last_scene_sync: Instant::now(),
            last_slideshow_tick: Instant::now(),
            auto_screenshot_path,
            auto_screenshot_requested: false,
            startup_instant: Instant::now(),
            studio_mode: false,
            program_scene_idx: initial_program_scene_idx,
            active_transition: None,
            canvas_zoom: CanvasZoomMode::ScaleToWindow,
            canvas_pan: Vec2::ZERO,
            last_canvas_scale: 1.0,
            is_recording: false,
            record_started_at: None,
            record_output_path: String::new(),
            active_record_stream_id: String::new(),
            show_manage_broadcast_modal: auto_open_broadcast,
            show_advanced_audio_modal: false,
            show_add_source_modal: auto_open_add_source,
            add_source_kind: if auto_open_add_source {
                LayerKind::Game
            } else {
                LayerKind::Monitor
            },
            add_source_idx: 0,
            add_source_name: if auto_open_add_source {
                "Game Capture 1".into()
            } else {
                "Display Capture".into()
            },
            add_source_image_path: String::new(),
            add_source_media_path: String::new(),
            add_source_color: [30, 64, 175, 255],
            add_source_text: "LIVE NOW".into(),
            add_source_nested_scene_idx: 0,
            edit_source_layer_id: None,
            edit_source_filters_layer_id: None,
            selected_visual_filter_id: None,
            visual_filter_clipboard: Vec::new(),
            show_add_audio_modal: auto_open_add_audio,
            add_audio_kind: if auto_open_add_audio {
                AudioChannelKind::App
            } else {
                AudioChannelKind::Mic
            },
            add_audio_kind_locked: auto_open_add_audio_locked,
            add_audio_idx: 0,
            add_audio_name: if auto_open_add_audio {
                "App Audio".into()
            } else {
                "Microphone".into()
            },
            edit_audio_channel_id: None,
            edit_audio_filters_channel_id: None,
            audio_filter_clipboard: None,
            audio_rename_id: None,
            audio_rename_buf: String::new(),
            audio_rename_needs_focus: false,
            scene_rename_idx: None,
            scene_rename_buf: String::new(),
            scene_rename_needs_focus: false,
            show_settings_modal: auto_open_hotkeys,
            settings_tab: if auto_open_hotkeys {
                SettingsTab::Hotkeys
            } else {
                SettingsTab::Stream
            },
            capturing_hotkey: None,
            pending_confirm: None,
            pending_auto_frame_layers: HashSet::new(),
            show_boost_cards_modal: auto_open_boost,
            boost_cards: Vec::new(),
            boost_cards_inflight: Arc::new(AtomicBool::new(false)),
            boost_cards_fetched_session: false,
            boost_consume_inflight: Arc::new(AtomicBool::new(false)),
            active_boost_task_id: None,
            active_boost_end_time: 0,
            active_boost_shared: Arc::new(std::sync::Mutex::new(None)),
            boosted_users: 0,
            game_tags_inflight: Arc::new(AtomicBool::new(false)),
            game_tags_fetched_session: false,
            game_tag_search: String::new(),
            pending_game_tag_match: None,
            history: UndoHistory::new(UNDO_STEPS),
            history_baseline,
            history_hold_until: Instant::now(),
            snap_guides: SnapGuides::default(),
            source_row_drag: None,
            is_live: false,
            live_stop_flag: None,
            active_room_id: String::new(),
            active_stream_id: String::new(),
            live_started_at: None,
            telemetry_bitrate_kbps: 0.0,
            telemetry_fps: 0.0,
            telemetry_drops: 0,
            telemetry_delay_ms: 0,
            telemetry_cpu_pct: 0.0,
            telemetry_gpu_pct: 0.0,
            stream_sync_status: None,
            health_ticks: 0,
            health_prev_drops: None,
            health_drop_delta: 0,
            live_feed: initial_live_feed,
            live_feed_settings_open: auto_open_live_feed_gear,
            live_chat_draft: String::new(),
            live_chat_sending: false,
            avatar_worker_tx,
            avatar_textures: HashMap::new(),
            avatar_pending: HashSet::new(),
            avatar_failed: HashMap::new(),
            engine_version: staged_runtime_version(&project_root),
            engine_standalone: is_standalone_runtime_ready(&project_root),
            engine_bootstrap_open: false,
            engine_check_inflight: false,
            engine_update_info: None,
            engine_status_text: String::new(),
            engine_download_inflight: false,
            engine_auto_bootstrap_attempted: false,
            engine_download_cancel: Arc::new(AtomicBool::new(false)),
            engine_download_progress: None,
            _win_timer_guard: win_timer_guard,
        };

        if app.engine_standalone {
            let shortcut_root = project_root.clone();
            thread::spawn(move || {
                ensure_windows_start_menu_shortcut(&shortcut_root);
            });
        }
        Self::spawn_bridge_boot(project_root, tx);
        app
    }

    fn spawn_bridge_boot(project_root: PathBuf, tx: mpsc::Sender<WorkerMsg>) {
        thread::spawn(
            move || match BridgeClient::spawn_official_headless(&project_root) {
                Ok(client) => {
                    let client = Arc::new(client);
                    let ping = client
                        .call("bridge.ping", json!({}), Duration::from_secs(10))
                        .unwrap_or_else(|_| json!({}));
                    optimize_bridge_response_pids(&ping);
                    let auth = client
                        .call("auth.getStatus", json!({}), Duration::from_secs(14))
                        .ok();
                    let _ = tx.send(WorkerMsg::BridgeReady {
                        client: Arc::clone(&client),
                        ping,
                        auth,
                    });
                    match client.call("mediasdk.listSources", json!({}), Duration::from_secs(40)) {
                        Ok(src) => {
                            optimize_bridge_response_pids(&src);
                            let mut catalog = parse_hardware_catalog(&src);
                            augment_catalog_with_win32_windows(&mut catalog);
                            let _ = tx.send(WorkerMsg::HardwareLoaded(Box::new(catalog)));
                        }
                        Err(err) => {
                            let _ = tx.send(WorkerMsg::Error(format!("Device scan failed: {err}")));
                        }
                    }
                }
                Err(err) => {
                    if err == ENGINE_NOT_INSTALLED_ERR {
                        let _ = tx.send(WorkerMsg::EngineNotInstalled);
                    } else {
                        let _ = tx.send(WorkerMsg::Error(err));
                    }
                }
            },
        );
    }

    fn check_engine_updates(&mut self, auto_install: bool) {
        if self.engine_check_inflight || self.engine_download_inflight {
            return;
        }
        self.engine_check_inflight = true;
        self.engine_status_text = "Checking TikTok server...".into();
        let root = self.project_root.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = check_latest_tiktok_engine(&root);
            let _ = tx.send(WorkerMsg::EngineUpdateChecked {
                result,
                auto_install,
            });
        });
    }

    fn start_engine_cdn_install(&mut self, release: EngineReleaseInfo, ctx: &egui::Context) {
        if self.engine_download_inflight || self.is_live {
            return;
        }
        // Gracefully shut down current engine so `.runtime` can be swapped cleanly
        if let Some(client) = self.bridge.take() {
            client.shutdown();
        }
        self.mediasdk_ready = false;
        self.ttnet_ready = false;
        self.metasec_ready = false;
        self.scene_synced_once = false;

        self.engine_download_inflight = true;
        self.engine_download_cancel.store(false, Ordering::SeqCst);
        self.engine_download_progress = Some(EngineDownloadProgress {
            stage: format!("Connecting to TikTok CDN (v{})...", release.version),
            downloaded_bytes: 0,
            total_bytes: 0,
            files_done: 0,
            files_total: 0,
        });
        self.engine_status_text = format!("Downloading engine v{}...", release.version);

        let root = self.project_root.clone();
        let tx = self.tx.clone();
        let cancel = Arc::clone(&self.engine_download_cancel);
        let egui_ctx = ctx.clone();
        thread::spawn(move || {
            let res = install_or_update_engine_from_cdn(&root, &release, &cancel, |prog| {
                let _ = tx.send(WorkerMsg::EngineDownloadProgress(prog));
                egui_ctx.request_repaint();
            });
            let _ = tx.send(WorkerMsg::EngineInstallFinished(res));
            egui_ctx.request_repaint();
        });
    }

    fn save_profile(&self) {
        save_profile_to_disk(&self.project_root, &self.profile);
    }

    fn active_scene(&self) -> &ObsScene {
        let idx = self
            .profile
            .active_scene_idx
            .min(self.profile.scenes.len().saturating_sub(1));
        &self.profile.scenes[idx]
    }

    fn active_scene_mut(&mut self) -> &mut ObsScene {
        let len = self.profile.scenes.len();
        let idx = self.profile.active_scene_idx.min(len.saturating_sub(1));
        &mut self.profile.scenes[idx]
    }

    fn mark_scene_dirty(&mut self) {
        self.scene_dirty = true;
        self.save_profile();
    }

    fn open_add_source_modal_for(&mut self, kind: LayerKind) {
        self.add_source_kind = kind;
        self.open_add_source_modal();
    }

    fn layer_from_candidate(&self, cand: SourceCandidate, name: &str) -> ObsLayer {
        let cw = self.profile.width as f32;
        let ch = self.profile.height as f32;
        let is_cam = cand.kind == LayerKind::Camera;
        let mut layer = ObsLayer {
            id: next_unique_id("layer"),
            name: if name.trim().is_empty() {
                layer_display_name(&cand.label).to_string()
            } else {
                name.trim().to_string()
            },
            kind: cand.kind,
            source_key: cand.key,
            payload: cand.payload,
            x: if is_cam { cw - 500.0 } else { 0.0 },
            y: if is_cam { ch - 300.0 } else { 0.0 },
            width: if is_cam { 480.0 } else { cw },
            height: if is_cam { 270.0 } else { ch },
            source_width: cand.source_width,
            source_height: cand.source_height,
            ..ObsLayer::default()
        };
        if !is_cam {
            layer.apply_default_framing(cw, ch);
        }
        layer
    }

    fn try_auto_select_game_tag(&mut self, layer: &ObsLayer) {
        if layer.kind != LayerKind::Game {
            return;
        }
        let target = app_target_from_source_payload(&layer.payload, &layer.name);
        let exe_name = target
            .as_ref()
            .map_or_else(String::new, |t| t.exe_name.clone());
        let window_title = target
            .as_ref()
            .map(|t| t.window_title.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| layer_display_name(&layer.name).to_string());
        if self.profile.cached_game_tags.is_empty() {
            self.pending_game_tag_match = Some((exe_name, window_title));
            self.fetch_game_tags();
            return;
        }
        if let Some(tag) = match_game_tag(&self.profile.cached_game_tags, &exe_name, &window_title)
        {
            self.profile.game_tag_id = tag.id.clone();
            self.profile.game_tag_name = tag.name.clone();
        }
    }

    fn fetch_game_tags(&mut self) {
        let Some(client) = self.bridge.clone() else {
            return;
        };
        if self.game_tags_inflight.swap(true, Ordering::SeqCst) {
            return;
        }
        let inflight = Arc::clone(&self.game_tags_inflight);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = client.call("webcast.getGameTags", json!({}), Duration::from_secs(20));
            inflight.store(false, Ordering::SeqCst);
            if let Ok(raw) = res {
                let tags = parse_game_tags(&raw);
                let _ = tx.send(WorkerMsg::GameTagsLoaded(tags));
            }
        });
    }

    fn has_active_boost(&self) -> bool {
        self.is_live
            && self
                .active_boost_task_id
                .as_deref()
                .is_some_and(|t| !t.is_empty())
            && now_unix_secs() < self.active_boost_end_time
    }

    fn clear_active_boost(&mut self) {
        self.active_boost_task_id = None;
        self.active_boost_end_time = 0;
        self.boosted_users = 0;
        if let Ok(mut guard) = self.active_boost_shared.lock() {
            *guard = None;
        }
    }

    fn fetch_boost_cards(&mut self, report_error: bool) {
        if !self.logged_in {
            return;
        }
        let Some(client) = self.bridge.clone() else {
            if report_error {
                self.error_banner = Some("Studio is still starting.".into());
            }
            return;
        };
        if self.boost_cards_inflight.swap(true, Ordering::SeqCst) {
            return;
        }
        let params = if self.is_live && !self.active_room_id.is_empty() {
            json!({ "roomId": self.active_room_id })
        } else {
            json!({})
        };
        let inflight = Arc::clone(&self.boost_cards_inflight);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = client.call("webcast.getBoostCards", params, Duration::from_secs(18));
            match res {
                Ok(raw) => {
                    if raw["ok"].as_bool().unwrap_or(false) {
                        let cards = parse_boost_cards(&raw);
                        let _ = tx.send(WorkerMsg::BoostCardsLoaded(cards));
                    } else if report_error {
                        let msg = raw["message"]
                            .as_str()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .unwrap_or("Could not load boost cards.");
                        let _ = tx.send(WorkerMsg::Error(msg.to_string()));
                    }
                }
                Err(err) => {
                    if report_error {
                        let _ = tx.send(WorkerMsg::Error(format!(
                            "Could not load boost cards: {err}"
                        )));
                    }
                }
            }
            inflight.store(false, Ordering::SeqCst);
        });
    }

    fn consume_boost_card(&mut self, card_id: String, task_id: String) {
        let Some(client) = self.bridge.clone() else {
            self.error_banner = Some("Studio is still starting.".into());
            return;
        };
        if !self.is_live || self.active_room_id.is_empty() {
            self.error_banner = Some("Go live first.".into());
            return;
        }
        if self.has_active_boost() {
            self.error_banner = Some("Already active.".into());
            return;
        }
        if self.boost_consume_inflight.swap(true, Ordering::SeqCst) {
            return;
        }
        let fallback_duration = self
            .boost_cards
            .iter()
            .find(|c| c.id == card_id)
            .map_or(0, |c| c.effective_duration_sec);
        let room_id = self.active_room_id.clone();
        self.busy_label = Some("Activating boost...".into());
        self.error_banner = None;

        let inflight = Arc::clone(&self.boost_consume_inflight);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let mut params = json!({
                "roomId": room_id,
                "cardId": card_id,
            });
            if !task_id.is_empty()
                && let Some(obj) = params.as_object_mut()
            {
                obj.insert("taskId".into(), Value::String(task_id.clone()));
            }
            let res = client.call("webcast.consumeBoostCard", params, Duration::from_secs(18));
            inflight.store(false, Ordering::SeqCst);
            match res {
                Ok(raw) => {
                    if raw["ok"].as_bool().unwrap_or(false) {
                        let resp_task_id = parse_json_id(&raw["taskId"]);
                        let effective_task_id = if !resp_task_id.is_empty() {
                            resp_task_id
                        } else if !task_id.is_empty() {
                            task_id
                        } else {
                            card_id
                        };
                        let raw_end = parse_json_i64(&raw["endTime"]);
                        let mut end_time = if raw_end >= 1_000_000_000_000 {
                            raw_end / 1000
                        } else {
                            raw_end
                        };
                        if end_time <= 0 && fallback_duration > 0 {
                            end_time = now_unix_secs() + fallback_duration;
                        }
                        let _ = tx.send(WorkerMsg::BoostCardConsumed {
                            task_id: effective_task_id,
                            end_time,
                        });
                    } else {
                        let msg = raw["message"]
                            .as_str()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .unwrap_or("Boost card failed.");
                        let _ = tx.send(WorkerMsg::Error(msg.to_string()));
                    }
                }
                Err(err) => {
                    let _ = tx.send(WorkerMsg::Error(format!("Boost card failed: {err}")));
                }
            }
        });
    }

    fn push_new_layer(&mut self, layer: ObsLayer) {
        let id = layer.id.clone();
        if matches!(layer.kind, LayerKind::Game | LayerKind::Window) {
            self.pending_auto_frame_layers.insert(id.clone());
            if let Some(app_ch) = maybe_build_auto_app_audio(
                &layer,
                &self.profile.audio_channels,
                self.catalog.app_audio_supported,
                next_unique_id("aud_app"),
            ) {
                self.profile.audio_channels.push(app_ch);
            }
        }
        if layer.kind == LayerKind::Game {
            self.try_auto_select_game_tag(&layer);
        }
        self.active_scene_mut().layers.push(layer);
        self.selected_layer_id = Some(id);
        self.mark_scene_dirty();
    }

    /// Empty-stage quick add: a Display goes straight in, other kinds open Add Source.
    fn quick_add_source(&mut self, kind: LayerKind) {
        if kind == LayerKind::Monitor
            && let Some(mon) = self.catalog.monitors.first().cloned()
        {
            let layer = self.layer_from_candidate(mon, "");
            self.push_new_layer(layer);
            return;
        }
        self.open_add_source_modal_for(kind);
    }

    fn snapshot(&self) -> SceneSnapshot {
        SceneSnapshot {
            scenes: self.profile.scenes.clone(),
            active_scene_idx: self.profile.active_scene_idx,
        }
    }

    fn history_rebase(&mut self) {
        self.history_baseline = self.snapshot();
    }

    /// Turns a finished edit into one undo step. Runs once per frame but waits while the
    /// pointer is held, text is being typed, or a key nudge burst is still going.
    fn history_tick(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down())
            || text_input_focused(ctx)
            || Instant::now() < self.history_hold_until
        {
            return;
        }
        self.history_flush();
    }

    fn history_flush(&mut self) {
        if self.profile.scenes != self.history_baseline.scenes {
            let now = self.snapshot();
            let before = std::mem::replace(&mut self.history_baseline, now);
            self.history.record(before);
        } else {
            self.history_baseline.active_scene_idx = self.profile.active_scene_idx;
        }
    }

    fn undo(&mut self) {
        self.history_flush();
        let current = self.snapshot();
        if let Some(prev) = self.history.undo(current) {
            self.restore_snapshot(prev);
        }
    }

    fn redo(&mut self) {
        self.history_flush();
        let current = self.snapshot();
        if let Some(next) = self.history.redo(current) {
            self.restore_snapshot(next);
        }
    }

    fn restore_snapshot(&mut self, snap: SceneSnapshot) {
        if snap.scenes.is_empty() {
            return;
        }
        self.active_drag = None;
        self.snap_guides = SnapGuides::default();
        self.profile.active_scene_idx = snap.active_scene_idx.min(snap.scenes.len() - 1);
        self.profile.scenes = snap.scenes;
        self.history_rebase();
        let keep = self
            .selected_layer_id
            .as_ref()
            .is_some_and(|id| self.active_scene().layers.iter().any(|l| &l.id == id));
        if !keep {
            self.selected_layer_id = self.active_scene().layers.last().map(|l| l.id.clone());
        }
        if self
            .edit_source_layer_id
            .as_ref()
            .is_some_and(|id| !self.active_scene().layers.iter().any(|l| &l.id == id))
        {
            self.edit_source_layer_id = None;
        }
        self.scene_rename_idx = None;
        self.mark_scene_dirty();
        self.trigger_scene_sync();
    }

    fn generated_assets_dir(&self) -> PathBuf {
        userdata_dir(&self.project_root).join("generated")
    }

    fn program_scene_idx_safe(&self) -> usize {
        if self.studio_mode {
            self.program_scene_idx
                .min(self.profile.scenes.len().saturating_sub(1))
        } else {
            self.profile
                .active_scene_idx
                .min(self.profile.scenes.len().saturating_sub(1))
        }
    }

    fn regenerate_generated_layer_asset(&mut self, layer_id: &str) -> bool {
        let gen_dir = self.generated_assets_dir();
        let image_cache = Arc::clone(&self.local_image_cache);
        let Some(layer) = self
            .active_scene_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == layer_id)
        else {
            return false;
        };
        match layer.kind {
            LayerKind::Color => {
                let w = layer.source_width.round().clamp(16.0, 1920.0) as u32;
                let h = layer.source_height.round().clamp(16.0, 1920.0) as u32;
                if let Ok((path, rw, rh)) =
                    render_color_source_png(&gen_dir, &layer.id, layer.color_rgba, w, h)
                {
                    let p_str = path.to_string_lossy().into_owned();
                    if let Ok(mut cache) = image_cache.lock() {
                        cache.invalidate_path(&p_str);
                    }
                    layer.image_path = p_str.clone();
                    layer.source_key = p_str.clone();
                    layer.payload = json!({ "path": p_str });
                    layer.source_width = rw as f32;
                    layer.source_height = rh as f32;
                    return true;
                }
            }
            LayerKind::Text => {
                let spec = TextRenderSpec {
                    text: layer.text_content.clone(),
                    font_family: layer.text_font_family.clone(),
                    font_size: layer.text_font_size,
                    bold: layer.text_bold,
                    italic: layer.text_italic,
                    color: layer.text_color,
                    bg_color: layer.text_bg_color,
                    outline: layer.text_outline,
                    outline_color: layer.text_outline_color,
                };
                if let Ok((path, rw, rh)) = render_text_gdi_png(&gen_dir, &layer.id, &spec) {
                    let p_str = path.to_string_lossy().into_owned();
                    if let Ok(mut cache) = image_cache.lock() {
                        cache.invalidate_path(&p_str);
                    }
                    layer.image_path = p_str.clone();
                    layer.source_key = p_str.clone();
                    layer.payload = json!({ "path": p_str });
                    layer.source_width = rw as f32;
                    layer.source_height = rh as f32;
                    layer.width = rw as f32;
                    layer.height = rh as f32;
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    fn transition_bridge_json(&self) -> Value {
        let tr = &self.profile.transition;
        let rgb = ((tr.color[0] as u32) << 16) | ((tr.color[1] as u32) << 8) | (tr.color[2] as u32);
        json!({
            "kind": tr.kind.bridge_key(),
            "durationMs": tr.duration_ms,
            "direction": tr.direction,
            "color": rgb,
        })
    }

    fn apply_scene_transition_to_bridge(&self) {
        let Some(client) = self.bridge.clone() else {
            return;
        };
        let payload = self.transition_bridge_json();
        thread::spawn(move || {
            let _ = client.call(
                "mediasdk.applySceneTransition",
                payload,
                Duration::from_secs(5),
            );
        });
    }

    fn begin_scene_transition(&mut self, target_program: bool) {
        let incoming_idx = if target_program {
            self.program_scene_idx_safe()
        } else {
            self.profile.active_scene_idx
        };
        let incoming_has_visuals = flatten_scene_layers(&self.profile.scenes, incoming_idx)
            .iter()
            .any(|l| l.visible && l.kind.is_visual_renderable());

        if target_program {
            self.program_scene_gen = self.program_scene_gen.wrapping_add(1);
        } else {
            self.preview_scene_gen = self.preview_scene_gen.wrapping_add(1);
        }
        // Dispatch an immediate capture of the incoming scene so the transition starts with zero lag
        self.last_preview_tick = Instant::now() - Duration::from_secs(1);

        let tr = self.profile.transition.clone();
        if tr.kind == SceneTransitionKind::Cut {
            self.active_transition = None;
            if !incoming_has_visuals {
                if target_program {
                    self.program_preview_texture = None;
                } else {
                    self.preview_texture = None;
                }
            }
            return;
        }

        // Preserve the last rendered frame as an independent GPU texture handle before swapping slots
        let from_texture = if target_program {
            let old = self.program_preview_texture.take();
            self.program_tex_slot ^= 1;
            old
        } else {
            let old = self.preview_texture.take();
            self.preview_tex_slot ^= 1;
            old
        };

        let now = Instant::now();
        self.active_transition = Some(ActiveTransitionAnim {
            kind: tr.kind,
            duration_ms: tr.duration_ms.clamp(50, 5000),
            direction: tr.direction,
            color: tr.color,
            target_program,
            from_texture,
            created_at: now,
            started_at: if incoming_has_visuals {
                None
            } else {
                Some(now)
            },
        });
    }

    fn execute_studio_transition(&mut self) {
        self.program_scene_idx = self
            .profile
            .active_scene_idx
            .min(self.profile.scenes.len().saturating_sub(1));
        self.begin_scene_transition(true);
        self.scene_dirty = true;
        self.trigger_scene_sync();
    }

    fn start_recording(&mut self) {
        let Some(client) = self.bridge.clone() else {
            self.error_banner = Some("Studio is still starting.".into());
            return;
        };
        let prog_layers = flatten_scene_layers(&self.profile.scenes, self.program_scene_idx_safe());
        if !prog_layers.iter().any(|l| l.visible) {
            self.error_banner = Some("Add a visible source before recording.".into());
            return;
        }
        self.busy_label = Some("Starting recording...".into());
        self.error_banner = None;
        let width = self.profile.width;
        let height = self.profile.height;
        let bitrate = if self.profile.record_bitrate_kbps > 0 {
            self.profile.record_bitrate_kbps
        } else {
            self.profile.bitrate_kbps.max(8000)
        };
        let audio_bitrate = self.profile.audio_bitrate_kbps;
        let video_codec = self.profile.video_codec_name.clone();
        let out_dir = self.profile.record_output_dir.clone();
        let format = self.profile.record_format.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let mut params = json!({
                "width": width,
                "height": height,
                "bitrateKbps": bitrate,
                "audioBitrateKbps": audio_bitrate,
                "videoCodec": video_codec,
                "audioCodec": "FDK_AAC",
                "format": format,
            });
            if !out_dir.trim().is_empty()
                && let Some(obj) = params.as_object_mut()
            {
                obj.insert("outputDir".into(), Value::String(out_dir));
            }
            match client.call("mediasdk.startRecording", params, Duration::from_secs(15)) {
                Ok(raw) => {
                    let sid = raw["streamId"].as_str().unwrap_or("").to_string();
                    let path = raw["outputPath"].as_str().unwrap_or("").to_string();
                    let _ = tx.send(WorkerMsg::RecordingStarted {
                        stream_id: sid,
                        output_path: path,
                    });
                }
                Err(err) => {
                    let _ = tx.send(WorkerMsg::Error(format!(
                        "Could not start recording: {err}"
                    )));
                }
            }
        });
    }

    fn stop_recording(&mut self) {
        let Some(client) = self.bridge.clone() else {
            self.is_recording = false;
            self.record_started_at = None;
            return;
        };
        self.busy_label = Some("Stopping recording...".into());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = client.call("mediasdk.stopRecording", json!({}), Duration::from_secs(10));
            let saved = res
                .ok()
                .and_then(|v| v["outputPath"].as_str().map(String::from))
                .unwrap_or_default();
            let _ = tx.send(WorkerMsg::RecordingStopped(saved));
        });
    }

    fn switch_scene(&mut self, idx: usize) {
        if idx >= self.profile.scenes.len() || idx == self.profile.active_scene_idx {
            return;
        }
        self.profile.active_scene_idx = idx;
        self.active_drag = None;
        self.scene_rename_idx = None;
        self.selected_layer_id = self.active_scene().layers.last().map(|l| l.id.clone());
        if !self.studio_mode {
            self.program_scene_idx = idx;
            self.begin_scene_transition(false);
            self.mark_scene_dirty();
            self.trigger_scene_sync();
        } else {
            self.preview_scene_gen = self.preview_scene_gen.wrapping_add(1);
            self.last_preview_tick = Instant::now() - Duration::from_secs(1);
            self.save_profile();
        }
    }

    fn begin_scene_rename(&mut self, idx: usize) {
        if let Some(scene) = self.profile.scenes.get(idx) {
            self.scene_rename_buf = scene.name.clone();
            self.scene_rename_idx = Some(idx);
            self.scene_rename_needs_focus = true;
        }
    }

    fn remove_scene(&mut self, idx: usize) {
        if self.profile.scenes.len() <= 1 || idx >= self.profile.scenes.len() {
            return;
        }
        self.profile.scenes.remove(idx);
        if self.profile.active_scene_idx >= self.profile.scenes.len() {
            self.profile.active_scene_idx = self.profile.scenes.len() - 1;
        } else if self.profile.active_scene_idx > idx {
            self.profile.active_scene_idx -= 1;
        }
        self.scene_rename_idx = None;
        self.selected_layer_id = self.active_scene().layers.last().map(|l| l.id.clone());
        self.mark_scene_dirty();
        self.trigger_scene_sync();
    }

    fn nudge_selected(&mut self, dx: i32, dy: i32, fast: bool) {
        let Some(sel_id) = self.selected_layer_id.clone() else {
            return;
        };
        let mut moved = None;
        if let Some(l) = self
            .active_scene_mut()
            .layers
            .iter_mut()
            .find(|l| l.id == sel_id && !l.locked)
        {
            nudge_layer(l, dx, dy, fast);
            moved = Some(l.clone());
        }
        if let Some(l) = moved {
            self.pending_auto_frame_layers.remove(&l.id);
            self.history_hold_until = Instant::now() + Duration::from_millis(600);
            self.push_single_layer_transform(&l);
            self.save_profile();
        }
    }

    fn apply_layer_action(&mut self, id: &str, action: LayerAction) {
        let cw = self.profile.width as f32;
        let ch = self.profile.height as f32;
        let Some(pos) = self.active_scene().layers.iter().position(|l| l.id == id) else {
            return;
        };
        match action {
            LayerAction::Properties => {
                self.selected_layer_id = Some(id.to_string());
                self.edit_source_layer_id = Some(id.to_string());
                self.refresh_sources_silent();
            }
            LayerAction::Filters => {
                self.selected_layer_id = Some(id.to_string());
                self.edit_source_filters_layer_id = Some(id.to_string());
                self.selected_visual_filter_id = self.active_scene().layers[pos]
                    .filters
                    .first()
                    .map(|f| f.id.clone());
            }
            LayerAction::CopyFilters => {
                self.visual_filter_clipboard = self.active_scene().layers[pos].filters.clone();
            }
            LayerAction::PasteFilters => {
                if !self.visual_filter_clipboard.is_empty() {
                    let cloned: Vec<VisualFilterConfig> = self
                        .visual_filter_clipboard
                        .iter()
                        .map(|f| {
                            let mut c = f.clone();
                            c.id = next_unique_id("vflt");
                            c
                        })
                        .collect();
                    self.active_scene_mut().layers[pos].filters = cloned;
                    self.mark_scene_dirty();
                }
            }
            LayerAction::Fit
            | LayerAction::Fill
            | LayerAction::Stretch
            | LayerAction::Center
            | LayerAction::FlipH
            | LayerAction::FlipV
            | LayerAction::Reset
            | LayerAction::ToggleVisible => {
                if !matches!(action, LayerAction::ToggleVisible) {
                    self.pending_auto_frame_layers.remove(id);
                }
                let layer = &mut self.active_scene_mut().layers[pos];
                match action {
                    LayerAction::Fit => layer.fit_to_canvas(cw, ch),
                    LayerAction::Fill => layer.fill_to_canvas(cw, ch),
                    LayerAction::Stretch => layer.stretch_to_canvas(cw, ch),
                    LayerAction::Center => layer.center_on_canvas(cw, ch),
                    LayerAction::FlipH => layer.flip_h = !layer.flip_h,
                    LayerAction::FlipV => layer.flip_v = !layer.flip_v,
                    LayerAction::Reset => layer.reset_crop_and_transform(cw, ch),
                    _ => layer.visible = !layer.visible,
                }
                let updated = layer.clone();
                self.push_single_layer_transform(&updated);
                self.save_profile();
            }
            LayerAction::ToggleLock => {
                let layer = &mut self.active_scene_mut().layers[pos];
                layer.locked = !layer.locked;
                self.save_profile();
            }
            LayerAction::Duplicate => {
                let copy =
                    duplicate_layer(&self.active_scene().layers[pos], next_unique_id("layer"));
                let new_id = copy.id.clone();
                self.active_scene_mut().layers.insert(pos + 1, copy);
                self.selected_layer_id = Some(new_id);
                self.mark_scene_dirty();
            }
            LayerAction::MoveUp => {
                if move_item(&mut self.active_scene_mut().layers, pos, pos + 1) {
                    self.mark_scene_dirty();
                }
            }
            LayerAction::MoveDown => {
                if pos > 0 && move_item(&mut self.active_scene_mut().layers, pos, pos - 1) {
                    self.mark_scene_dirty();
                }
            }
            LayerAction::Remove => {
                self.active_scene_mut().layers.remove(pos);
                self.pending_auto_frame_layers.remove(id);
                if self.edit_source_layer_id.as_deref() == Some(id) {
                    self.edit_source_layer_id = None;
                }
                if self.edit_source_filters_layer_id.as_deref() == Some(id) {
                    self.edit_source_filters_layer_id = None;
                }
                for l in &mut self.active_scene_mut().layers {
                    if l.group_id.as_deref() == Some(id) {
                        l.group_id = None;
                    }
                }
                if self.active_drag.as_ref().is_some_and(|d| d.layer_id == id) {
                    self.active_drag = None;
                }
                self.selected_layer_id = self.active_scene().layers.last().map(|l| l.id.clone());
                self.mark_scene_dirty();
            }
        }
    }

    fn any_modal_open(&self) -> bool {
        self.pending_confirm.is_some()
            || self.edit_source_layer_id.is_some()
            || self.edit_source_filters_layer_id.is_some()
            || self.edit_audio_channel_id.is_some()
            || self.edit_audio_filters_channel_id.is_some()
            || self.show_add_source_modal
            || self.show_add_audio_modal
            || self.show_manage_broadcast_modal
            || self.show_advanced_audio_modal
            || self.show_boost_cards_modal
            || self.show_settings_modal
            || self.show_account_modal
    }

    fn close_top_modal(&mut self) -> bool {
        if self.pending_confirm.take().is_some() {
            return true;
        }
        if self.edit_source_filters_layer_id.take().is_some() {
            return true;
        }
        if self.edit_audio_filters_channel_id.take().is_some() {
            return true;
        }
        if self.edit_source_layer_id.take().is_some() {
            return true;
        }
        if self.edit_audio_channel_id.take().is_some() {
            return true;
        }
        for flag in [
            &mut self.show_add_source_modal,
            &mut self.show_add_audio_modal,
            &mut self.show_advanced_audio_modal,
            &mut self.show_manage_broadcast_modal,
            &mut self.show_boost_cards_modal,
            &mut self.show_settings_modal,
            &mut self.show_account_modal,
            &mut self.live_feed_settings_open,
        ] {
            if *flag {
                *flag = false;
                return true;
            }
        }
        false
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if let Some(target_action) = self.capturing_hotkey {
            let captured: Option<Option<HotkeyBinding>> = ctx.input(|i| {
                for ev in &i.events {
                    if let egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } = ev
                    {
                        if *key == egui::Key::Escape {
                            return Some(None);
                        }
                        if let Some(token) = egui_key_to_token(*key) {
                            let ctrl = modifiers.command || modifiers.ctrl;
                            return Some(Some(HotkeyBinding::new(
                                token,
                                ctrl,
                                modifiers.alt,
                                modifiers.shift,
                            )));
                        }
                    }
                }
                None
            });
            if let Some(result) = captured {
                if let Some(binding) = result {
                    self.profile.hotkeys.set(target_action, Some(binding));
                    self.save_profile();
                }
                self.capturing_hotkey = None;
            }
            return;
        }

        if text_input_focused(ctx) {
            return;
        }
        // A keyboard-focused button keeps arrow keys for focus movement.
        let widget_focused = ctx.memory(|m| m.focused().is_some());
        let key_events: Vec<(egui::Key, egui::Modifiers)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|ev| match ev {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => Some((*key, *modifiers)),
                    _ => None,
                })
                .collect()
        });
        if key_events.is_empty() {
            return;
        }
        let modal_open = self.any_modal_open();
        let pointer_busy = ctx.input(|i| i.pointer.any_down());

        for (key, mods) in key_events {
            if key == egui::Key::Escape {
                if self.scene_rename_idx.is_some() {
                    continue;
                }
                if !self.close_top_modal() && !ctx.memory(|m| m.any_popup_open()) {
                    self.selected_layer_id = None;
                }
                continue;
            }
            if modal_open || pointer_busy {
                continue;
            }

            let ctrl = mods.command || mods.ctrl;
            let alt = mods.alt;
            let shift = mods.shift;

            // 1. Check user-customizable OBS hotkeys first
            if let Some(token) = egui_key_to_token(key)
                && let Some(action) = self.profile.hotkeys.match_action(token, ctrl, alt, shift)
            {
                self.execute_hotkey_action(action);
                continue;
            }

            // 2. Fixed secondary shortcuts (Ctrl+Shift+Z Redo, Arrows nudge, 1-9 Scene switch)
            if ctrl && !alt && shift && key == egui::Key::Z {
                self.redo();
                continue;
            }
            if !ctrl && !alt {
                match key {
                    egui::Key::ArrowLeft if !widget_focused => self.nudge_selected(-1, 0, shift),
                    egui::Key::ArrowRight if !widget_focused => self.nudge_selected(1, 0, shift),
                    egui::Key::ArrowUp if !widget_focused => self.nudge_selected(0, -1, shift),
                    egui::Key::ArrowDown if !widget_focused => self.nudge_selected(0, 1, shift),
                    egui::Key::Num1 if !shift => self.switch_scene(0),
                    egui::Key::Num2 if !shift => self.switch_scene(1),
                    egui::Key::Num3 if !shift => self.switch_scene(2),
                    egui::Key::Num4 if !shift => self.switch_scene(3),
                    egui::Key::Num5 if !shift => self.switch_scene(4),
                    egui::Key::Num6 if !shift => self.switch_scene(5),
                    egui::Key::Num7 if !shift => self.switch_scene(6),
                    egui::Key::Num8 if !shift => self.switch_scene(7),
                    egui::Key::Num9 if !shift => self.switch_scene(8),
                    _ => {}
                }
            }
        }
    }

    fn execute_hotkey_action(&mut self, action: HotkeyAction) {
        let selected = self
            .selected_layer_id
            .clone()
            .filter(|id| self.active_scene().layers.iter().any(|l| &l.id == id));

        match action {
            HotkeyAction::ToggleStream => {
                if self.is_live {
                    self.pending_confirm = Some(ConfirmAction::EndLive);
                } else {
                    let engine_ready = self.bridge.as_ref().is_some_and(|b| b.is_connected());
                    let prog_layers =
                        flatten_scene_layers(&self.profile.scenes, self.program_scene_idx_safe());
                    if go_live_blocker(
                        engine_ready,
                        self.busy_label.is_some(),
                        self.logged_in,
                        &prog_layers,
                    )
                    .is_none()
                    {
                        self.start_live_broadcast();
                    }
                }
            }
            HotkeyAction::ToggleRecord => {
                if self.is_recording {
                    self.stop_recording();
                } else if self.mediasdk_ready && self.busy_label.is_none() {
                    self.start_recording();
                }
            }
            HotkeyAction::ToggleStudioMode => {
                self.studio_mode = !self.studio_mode;
                self.program_scene_idx = self.profile.active_scene_idx;
                if !self.studio_mode {
                    self.mark_scene_dirty();
                }
            }
            HotkeyAction::StudioTransition => {
                if self.studio_mode {
                    self.execute_studio_transition();
                }
            }
            HotkeyAction::ToggleEcoMode => {
                self.profile.eco_mode = !self.profile.eco_mode;
                self.save_profile();
            }
            HotkeyAction::TogglePreview => {
                self.profile.preview_enabled = !self.profile.preview_enabled;
                self.save_profile();
                if let Some(client) = self.bridge.clone() {
                    let en = self.profile.preview_enabled;
                    thread::spawn(move || {
                        let _ = client.call(
                            "mediasdk.setPreviewEnabled",
                            json!({ "enabled": en }),
                            Duration::from_secs(5),
                        );
                    });
                }
            }
            HotkeyAction::ToggleMuteMic => {
                if let Some(ch) = self
                    .profile
                    .audio_channels
                    .iter_mut()
                    .find(|c| c.kind == AudioChannelKind::Mic)
                {
                    ch.muted = !ch.muted;
                    let cloned = ch.clone();
                    self.push_single_audio_channel(&cloned);
                    self.save_profile();
                }
            }
            HotkeyAction::ToggleMuteDesktop => {
                if let Some(ch) = self
                    .profile
                    .audio_channels
                    .iter_mut()
                    .find(|c| c.kind == AudioChannelKind::Speaker)
                {
                    ch.muted = !ch.muted;
                    let cloned = ch.clone();
                    self.push_single_audio_channel(&cloned);
                    self.save_profile();
                }
            }
            HotkeyAction::FillSource => {
                if let Some(id) = selected {
                    self.apply_layer_action(&id, LayerAction::Fill);
                }
            }
            HotkeyAction::ToggleSourceVisible => {
                if let Some(id) = selected {
                    self.apply_layer_action(&id, LayerAction::ToggleVisible);
                }
            }
            HotkeyAction::ToggleSourceLock => {
                if let Some(id) = selected {
                    self.apply_layer_action(&id, LayerAction::ToggleLock);
                }
            }
            HotkeyAction::DuplicateSource => {
                if let Some(id) = selected {
                    self.apply_layer_action(&id, LayerAction::Duplicate);
                }
            }
            HotkeyAction::RemoveSource => {
                if let Some(id) = selected {
                    self.apply_layer_action(&id, LayerAction::Remove);
                }
            }
            HotkeyAction::RenameScene => self.begin_scene_rename(self.profile.active_scene_idx),
            HotkeyAction::Undo => self.undo(),
            HotkeyAction::Redo => self.redo(),
        }
    }

    fn open_add_source_modal(&mut self) {
        self.add_source_idx = 0;
        self.add_source_name = format!(
            "{} {}",
            self.add_source_kind.obs_name(),
            self.active_scene().layers.len() + 1
        );
        self.show_add_source_modal = true;
    }

    fn populate_defaults_if_first_run(&mut self) {
        let mut changed = false;

        let all_scenes_empty = self.profile.scenes.iter().all(|s| s.layers.is_empty());
        if all_scenes_empty && let Some(mon) = self.catalog.monitors.first().cloned() {
            let layer = self.layer_from_candidate(mon, "");
            let id = layer.id.clone();
            self.active_scene_mut().layers.push(layer);
            self.selected_layer_id = Some(id);
            self.history_rebase();
            changed = true;
        } else if self.selected_layer_id.is_none() {
            self.selected_layer_id = self.active_scene().layers.last().map(|l| l.id.clone());
        }

        if self.profile.audio_channels.is_empty() {
            self.profile.audio_channels = default_initial_audio_channels();
            self.profile.audio_default_migrated = true;
            changed = true;
        } else if migrate_audio_defaults(&mut self.profile) {
            changed = true;
        }

        if changed {
            self.save_profile();
        }
        self.scene_dirty = true;
    }

    fn trigger_scene_sync(&mut self) {
        let Some(client) = self.bridge.clone() else {
            return;
        };
        if self.sync_inflight.swap(true, Ordering::SeqCst) {
            return;
        }
        self.scene_dirty = false;
        self.last_scene_sync = Instant::now();

        let width = self.profile.width;
        let height = self.profile.height;
        let fps = self.profile.fps;
        let preview_enabled = self.profile.preview_enabled;
        let prog_idx = self.program_scene_idx_safe();
        let prog_scene_id = self
            .profile
            .scenes
            .get(prog_idx)
            .map(|s| s.id.clone())
            .unwrap_or_else(|| format!("scene_{prog_idx}"));
        let transition_json = self.transition_bridge_json();
        let flat_layers = flatten_scene_layers(&self.profile.scenes, prog_idx);
        let layers_json: Vec<Value> = flat_layers.iter().map(ObsLayer::to_bridge_json).collect();
        let audios_json: Vec<Value> = self
            .profile
            .audio_channels
            .iter()
            .map(ObsAudioChannel::to_bridge_json)
            .collect();

        let inflight = Arc::clone(&self.sync_inflight);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = client.call(
                "mediasdk.syncObsScene",
                json!({
                    "sceneId": prog_scene_id,
                    "transition": transition_json,
                    "width": width,
                    "height": height,
                    "fps": fps,
                    "previewEnabled": preview_enabled,
                    "layers": layers_json,
                    "audioChannels": audios_json,
                }),
                Duration::from_secs(30),
            );
            inflight.store(false, Ordering::SeqCst);
            match res {
                Ok(raw) => {
                    optimize_bridge_response_pids(&raw);
                    let synced = parse_synced_layers(&raw);
                    let _ = tx.send(WorkerMsg::SceneSynced(synced));
                }
                Err(err) => {
                    let _ = tx.send(WorkerMsg::Error(format!("Scene sync failed: {err}")));
                }
            }
        });
    }

    fn push_single_layer_transform(&self, layer: &ObsLayer) {
        let Some(client) = self.bridge.clone() else {
            return;
        };
        let id = layer.id.clone();
        let layer_json = layer.to_bridge_json();
        thread::spawn(move || {
            let _ = client.call(
                "mediasdk.updateLayerTransform",
                json!({ "id": id, "layer": layer_json }),
                Duration::from_secs(5),
            );
        });
    }

    fn push_single_audio_channel(&self, ch: &ObsAudioChannel) {
        let Some(client) = self.bridge.clone() else {
            return;
        };
        let payload = json!({
            "id": ch.id,
            "volume": ch.volume,
            "muted": ch.muted,
            "syncOffsetMs": ch.sync_offset_ms,
            "mono": ch.mono,
            "ansOption": ch.ans_option,
            "agcOption": ch.agc_option,
            "aecOption": ch.aec_option,
            "balance": ch.balance,
            "monitorType": ch.monitor_type,
        });
        thread::spawn(move || {
            let _ = client.call(
                "mediasdk.updateAudioChannel",
                payload,
                Duration::from_secs(5),
            );
        });
    }

    fn tick_live_preview_and_audio_meters(&mut self, cadence: RuntimeCadence) {
        if let Some(peaks_ms) = cadence.peaks_interval_ms
            && self.last_peaks_tick.elapsed() >= Duration::from_millis(peaks_ms)
            && let Some(client) = self.bridge.clone()
            && !self.peaks_inflight.swap(true, Ordering::SeqCst)
        {
            self.last_peaks_tick = Instant::now();
            if self.peaks_worker_tx.try_send(client).is_err() {
                self.peaks_inflight.store(false, Ordering::SeqCst);
            }
        }

        if self.last_slideshow_tick.elapsed() >= Duration::from_secs(1) {
            self.last_slideshow_tick = Instant::now();
            let mut advanced = false;
            for scene in &mut self.profile.scenes {
                for layer in &mut scene.layers {
                    if layer.kind == LayerKind::ImageSlideshow
                        && layer.visible
                        && layer.slideshow_paths.len() > 1
                    {
                        let interval = layer.slideshow_interval_sec.max(1.0);
                        let tick_bucket = (now_unix_secs() as f32 / interval).floor() as usize;
                        let target_idx = if layer.slideshow_loop {
                            tick_bucket % layer.slideshow_paths.len()
                        } else {
                            tick_bucket.min(layer.slideshow_paths.len() - 1)
                        };
                        if target_idx != layer.slideshow_index {
                            layer.slideshow_index = target_idx;
                            layer.image_path = layer.slideshow_paths[target_idx].clone();
                            advanced = true;
                        }
                    }
                }
            }
            if advanced {
                self.scene_dirty = true;
            }
        }

        if self.scene_dirty
            && !self.studio_mode
            && self.active_drag.is_none()
            && !self.sync_inflight.load(Ordering::SeqCst)
            && self.last_scene_sync.elapsed() >= Duration::from_millis(250)
        {
            self.trigger_scene_sync();
        }

        if let Some(preview_ms) = cadence.preview_interval_ms
            && self.last_preview_tick.elapsed() >= Duration::from_millis(preview_ms)
            && !self.preview_inflight.swap(true, Ordering::SeqCst)
        {
            self.last_preview_tick = Instant::now();
            let cw = self.profile.width;
            let ch = self.profile.height;
            let target_phys_size = effective_preview_target_size(
                self.last_stage_phys_size,
                cw,
                ch,
                cadence.max_preview_dim,
            );
            let studio_mode = self.studio_mode;
            let layers = flatten_scene_layers(&self.profile.scenes, self.profile.active_scene_idx);
            let prog_layers = if studio_mode {
                Some(flatten_scene_layers(
                    &self.profile.scenes,
                    self.program_scene_idx_safe(),
                ))
            } else {
                None
            };
            let has_camera_or_media = layers
                .iter()
                .any(|l| l.visible && matches!(l.kind, LayerKind::Camera | LayerKind::Media));
            let has_mediasdk_capture_layer = layers.iter().any(|l| {
                l.visible
                    && matches!(
                        l.kind,
                        LayerKind::Monitor
                            | LayerKind::Window
                            | LayerKind::Game
                            | LayerKind::Camera
                            | LayerKind::Media
                    )
            });
            let remote_ready = self.mediasdk_ready && !self.sync_inflight.load(Ordering::SeqCst);
            let client_opt = if remote_ready {
                self.bridge.clone()
            } else {
                None
            };
            let job = PreviewJob {
                preview_gen: self.preview_scene_gen,
                program_gen: self.program_scene_gen,
                canvas_w: cw,
                canvas_h: ch,
                target_phys_size,
                studio_mode,
                layers,
                prog_layers,
                has_camera_or_media,
                has_mediasdk_capture_layer,
                allow_mediasdk_snapshot: cadence.allow_mediasdk_snapshot,
                fast_scale: cadence.fast_preview_scale,
                client_opt,
            };
            if self.preview_worker_tx.try_send(job).is_err() {
                self.preview_inflight.store(false, Ordering::SeqCst);
            }
        }
    }

    fn refresh_sources(&mut self) {
        let Some(client) = self.bridge.clone() else {
            self.error_banner = Some("Studio is still starting.".into());
            return;
        };
        self.busy_label = Some("Scanning devices...".into());
        let tx = self.tx.clone();
        thread::spawn(move || {
            match client.call("mediasdk.listSources", json!({}), Duration::from_secs(35)) {
                Ok(src) => {
                    optimize_bridge_response_pids(&src);
                    let mut catalog = parse_hardware_catalog(&src);
                    augment_catalog_with_win32_windows(&mut catalog);
                    let _ = tx.send(WorkerMsg::HardwareLoaded(Box::new(catalog)));
                }
                Err(e) => {
                    let _ = tx.send(WorkerMsg::Error(format!("Device scan failed: {e}")));
                }
            }
        });
    }

    fn refresh_sources_silent(&mut self) {
        // Immediately pick up newly opened/minimized Win32 windows on frame 1
        augment_catalog_with_win32_windows(&mut self.catalog);
        let Some(client) = self.bridge.clone() else {
            return;
        };
        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Ok(src) = client.call("mediasdk.listSources", json!({}), Duration::from_secs(20))
            {
                optimize_bridge_response_pids(&src);
                let mut catalog = parse_hardware_catalog(&src);
                augment_catalog_with_win32_windows(&mut catalog);
                let _ = tx.send(WorkerMsg::HardwareLoaded(Box::new(catalog)));
            }
        });
    }

    fn import_original_session(&mut self) {
        let own_pid = self.bridge.as_ref().map_or(0, |b| b.child_pid());
        let allowed = if own_pid > 0 { vec![own_pid] } else { vec![] };
        if let Err(e) = check_no_conflicting_tiktok_studio(&allowed) {
            self.error_banner = Some(e);
            return;
        }
        let Some(orig_dir) = default_original_tiktok_appdata() else {
            self.error_banner = Some("AppData folder not found.".into());
            return;
        };
        if let Some(old) = self.bridge.take() {
            old.shutdown();
        }
        let dst = self.project_root.join(".userdata");
        match copy_original_session_storage(&orig_dir, &dst) {
            Ok(_) => {
                self.error_banner = None;
                self.busy_label = Some("Importing session...".into());
                Self::spawn_bridge_boot(self.project_root.clone(), self.tx.clone());
            }
            Err(e) => {
                self.error_banner = Some(e);
                Self::spawn_bridge_boot(self.project_root.clone(), self.tx.clone());
            }
        }
    }

    fn start_browser_login(&mut self) {
        let Some(client) = self.bridge.clone() else {
            return;
        };
        self.busy_label = Some("Signing in...".into());
        self.error_banner = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            match client.call("auth.openBrowserLogin", json!({}), Duration::from_secs(300)) {
                Ok(_) => {
                    let auth = client
                        .call("auth.getStatus", json!({}), Duration::from_secs(14))
                        .unwrap_or_else(|_| json!({"loggedIn": false}));
                    let _ = tx.send(WorkerMsg::AuthUpdated(auth));
                }
                Err(e) => {
                    let _ = tx.send(WorkerMsg::Error(format!("Sign-in failed: {e}")));
                }
            }
        });
    }

    fn request_qr_login(&mut self) {
        let Some(client) = self.bridge.clone() else {
            return;
        };
        self.busy_label = Some("Loading QR...".into());
        self.error_banner = None;
        self.qr_scan_status = "loading".into();
        let tx = self.tx.clone();
        thread::spawn(move || {
            match client.call("auth.getQrCode", json!({}), Duration::from_secs(18)) {
                Ok(res) => {
                    let data = &res["data"];
                    let token = data["token"].as_str().unwrap_or("").to_string();
                    let client_secret = data["clientSecret"].as_str().unwrap_or("").to_string();
                    let qr_url = data["qrcode_index_url"].as_str().unwrap_or("").to_string();
                    let qr_png_base64 = data["qrPngBase64"]
                        .as_str()
                        .or_else(|| data["qrcode"].as_str().filter(|s| !s.starts_with("http")))
                        .unwrap_or("")
                        .to_string();

                    if token.is_empty() || (qr_url.is_empty() && qr_png_base64.is_empty()) {
                        let _ = tx.send(WorkerMsg::Error(
                            "QR code unavailable. Try Browser Login or Import Session.".into(),
                        ));
                    } else {
                        let _ = tx.send(WorkerMsg::QrReady {
                            qr_url,
                            qr_png_base64,
                            token,
                            client_secret,
                        });
                    }
                }
                Err(e) => {
                    let _ = tx.send(WorkerMsg::Error(format!("QR request failed: {e}")));
                }
            }
        });
    }

    fn poll_qr_if_needed(&mut self) {
        let Some(token) = self.qr_token.clone() else {
            return;
        };
        if self.last_qr_poll.elapsed() < Duration::from_millis(1600) {
            return;
        }
        if self.qr_poll_inflight.swap(true, Ordering::SeqCst) {
            return;
        }
        self.last_qr_poll = Instant::now();
        let Some(client) = self.bridge.clone() else {
            self.qr_poll_inflight.store(false, Ordering::SeqCst);
            return;
        };
        let secret = self.qr_client_secret.clone();
        let inflight = Arc::clone(&self.qr_poll_inflight);
        let tx = self.tx.clone();

        thread::spawn(move || {
            if let Ok(res) = client.call(
                "auth.checkQrConnect",
                json!({ "token": token, "clientSecret": secret }),
                Duration::from_secs(12),
            ) {
                let status = res["data"]["status"].as_str().unwrap_or("new").to_string();
                let auth = if status == "confirmed" {
                    if res["auth"].is_object() {
                        Some(res["auth"].clone())
                    } else {
                        client
                            .call("auth.getStatus", json!({}), Duration::from_secs(12))
                            .ok()
                    }
                } else {
                    None
                };
                let _ = tx.send(WorkerMsg::QrPollState { status, auth });
            }
            inflight.store(false, Ordering::SeqCst);
        });
    }

    fn logout_account(&mut self) {
        self.logged_in = false;
        self.uid.clear();
        self.nickname.clear();
        self.profile.last_nickname.clear();
        self.profile.last_uid.clear();
        self.boost_cards.clear();
        self.boost_cards_fetched_session = false;
        self.clear_active_boost();
        self.save_profile();

        let Some(client) = self.bridge.clone() else {
            return;
        };
        self.busy_label = Some("Signing out...".into());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = client.call("auth.logout", json!({}), Duration::from_secs(10));
            let _ = tx.send(WorkerMsg::AuthUpdated(json!({
                "loggedIn": false,
                "uid": "",
                "nickname": ""
            })));
        });
    }

    fn spawn_native_media_picker(&self, for_edit_layer_id: Option<String>) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let ps_cmd = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Media (*.mp4;*.mkv;*.mov;*.webm;*.flv;*.gif;*.mp3;*.wav)|*.mp4;*.mkv;*.mov;*.webm;*.flv;*.gif;*.mp3;*.wav|All (*.*)|*.*'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
            let mut cmd = Command::new("powershell");
            studio_core::hide_console_window(&mut cmd);
            if let Ok(out) = cmd
                .args(["-NoProfile", "-NonInteractive", "-Sta", "-Command", ps_cmd])
                .output()
            {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !picked.is_empty() {
                    let _ = tx.send(WorkerMsg::MediaFilePicked {
                        for_edit_layer_id,
                        path: picked,
                    });
                }
            }
        });
    }

    fn spawn_native_slideshow_picker(&self, layer_id: String) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let ps_cmd = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Multiselect = $true; $d.Filter = 'Images (*.png;*.jpg;*.jpeg)|*.png;*.jpg;*.jpeg'; if ($d.ShowDialog() -eq 'OK') { $d.FileNames | ForEach-Object { Write-Output $_ } }";
            let mut cmd = Command::new("powershell");
            studio_core::hide_console_window(&mut cmd);
            if let Ok(out) = cmd
                .args(["-NoProfile", "-NonInteractive", "-Sta", "-Command", ps_cmd])
                .output()
            {
                let paths: Vec<String> = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect();
                if !paths.is_empty() {
                    let _ = tx.send(WorkerMsg::SlideshowImagesPicked { layer_id, paths });
                }
            }
        });
    }

    fn spawn_native_lut_picker(&self, layer_id: String, filter_id: String) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let ps_cmd = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'LUT (*.cube;*.png)|*.cube;*.png|All (*.*)|*.*'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
            let mut cmd = Command::new("powershell");
            studio_core::hide_console_window(&mut cmd);
            if let Ok(out) = cmd
                .args(["-NoProfile", "-NonInteractive", "-Sta", "-Command", ps_cmd])
                .output()
            {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !picked.is_empty() {
                    let _ = tx.send(WorkerMsg::LutFilePicked {
                        layer_id,
                        filter_id,
                        path: picked,
                    });
                }
            }
        });
    }

    fn spawn_native_record_folder_picker(&self) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let ps_cmd = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.FolderBrowserDialog; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.SelectedPath }";
            let mut cmd = Command::new("powershell");
            studio_core::hide_console_window(&mut cmd);
            if let Ok(out) = cmd
                .args(["-NoProfile", "-NonInteractive", "-Sta", "-Command", ps_cmd])
                .output()
            {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !picked.is_empty() {
                    let _ = tx.send(WorkerMsg::RecordFolderPicked(picked));
                }
            }
        });
    }

    fn spawn_native_image_picker(&self, for_edit_layer_id: Option<String>) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let ps_cmd = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Images (*.png;*.jpg;*.jpeg)|*.png;*.jpg;*.jpeg'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
            let mut cmd = Command::new("powershell");
            studio_core::hide_console_window(&mut cmd);
            if let Ok(out) = cmd
                .args(["-NoProfile", "-NonInteractive", "-Sta", "-Command", ps_cmd])
                .output()
            {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !picked.is_empty() {
                    let _ = tx.send(WorkerMsg::ImageFilePicked {
                        for_edit_layer_id,
                        path: picked,
                    });
                }
            }
        });
    }

    fn apply_orientation(&mut self, portrait: bool) {
        if self.profile.is_portrait == portrait {
            return;
        }
        self.profile.is_portrait = portrait;
        let short = self.profile.width.min(self.profile.height);
        let long = self.profile.width.max(self.profile.height);
        if portrait {
            self.profile.width = short;
            self.profile.height = long;
        } else {
            self.profile.width = long;
            self.profile.height = short;
        }
        let cw = self.profile.width as f32;
        let ch = self.profile.height as f32;
        for scene in &mut self.profile.scenes {
            for layer in &mut scene.layers {
                if layer.kind == LayerKind::Monitor || layer.kind == LayerKind::Game {
                    layer.apply_default_framing(cw, ch);
                }
            }
        }
        // Canvas size is not part of undo, so a refit must not be undone on its own.
        self.history_rebase();
        self.mark_scene_dirty();
    }

    fn apply_speedtest_recommendation(&mut self) {
        let bps = self.profile.probe_upload_mbps * 1_000_000.0;
        match recommend_profile(bps, self.profile.is_portrait) {
            Ok(prof) => {
                self.profile.width = prof.width;
                self.profile.height = prof.height;
                self.profile.fps = prof.fps;
                self.profile.bitrate_kbps = prof.bitrate_kbps;
                self.mark_scene_dirty();
            }
            Err(e) => {
                self.error_banner = Some(e);
            }
        }
    }

    fn start_live_broadcast(&mut self) {
        let Some(client) = self.bridge.clone() else {
            self.error_banner = Some("Studio is still starting.".into());
            return;
        };
        if !self.logged_in {
            self.show_account_modal = true;
            self.error_banner = Some("Sign in before going live.".into());
            return;
        }
        if self.active_scene().layers.is_empty() {
            self.error_banner = Some("Add a source before going live.".into());
            return;
        }

        self.save_profile();

        let title = self.profile.room_title.clone();
        let game_tag_id = self.profile.game_tag_id.trim().to_string();
        let is_game_topic = self.profile.is_game_topic;
        let is_portrait = self.profile.is_portrait;
        let width = self.profile.width;
        let height = self.profile.height;
        let fps = self.profile.fps;
        let bitrate_kbps = self.profile.bitrate_kbps;
        let audio_bitrate_kbps = self.profile.audio_bitrate_kbps;
        let video_codec_name = self.profile.video_codec_name.clone();
        let preview_enabled = self.profile.preview_enabled;
        let uid = self.uid.clone();
        let auto_adapt_on = self.profile.auto_adapt_enabled;

        let prog_idx = self.program_scene_idx_safe();
        let prog_scene_id = self
            .profile
            .scenes
            .get(prog_idx)
            .map(|s| s.id.clone())
            .unwrap_or_else(|| format!("scene_{prog_idx}"));
        let transition_json = self.transition_bridge_json();
        let flat_live_layers = flatten_scene_layers(&self.profile.scenes, prog_idx);
        let layers_json: Vec<Value> = flat_live_layers
            .iter()
            .map(ObsLayer::to_bridge_json)
            .collect();
        let audios_json: Vec<Value> = self
            .profile
            .audio_channels
            .iter()
            .map(ObsAudioChannel::to_bridge_json)
            .collect();

        self.clear_active_boost();
        let active_boost_shared = Arc::clone(&self.active_boost_shared);
        let stop_flag = Arc::new(AtomicBool::new(false));
        self.live_stop_flag = Some(Arc::clone(&stop_flag));
        self.busy_label = Some("Connecting...".into());
        self.error_banner = None;

        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Err(e) = client.call(
                "mediasdk.syncObsScene",
                json!({
                    "sceneId": prog_scene_id,
                    "transition": transition_json,
                    "width": width,
                    "height": height,
                    "fps": fps,
                    "previewEnabled": preview_enabled,
                    "layers": layers_json,
                    "audioChannels": audios_json,
                }),
                Duration::from_secs(30),
            ) {
                let _ = tx.send(WorkerMsg::Error(format!("Scene sync failed: {e}")));
                return;
            }

            let room_resp = match client.call(
                "webcast.createRoom",
                build_create_room_params(&title, is_game_topic, &game_tag_id),
                Duration::from_secs(25),
            ) {
                Ok(r) => r,
                Err(e) => {
                    let _ = tx.send(WorkerMsg::Error(format!("Could not create live room: {e}")));
                    return;
                }
            };

            let status_code = room_resp["status_code"].as_i64().unwrap_or(-1);
            if status_code != 0 {
                let prompt = room_resp["data"]["prompts"]
                    .as_str()
                    .or_else(|| room_resp["data"]["message"].as_str())
                    .unwrap_or("Live access required on this account.");
                let _ = tx.send(WorkerMsg::Error(format!(
                    "Live room rejected ({status_code}): {prompt}"
                )));
                return;
            }

            let room_data = &room_resp["data"];
            let room_id = room_data["id_str"].as_str().unwrap_or("").to_string();
            let stream_id = room_data["stream_id_str"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(&room_id)
                .to_string();
            let primary_push = room_data["stream_url"]["push_urls"]
                .as_array()
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let fallback_rtmp = room_data["stream_url"]["rtmp_push_url"]
                .as_str()
                .unwrap_or("")
                .to_string();
            let url_params = room_data["stream_url"]["rtmp_push_url_params"]
                .as_str()
                .unwrap_or("{}")
                .to_string();
            let net_mode = room_data["net_mode"].as_i64().unwrap_or(0) as i32;

            let target_url_for_dns = if !primary_push.is_empty() {
                &primary_push
            } else {
                &fallback_rtmp
            };
            let mut cdn_ips = String::new();
            if let Ok((host, dns_req_json)) = build_http_dns_request(target_url_for_dns, &[])
                && let Ok(dns_resp) = client.call(
                    "webcast.httpDnsSelect",
                    json!({ "requestJson": dns_req_json }),
                    Duration::from_secs(6),
                )
                && let Some(arr) = dns_resp["Result"]["NodeInfos"][&host].as_array()
            {
                let ips: Vec<&str> = arr.iter().filter_map(|item| item["IP"].as_str()).collect();
                cdn_ips = ips.join(";");
            }

            let stream_cfg = match build_start_stream_config(&StartStreamInput {
                stream_id: stream_id.clone(),
                room_id: room_id.clone(),
                uid,
                now_ms: now_unix_ms(),
                primary_push_url: primary_push,
                fallback_rtmp_url: fallback_rtmp,
                rtmp_push_url_params: url_params.clone(),
                bitrate_kbps,
                audio_bitrate_kbps,
                audio_codec_name: "FDK_AAC".into(),
                width,
                height,
                is_game_topic,
                net_mode,
                cdn_ips,
            }) {
                Ok(c) => c,
                Err(e) => {
                    if !room_id.is_empty() {
                        let _ = client.call(
                            "webcast.finishRoom",
                            json!({ "roomId": room_id }),
                            Duration::from_secs(6),
                        );
                    }
                    let _ = tx.send(WorkerMsg::Error(e));
                    return;
                }
            };

            let rtp_token_map = serde_json::from_str::<Value>(&url_params)
                .ok()
                .and_then(|v| {
                    if v["PushBase"]["support_low_latency"]
                        .as_bool()
                        .unwrap_or(false)
                        && !v["PushBase"]["rtp_token_map"].is_null()
                    {
                        Some(v["PushBase"]["rtp_token_map"].to_string())
                    } else {
                        None
                    }
                });

            let mut start_stream_payload = json!({
                "roomId": room_id,
                "width": width,
                "height": height,
                "fps": fps,
                "videoCodecName": video_codec_name,
                "bitrateKbps": bitrate_kbps,
                "audioBitrateKbps": audio_bitrate_kbps,
                "isPortrait": is_portrait,
                "isGameTopic": is_game_topic,
                "streamConfig": stream_cfg,
            });
            if let Some(rtp_map) = rtp_token_map {
                start_stream_payload["rtpTokenMap"] = Value::String(rtp_map);
            }

            let start_resp = match client.call(
                "mediasdk.startStream",
                start_stream_payload.clone(),
                Duration::from_secs(25),
            ) {
                Ok(v) => v,
                Err(e) => {
                    if !room_id.is_empty() {
                        let _ = client.call(
                            "webcast.finishRoom",
                            json!({ "roomId": room_id }),
                            Duration::from_secs(6),
                        );
                    }
                    let _ = tx.send(WorkerMsg::Error(format!("Could not start stream: {e}")));
                    return;
                }
            };
            optimize_bridge_response_pids(&start_resp);

            let _ = tx.send(WorkerMsg::LiveStarted {
                room_id: room_id.clone(),
                stream_id: stream_id.clone(),
            });

            let mut cur_w = width;
            let mut cur_h = height;
            let mut cur_fps = fps;
            let mut cur_br = bitrate_kbps;
            let mut adapt_stress_streak: u32 = 0;
            let mut last_reconfig_at = Instant::now() - Duration::from_secs(60);
            let mut last_ping_at = Instant::now() - Duration::from_secs(10);
            let mut last_resync_at = Instant::now() - Duration::from_secs(60);
            let mut sync_monitor = StreamSyncMonitor::default();

            while !stop_flag.load(Ordering::SeqCst) && client.is_connected() {
                thread::sleep(Duration::from_secs(3));
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }

                if last_ping_at.elapsed() >= Duration::from_secs(5) {
                    last_ping_at = Instant::now();
                    let t0 = now_unix_ms();
                    let ping_res = client.call(
                        "webcast.pingAnchor",
                        json!({ "roomId": room_id, "streamId": stream_id, "status": 2 }),
                        Duration::from_secs(8),
                    );
                    let t1 = now_unix_ms();
                    let _clock_diff = ping_res
                        .ok()
                        .and_then(|r| r["extra"]["now"].as_i64())
                        .and_then(|srv_now| compute_clock_offset_ms(t0, t1, srv_now).ok())
                        .unwrap_or(0);
                }

                if let Ok(stats) = client.call(
                    "mediasdk.getStats",
                    json!({ "streamId": stream_id }),
                    Duration::from_secs(6),
                ) {
                    let is_streaming_now = stats["isStreaming"].as_bool().unwrap_or(true);
                    let last_err = stats["lastStreamError"]
                        .as_str()
                        .map(str::trim)
                        .unwrap_or("");
                    let rtmp = &stats["rtmp"];
                    let perf = &stats["perf"];
                    let send_br = rtmp["sendBitrate"].as_f64().unwrap_or(0.0);
                    let enc_fps = rtmp["videoEncFps"].as_f64().unwrap_or(0.0);
                    let drops = parse_json_i64(&rtmp["totalDrops"]).max(0);
                    let delay_ms = parse_json_i64(&rtmp["packageDelayMs"]).max(0);

                    match sync_monitor.evaluate(
                        is_streaming_now,
                        delay_ms,
                        send_br,
                        enc_fps,
                        last_resync_at.elapsed().as_secs(),
                        last_err,
                    ) {
                        StreamSyncAction::SetAbrOffset(offset) => {
                            let _ = client.call(
                                "mediasdk.setAbrConfig",
                                json!({ "streamId": stream_id, "offset": offset }),
                                Duration::from_secs(4),
                            );
                        }
                        StreamSyncAction::ResyncStream { reason, .. } => {
                            let _ = tx.send(WorkerMsg::StreamSyncState(Some(format!(
                                "Syncing ({reason})..."
                            ))));
                            let _ = client.call(
                                "mediasdk.stopStream",
                                json!({ "streamId": stream_id }),
                                Duration::from_secs(6),
                            );
                            thread::sleep(Duration::from_millis(350));
                            if stop_flag.load(Ordering::SeqCst) {
                                let _ = tx.send(WorkerMsg::StreamSyncState(None));
                                break;
                            }
                            let mut retry_payload = start_stream_payload.clone();
                            retry_payload["width"] = json!(cur_w);
                            retry_payload["height"] = json!(cur_h);
                            retry_payload["fps"] = json!(cur_fps);
                            retry_payload["bitrateKbps"] = json!(cur_br);
                            match client.call(
                                "mediasdk.startStream",
                                retry_payload,
                                Duration::from_secs(20),
                            ) {
                                Ok(resp) => {
                                    optimize_bridge_response_pids(&resp);
                                    sync_monitor.record_resync_attempt(true);
                                    last_resync_at = Instant::now();
                                    let _ = tx.send(WorkerMsg::StreamSyncState(None));
                                    continue;
                                }
                                Err(err) => {
                                    sync_monitor.record_resync_attempt(false);
                                    let _ = tx.send(WorkerMsg::StreamSyncState(None));
                                    stop_flag.store(true, Ordering::SeqCst);
                                    let _ = client.call(
                                        "mediasdk.stopStream",
                                        json!({ "streamId": stream_id }),
                                        Duration::from_secs(6),
                                    );
                                    if !room_id.is_empty() {
                                        let _ = client.call(
                                            "webcast.finishRoom",
                                            json!({ "roomId": room_id }),
                                            Duration::from_secs(6),
                                        );
                                    }
                                    let _ = tx.send(WorkerMsg::LiveDropped(format!(
                                        "Auto-sync reconnect failed: {err}"
                                    )));
                                    break;
                                }
                            }
                        }
                        StreamSyncAction::GiveUpDisconnect(drop_err) => {
                            let _ = tx.send(WorkerMsg::StreamSyncState(None));
                            stop_flag.store(true, Ordering::SeqCst);
                            let _ = client.call(
                                "mediasdk.stopStream",
                                json!({ "streamId": stream_id }),
                                Duration::from_secs(6),
                            );
                            if !room_id.is_empty() {
                                let _ = client.call(
                                    "webcast.finishRoom",
                                    json!({ "roomId": room_id }),
                                    Duration::from_secs(6),
                                );
                            }
                            let _ = tx.send(WorkerMsg::LiveDropped(drop_err));
                            break;
                        }
                        StreamSyncAction::None => {}
                    }

                    let cpu_pct = perf["cpuRate"].as_f64().unwrap_or(0.0);
                    let mem_pct = perf["memRate"].as_f64().unwrap_or(0.0);
                    let gpu_pct = perf["gpuRate"].as_f64().unwrap_or(0.0);
                    let fps_ratio = if cur_fps > 0 && enc_fps > 0.0 {
                        (enc_fps / (cur_fps as f64)).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };

                    let mut applied_adapt = None;
                    let genuinely_stressed = is_live_stream_genuinely_stressed(
                        enc_fps, cur_fps, cpu_pct, send_br, cur_br,
                    );
                    if genuinely_stressed {
                        adapt_stress_streak = adapt_stress_streak.saturating_add(1);
                    } else {
                        adapt_stress_streak = 0;
                    }
                    // Require 4 consecutive stressed 3s samples (~12s sustained encoder/CPU/network drop)
                    // plus 45s cooldown so transient 3D shader spikes never recreate the NVENC pipeline.
                    if auto_adapt_on
                        && adapt_stress_streak >= 4
                        && last_reconfig_at.elapsed() >= Duration::from_secs(45)
                        && let Ok(decision) = evaluate_auto_adapt(&LiveHealthMetrics {
                            cpu_usage: cpu_pct / 100.0,
                            memory_usage: mem_pct / 100.0,
                            gpu3d_usage: if enc_fps > 0.5 && enc_fps >= (cur_fps as f64) * 0.82 {
                                0.50
                            } else {
                                gpu_pct / 100.0
                            },
                            render_no_stutter_ratio: fps_ratio,
                            encode_no_stutter_ratio: fps_ratio,
                            push_no_stutter_ratio: if send_br > 0.0 { 1.0 } else { 0.95 },
                            current_width: cur_w,
                            current_height: cur_h,
                            current_fps: cur_fps,
                            current_bitrate_kbps: cur_br,
                            is_portrait,
                        })
                    {
                        if decision.action == "downgrade" {
                            let _ = client.call(
                                "mediasdk.reconfigVideo",
                                json!({
                                    "streamId": stream_id,
                                    "width": decision.width,
                                    "height": decision.height,
                                    "fps": decision.fps,
                                    "reason": decision.reason,
                                    "abrStrategy": decision.abr_strategy,
                                }),
                                Duration::from_secs(8),
                            );
                            cur_w = decision.width;
                            cur_h = decision.height;
                            cur_fps = decision.fps;
                            cur_br = decision.bitrate_kbps;
                            adapt_stress_streak = 0;
                            last_reconfig_at = Instant::now();
                        }
                        applied_adapt = Some(decision);
                    }

                    let _ = tx.send(WorkerMsg::TelemetryTick {
                        send_bitrate_kbps: send_br,
                        enc_fps,
                        total_drops: drops,
                        delay_ms,
                        cpu_percent: cpu_pct,
                        gpu_percent: gpu_pct,
                        adapt: applied_adapt,
                    });
                }

                if !stop_flag.load(Ordering::SeqCst) {
                    let active_task = active_boost_shared.lock().ok().and_then(|g| {
                        g.as_ref().and_then(|h| {
                            if !h.task_id.is_empty() && now_unix_secs() < h.end_time {
                                Some(h.task_id.clone())
                            } else {
                                None
                            }
                        })
                    });
                    if let Some(task_id) = active_task
                        && let Ok(boost_res) = client.call(
                            "webcast.getBoostedUsers",
                            json!({ "roomId": room_id, "taskId": task_id }),
                            Duration::from_secs(6),
                        )
                        && boost_res["ok"].as_bool().unwrap_or(false)
                    {
                        let count = parse_json_i64(&boost_res["boostedUsers"]).max(0);
                        let _ = tx.send(WorkerMsg::BoostedUsersUpdated(count));
                    }
                }
            }
        });
    }

    fn stop_live_broadcast(&mut self) {
        if let Some(flag) = self.live_stop_flag.take() {
            flag.store(true, Ordering::SeqCst);
        }
        let Some(client) = self.bridge.clone() else {
            self.is_live = false;
            return;
        };
        let room_id = self.active_room_id.clone();
        let stream_id = self.active_stream_id.clone();
        self.busy_label = Some("Stopping...".into());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = client.call(
                "mediasdk.stopStream",
                json!({ "streamId": stream_id }),
                Duration::from_secs(10),
            );
            if !room_id.is_empty() {
                let _ = client.call(
                    "webcast.finishRoom",
                    json!({ "roomId": room_id }),
                    Duration::from_secs(10),
                );
            }
            let _ = tx.send(WorkerMsg::LiveStopped);
        });
    }

    fn drain_worker_messages(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::BridgeReady { client, ping, auth } => {
                    self.ttnet_ready = ping["ttnetReady"].as_bool().unwrap_or(false);
                    self.metasec_ready = ping["metaSecReady"].as_bool().unwrap_or(false);
                    self.engine_version = staged_runtime_version(&self.project_root);
                    self.engine_standalone = is_standalone_runtime_ready(&self.project_root);
                    self.engine_bootstrap_open = false;
                    self.bridge = Some(client);
                    if let Some(auth_val) = auth {
                        self.apply_auth_json(&auth_val);
                    }
                    self.fetch_game_tags();
                    if self.logged_in && !self.boost_cards_fetched_session {
                        self.fetch_boost_cards(false);
                    }
                    self.busy_label = Some("Loading devices...".into());
                }
                WorkerMsg::AuthUpdated(auth) => {
                    self.apply_auth_json(&auth);
                    self.busy_label = None;
                    if self.logged_in {
                        self.qr_texture = None;
                        self.qr_token = None;
                        self.qr_scan_status.clear();
                        self.show_account_modal = false;
                        if !self.game_tags_fetched_session {
                            self.fetch_game_tags();
                        }
                        if !self.boost_cards_fetched_session {
                            self.fetch_boost_cards(false);
                        }
                    }
                }
                WorkerMsg::QrReady {
                    qr_url,
                    qr_png_base64,
                    token,
                    client_secret,
                } => {
                    self.busy_label = None;
                    self.qr_texture = if qr_url.starts_with("http") {
                        render_qr_texture(ctx, &qr_url)
                    } else if let Some(png_bytes) = decode_base64_bytes(&qr_png_base64)
                        && let Some(img) = decode_image_bytes_to_color_image(&png_bytes)
                    {
                        Some(ctx.load_texture("tiktok_login_qr_png", img, TextureOptions::LINEAR))
                    } else {
                        None
                    };
                    self.qr_token = Some(token);
                    self.qr_client_secret = client_secret;
                    self.qr_scan_status = "new".into();
                    self.last_qr_poll = Instant::now();
                    self.show_account_modal = true;
                }
                WorkerMsg::QrPollState { status, auth } => {
                    self.qr_scan_status = status.clone();
                    if status == "confirmed" {
                        if let Some(auth_val) = auth {
                            self.apply_auth_json(&auth_val);
                        } else {
                            self.logged_in = true;
                        }
                        self.qr_texture = None;
                        self.qr_token = None;
                        self.show_account_modal = false;
                        self.error_banner = None;
                        if !self.game_tags_fetched_session {
                            self.fetch_game_tags();
                        }
                        if !self.boost_cards_fetched_session {
                            self.fetch_boost_cards(false);
                        }
                    } else if status == "expired" || status == "refuse" {
                        self.qr_token = None;
                    }
                }
                WorkerMsg::HardwareLoaded(cat) => {
                    self.busy_label = None;
                    self.mediasdk_ready = true;
                    self.catalog = *cat;
                    self.populate_defaults_if_first_run();
                    self.trigger_scene_sync();
                }
                WorkerMsg::GameTagsLoaded(tags) => {
                    self.game_tags_fetched_session = true;
                    if !tags.is_empty() {
                        self.profile.cached_game_tags = tags;
                        if !self.profile.game_tag_id.is_empty()
                            && self.profile.game_tag_name.is_empty()
                            && let Some(found) = self
                                .profile
                                .cached_game_tags
                                .iter()
                                .find(|t| t.id == self.profile.game_tag_id)
                        {
                            self.profile.game_tag_name = found.name.clone();
                        }
                        if let Some((exe, title)) = self.pending_game_tag_match.take()
                            && self.profile.game_tag_id.is_empty()
                            && let Some(tag) =
                                match_game_tag(&self.profile.cached_game_tags, &exe, &title)
                        {
                            self.profile.game_tag_id = tag.id.clone();
                            self.profile.game_tag_name = tag.name.clone();
                        }
                        self.save_profile();
                    }
                }
                WorkerMsg::BoostCardsLoaded(cards) => {
                    self.boost_cards_fetched_session = true;
                    self.boost_cards = cards;
                }
                WorkerMsg::BoostCardConsumed { task_id, end_time } => {
                    self.busy_label = None;
                    if self.is_live && !task_id.is_empty() {
                        self.active_boost_task_id = Some(task_id.clone());
                        self.active_boost_end_time = end_time;
                        self.boosted_users = 0;
                        if let Ok(mut guard) = self.active_boost_shared.lock() {
                            *guard = Some(ActiveBoostHandle { task_id, end_time });
                        }
                    }
                    self.fetch_boost_cards(false);
                }
                WorkerMsg::BoostedUsersUpdated(count) => {
                    if self.has_active_boost() {
                        self.boosted_users = count.max(0);
                    }
                }
                WorkerMsg::PreviewFrameReady {
                    scene_gen,
                    image: img,
                } => {
                    if scene_gen != self.preview_scene_gen {
                        continue;
                    }
                    if self.scene_synced_once {
                        self.preview_frames_after_sync =
                            self.preview_frames_after_sync.saturating_add(1);
                    }
                    let tex_opts = if Some((img.width() as u32, img.height() as u32))
                        == self.last_stage_phys_size
                    {
                        TextureOptions::NEAREST
                    } else {
                        TextureOptions::LINEAR
                    };
                    if let Some(tex) = &mut self.preview_texture {
                        tex.set(img, tex_opts);
                    } else {
                        let name = if self.preview_tex_slot == 0 {
                            "obs_live_canvas_0"
                        } else {
                            "obs_live_canvas_1"
                        };
                        self.preview_texture = Some(ctx.load_texture(name, img, tex_opts));
                    }
                    if let Some(tr) = &mut self.active_transition
                        && !tr.target_program
                        && tr.started_at.is_none()
                    {
                        tr.started_at = Some(Instant::now());
                    }
                }
                WorkerMsg::ProgramPreviewFrameReady {
                    scene_gen,
                    image: img,
                } => {
                    if scene_gen != self.program_scene_gen {
                        continue;
                    }
                    if let Some(tex) = &mut self.program_preview_texture {
                        tex.set(img, TextureOptions::LINEAR);
                    } else {
                        let name = if self.program_tex_slot == 0 {
                            "obs_program_canvas_0"
                        } else {
                            "obs_program_canvas_1"
                        };
                        self.program_preview_texture =
                            Some(ctx.load_texture(name, img, TextureOptions::LINEAR));
                    }
                    if let Some(tr) = &mut self.active_transition
                        && tr.target_program
                        && tr.started_at.is_none()
                    {
                        tr.started_at = Some(Instant::now());
                    }
                }
                WorkerMsg::AudioPeaksUpdated(peaks) => {
                    self.audio_peaks = peaks;
                }
                WorkerMsg::MediaFilePicked {
                    for_edit_layer_id,
                    path,
                } => {
                    if let Some(edit_id) = for_edit_layer_id {
                        if let Some(l) = self
                            .active_scene_mut()
                            .layers
                            .iter_mut()
                            .find(|l| l.id == edit_id)
                        {
                            l.media_path = path.clone();
                            l.source_key = path.clone();
                            l.payload = json!({ "path": path });
                            self.mark_scene_dirty();
                        }
                    } else {
                        self.add_source_media_path = path;
                    }
                }
                WorkerMsg::SlideshowImagesPicked { layer_id, paths } => {
                    if let Some(l) = self
                        .active_scene_mut()
                        .layers
                        .iter_mut()
                        .find(|l| l.id == layer_id)
                    {
                        for p in paths {
                            if !l.slideshow_paths.contains(&p) {
                                l.slideshow_paths.push(p);
                            }
                        }
                        if l.image_path.is_empty()
                            && let Some(first) = l.slideshow_paths.first()
                        {
                            l.image_path = first.clone();
                            if let Ok((w, h)) = image::image_dimensions(first) {
                                l.source_width = w as f32;
                                l.source_height = h as f32;
                            }
                        }
                        self.mark_scene_dirty();
                    }
                }
                WorkerMsg::LutFilePicked {
                    layer_id,
                    filter_id,
                    path,
                } => {
                    if let Some(l) = self
                        .active_scene_mut()
                        .layers
                        .iter_mut()
                        .find(|l| l.id == layer_id)
                        && let Some(flt) = l.filters.iter_mut().find(|f| f.id == filter_id)
                    {
                        flt.lut_path = path;
                        self.mark_scene_dirty();
                    }
                }
                WorkerMsg::RecordFolderPicked(folder) => {
                    self.profile.record_output_dir = folder;
                    self.save_profile();
                }
                WorkerMsg::RecordingStarted {
                    stream_id,
                    output_path,
                } => {
                    self.busy_label = None;
                    self.is_recording = true;
                    self.active_record_stream_id = stream_id;
                    self.record_output_path = output_path;
                    self.record_started_at = Some(Instant::now());
                }
                WorkerMsg::RecordingStopped(saved_path) => {
                    self.busy_label = None;
                    self.is_recording = false;
                    self.active_record_stream_id.clear();
                    self.record_started_at = None;
                    if !saved_path.is_empty() {
                        self.record_output_path = saved_path;
                    }
                }
                WorkerMsg::ImageFilePicked {
                    for_edit_layer_id,
                    path,
                } => {
                    if let Ok(mut guard) = self.local_image_cache.lock() {
                        guard.invalidate_path(&path);
                    }
                    if let Some(edit_id) = for_edit_layer_id {
                        let mut updated_layer = None;
                        for l in &mut self.active_scene_mut().layers {
                            if l.id == edit_id {
                                if let Ok((w, h)) = image::image_dimensions(&path) {
                                    l.source_width = w as f32;
                                    l.source_height = h as f32;
                                }
                                l.image_path = path.clone();
                                updated_layer = Some(l.id.clone());
                                break;
                            }
                        }
                        if updated_layer.is_some() {
                            self.mark_scene_dirty();
                        }
                    } else {
                        self.add_source_image_path = path;
                    }
                }
                WorkerMsg::SceneSynced(synced_layers) => {
                    self.mediasdk_ready = true;
                    self.scene_synced_once = true;
                    self.last_preview_tick = Instant::now()
                        .checked_sub(Duration::from_secs(1))
                        .unwrap_or_else(Instant::now);
                    if !synced_layers.is_empty() {
                        let cw = self.profile.width as f32;
                        let ch = self.profile.height as f32;
                        let scene_idx = self
                            .profile
                            .active_scene_idx
                            .min(self.profile.scenes.len().saturating_sub(1));
                        let baseline_matches_ids = self
                            .history_baseline
                            .scenes
                            .get(scene_idx)
                            .is_some_and(|base| {
                                let cur = &self.profile.scenes[scene_idx];
                                base.layers.len() == cur.layers.len()
                                    && base
                                        .layers
                                        .iter()
                                        .zip(&cur.layers)
                                        .all(|(a, b)| a.id == b.id)
                            });
                        let updated = apply_synced_layer_sizes(
                            &mut self.profile.scenes[scene_idx].layers,
                            &synced_layers,
                            &mut self.pending_auto_frame_layers,
                            cw,
                            ch,
                        );
                        if !updated.is_empty() {
                            for layer in &updated {
                                self.push_single_layer_transform(layer);
                            }
                            if baseline_matches_ids {
                                self.history_rebase();
                            }
                            self.save_profile();
                        }
                    }
                }
                WorkerMsg::LiveStarted { room_id, stream_id } => {
                    self.busy_label = None;
                    self.is_live = true;
                    self.active_room_id = room_id.clone();
                    self.active_stream_id = stream_id;
                    self.live_started_at = Some(Instant::now());
                    self.telemetry_delay_ms = 0;
                    self.stream_sync_status = None;
                    self.health_ticks = 0;
                    self.health_prev_drops = None;
                    self.health_drop_delta = 0;
                    self.avatar_failed.clear();
                    self.live_feed.reset_for_new_room();
                    self.start_live_im_feed(room_id);
                    self.fetch_boost_cards(false);
                }
                WorkerMsg::LiveStopped => {
                    self.busy_label = None;
                    self.is_live = false;
                    self.live_stop_flag = None;
                    self.live_started_at = None;
                    self.active_room_id.clear();
                    self.active_stream_id.clear();
                    self.telemetry_bitrate_kbps = 0.0;
                    self.telemetry_fps = 0.0;
                    self.telemetry_delay_ms = 0;
                    self.stream_sync_status = None;
                    self.stop_live_im_feed();
                    self.clear_active_boost();
                }
                WorkerMsg::LiveDropped(reason) => {
                    self.busy_label = None;
                    self.is_live = false;
                    self.live_stop_flag = None;
                    self.live_started_at = None;
                    self.active_room_id.clear();
                    self.active_stream_id.clear();
                    self.telemetry_bitrate_kbps = 0.0;
                    self.telemetry_fps = 0.0;
                    self.telemetry_delay_ms = 0;
                    self.stream_sync_status = None;
                    self.stop_live_im_feed();
                    self.clear_active_boost();
                    self.error_banner = Some(reason);
                }
                WorkerMsg::StreamSyncState(msg) => {
                    self.stream_sync_status = msg;
                }
                WorkerMsg::ChatSent { content, ok, error } => {
                    self.live_chat_sending = false;
                    if ok {
                        self.live_feed.push_host_chat(
                            &self.nickname,
                            &self.host_avatar_url,
                            &content,
                        );
                    } else if let Some(err) = error {
                        self.error_banner = Some(err);
                    }
                }
                WorkerMsg::AvatarLoaded { url, image } => {
                    self.avatar_pending.remove(&url);
                    if let Some(img) = image {
                        self.avatar_failed.remove(&url);
                        if self.avatar_textures.len() >= 128
                            && let Some(evict_key) = self.avatar_textures.keys().next().cloned()
                        {
                            self.avatar_textures.remove(&evict_key);
                        }
                        let tex_name = format!("live_avatar_{}", self.avatar_textures.len());
                        let tex = ctx.load_texture(tex_name, img, TextureOptions::LINEAR);
                        self.avatar_textures.insert(url, tex);
                    } else {
                        if self.avatar_failed.len() >= 256 {
                            self.avatar_failed.clear();
                        }
                        let prev_tries = self.avatar_failed.get(&url).map_or(0, |(_, n)| *n);
                        self.avatar_failed
                            .insert(url, (Instant::now(), prev_tries.saturating_add(1)));
                    }
                }
                WorkerMsg::TelemetryTick {
                    send_bitrate_kbps,
                    enc_fps,
                    total_drops,
                    delay_ms,
                    cpu_percent,
                    gpu_percent,
                    adapt,
                } => {
                    self.telemetry_bitrate_kbps = send_bitrate_kbps;
                    self.telemetry_fps = enc_fps;
                    self.telemetry_delay_ms = delay_ms;
                    self.health_drop_delta = self
                        .health_prev_drops
                        .map_or(0, |prev| (total_drops - prev).max(0));
                    self.health_prev_drops = Some(total_drops);
                    self.health_ticks = self.health_ticks.saturating_add(1);
                    self.telemetry_drops = total_drops;
                    self.telemetry_cpu_pct = cpu_percent;
                    self.telemetry_gpu_pct = gpu_percent;
                    // Never permanently overwrite the user's saved profile resolution/FPS on a temporary
                    // live Auto-Adapt step so their 1080p@60 profile stays intact for the next stream.
                    let _ = adapt;
                }
                WorkerMsg::EngineNotInstalled => {
                    self.busy_label = None;
                    self.engine_standalone = false;
                    self.engine_bootstrap_open = true;
                    let auto = !self.engine_auto_bootstrap_attempted;
                    self.engine_auto_bootstrap_attempted = true;
                    self.check_engine_updates(auto);
                }
                WorkerMsg::EngineUpdateChecked {
                    result,
                    auto_install,
                } => {
                    self.engine_check_inflight = false;
                    match result {
                        Ok(info) => {
                            let ver = info.latest.version.clone();
                            let rel = info.latest.clone();
                            let avail = info.update_available;
                            self.engine_status_text = if avail {
                                format!("Update available: v{ver}")
                            } else {
                                format!("Up to date (v{ver})")
                            };
                            self.engine_update_info = Some(info);
                            if auto_install && !self.engine_standalone {
                                self.start_engine_cdn_install(rel, ctx);
                            }
                        }
                        Err(e) => {
                            self.engine_status_text = format!("Check failed: {e}");
                        }
                    }
                }
                WorkerMsg::EngineDownloadProgress(prog) => {
                    self.engine_status_text = prog.stage.clone();
                    self.engine_download_progress = Some(prog);
                }
                WorkerMsg::EngineInstallFinished(res) => {
                    self.engine_download_inflight = false;
                    self.engine_download_progress = None;
                    match res {
                        Ok(ver) => {
                            self.engine_version = Some(ver.clone());
                            self.engine_standalone =
                                is_standalone_runtime_ready(&self.project_root);
                            self.engine_bootstrap_open = false;
                            self.engine_update_info = None;
                            self.engine_status_text = format!("Engine v{ver} ready (Standalone)");
                            self.busy_label = Some("Starting engine...".into());
                            if self.win32_window_icons.is_none()
                                && let Some(icon) = load_official_tiktok_icon(&self.project_root)
                            {
                                self.win32_window_icons =
                                    OwnedWin32WindowIcons::load_from_ico(&icon.ico_path);
                                self.win32_icons_applied = false;
                            }
                            Self::spawn_bridge_boot(self.project_root.clone(), self.tx.clone());
                        }
                        Err(err) => {
                            self.engine_status_text = err;
                        }
                    }
                }
                WorkerMsg::Error(err) => {
                    self.busy_label = None;
                    self.error_banner = Some(err);
                }
            }
        }

        if let Some(client) = &self.bridge {
            for (evt, data) in client.drain_events() {
                if evt == "audio.defaultDeviceChanged" {
                    if let Some(id) = data["defaultMicId"].as_str()
                        && !id.is_empty()
                    {
                        self.catalog.default_mic_id = id.to_string();
                        if let Some(name) = data["defaultMicName"].as_str()
                            && !name.is_empty()
                            && !self.catalog.mics.iter().any(|m| m.id == id)
                        {
                            self.catalog.mics.push(AudioCandidate {
                                kind: AudioChannelKind::Mic,
                                id: id.to_string(),
                                label: name.to_string(),
                                payload: json!({ "id": id, "name": name }),
                            });
                        }
                    }
                    if let Some(id) = data["defaultSpeakerId"].as_str()
                        && !id.is_empty()
                    {
                        self.catalog.default_speaker_id = id.to_string();
                        if let Some(name) = data["defaultSpeakerName"].as_str()
                            && !name.is_empty()
                            && !self.catalog.speakers.iter().any(|s| s.id == id)
                        {
                            self.catalog.speakers.push(AudioCandidate {
                                kind: AudioChannelKind::Speaker,
                                id: id.to_string(),
                                label: name.to_string(),
                                payload: json!({ "id": id, "name": name }),
                            });
                        }
                    }
                } else if evt == "im.events" {
                    let host_uid = self.uid.clone();
                    let _ = self.live_feed.ingest_im_events(&data, &host_uid);
                } else if evt == "im.status" {
                    let st = data["state"].as_str().unwrap_or("");
                    self.live_feed.connected = st == "connected";
                    if let Some(tr) = data["transport"].as_str() {
                        self.live_feed.transport = tr.to_string();
                    }
                } else if evt == "mediasdk.layerUpdated" {
                    let layer_id = data["id"].as_str().unwrap_or("").trim();
                    let sw = data["sourceWidth"].as_f64().unwrap_or(0.0) as f32;
                    let sh = data["sourceHeight"].as_f64().unwrap_or(0.0) as f32;
                    if !layer_id.is_empty() && sw >= 16.0 && sh >= 16.0 {
                        let cw = self.profile.width as f32;
                        let ch = self.profile.height as f32;
                        let scene_idx = self
                            .profile
                            .active_scene_idx
                            .min(self.profile.scenes.len().saturating_sub(1));
                        let mut changed_layer: Option<(ObsLayer, bool)> = None;
                        if let Some(scene) = self.profile.scenes.get_mut(scene_idx)
                            && let Some(layer) = scene.layers.iter_mut().find(|l| l.id == layer_id)
                        {
                            let (src_changed, geom_changed) =
                                apply_runtime_layer_resize(layer, sw, sh, cw, ch);
                            if src_changed || geom_changed {
                                changed_layer = Some((layer.clone(), geom_changed));
                            }
                        }
                        if let Some((updated_layer, geom_changed)) = changed_layer {
                            if geom_changed {
                                self.push_single_layer_transform(&updated_layer);
                            }
                            self.save_profile();
                        }
                    }
                }
            }
        }
    }

    fn start_live_im_feed(&self, room_id: String) {
        if room_id.is_empty() {
            return;
        }
        if let Some(client) = self.bridge.clone() {
            thread::spawn(move || {
                let _ = client.call(
                    "im.start",
                    json!({ "roomId": room_id }),
                    Duration::from_secs(10),
                );
            });
        }
    }

    fn stop_live_im_feed(&mut self) {
        self.live_feed.connected = false;
        self.live_feed.transport.clear();
        if let Some(client) = self.bridge.clone() {
            thread::spawn(move || {
                let _ = client.call("im.stop", json!({}), Duration::from_secs(5));
            });
        }
    }

    fn send_live_chat_message(&mut self) {
        if !self.is_live || self.active_room_id.is_empty() || self.live_chat_sending {
            return;
        }
        let content = self.live_chat_draft.trim().to_string();
        if content.is_empty() {
            return;
        }
        let Some(client) = self.bridge.clone() else {
            return;
        };
        let room_id = self.active_room_id.clone();
        self.live_chat_draft.clear();
        self.live_chat_sending = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            match client.call(
                "im.sendChat",
                json!({ "roomId": room_id, "content": content }),
                Duration::from_secs(12),
            ) {
                Ok(v) => {
                    let ok = v["ok"].as_bool().unwrap_or(false);
                    let err = v["error"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .map(str::to_string);
                    let _ = tx.send(WorkerMsg::ChatSent {
                        content,
                        ok,
                        error: err,
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerMsg::ChatSent {
                        content,
                        ok: false,
                        error: Some(e),
                    });
                }
            }
        });
    }

    fn apply_auth_json(&mut self, auth: &Value) {
        let is_logged = auth["loggedIn"].as_bool().unwrap_or(false);
        self.logged_in = is_logged;
        if is_logged {
            let new_uid = auth["uid"].as_str().unwrap_or("").trim().to_string();
            let new_nick = auth["nickname"].as_str().unwrap_or("").trim().to_string();
            let new_avatar = auth["avatarUrl"].as_str().unwrap_or("").trim().to_string();
            if !new_uid.is_empty() {
                self.uid = new_uid;
            }
            if !new_nick.is_empty() {
                self.nickname = new_nick;
            }
            if !new_avatar.is_empty() {
                self.host_avatar_url = new_avatar.clone();
                for item in &mut self.live_feed.items {
                    if item.kind == LiveFeedKind::HostChat && item.avatar_url.is_empty() {
                        item.avatar_url = new_avatar.clone();
                    }
                }
            }
            if self.profile.last_nickname != self.nickname || self.profile.last_uid != self.uid {
                self.profile.last_nickname = self.nickname.clone();
                self.profile.last_uid = self.uid.clone();
                self.save_profile();
            }
        } else {
            self.uid.clear();
            self.nickname.clear();
            self.host_avatar_url.clear();
            self.boost_cards.clear();
            self.boost_cards_fetched_session = false;
            self.clear_active_boost();
            if !self.profile.last_nickname.is_empty() || !self.profile.last_uid.is_empty() {
                self.profile.last_nickname.clear();
                self.profile.last_uid.clear();
                self.save_profile();
            }
        }
    }
}

fn configure_studio_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_CHROME;
    visuals.window_fill = BG_DOCK;
    visuals.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(50, 60, 78));
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(150),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(140),
    };
    visuals.faint_bg_color = BG_SURFACE;
    visuals.extreme_bg_color = BG_INPUT;
    visuals.override_text_color = Some(TEXT_PRIMARY);

    visuals.widgets.noninteractive.bg_fill = BG_DOCK;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(5);

    visuals.widgets.inactive.bg_fill = BG_SURFACE;
    visuals.widgets.inactive.weak_bg_fill = BG_SURFACE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_CONTROL);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 43, 60);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(35, 43, 60);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(76, 94, 128));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);

    visuals.widgets.active.bg_fill = Color32::from_rgb(44, 55, 76);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(44, 55, 76);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, OBS_BLUE_ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(5);

    visuals.widgets.open.bg_fill = Color32::from_rgb(32, 40, 56);
    visuals.widgets.open.weak_bg_fill = Color32::from_rgb(32, 40, 56);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, OBS_BLUE_ACCENT);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.open.corner_radius = CornerRadius::same(5);

    visuals.selection.bg_fill = OBS_BLUE_SELECTED;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    style.spacing.interact_size.y = DOCK_BUTTON_H;
    style.spacing.window_margin = Margin::same(14);
    ctx.set_style(style);
}

/// Renders a cohesive dark studio floating dialog with custom integrated header strip
/// (eliminating default egui gray title bars) and consistent padded body width.
fn show_studio_modal(
    ctx: &egui::Context,
    id: &str,
    title: impl Into<String>,
    icon: Option<ObsIcon>,
    width: f32,
    open: &mut bool,
    add_contents: impl FnOnce(&mut egui::Ui, f32),
) {
    if !*open {
        return;
    }
    let title_str = title.into();
    let screen = ctx.screen_rect();
    let default_pos = Pos2::new(
        (screen.center().x - width * 0.5).max(16.0),
        (screen.center().y - 170.0).max(24.0),
    );
    let mut keep_open = *open;

    egui::Window::new(&title_str)
        .id(Id::new(id))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .movable(true)
        .default_pos(default_pos)
        .fixed_size(Vec2::new(width, 0.0))
        .frame(
            egui::Frame::NONE
                .fill(BG_DOCK)
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(50, 60, 78)))
                .corner_radius(CornerRadius::same(8))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 12],
                    blur: 28,
                    spread: 0,
                    color: Color32::from_black_alpha(155),
                }),
        )
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

            // Integrated studio header bar
            egui::Frame::NONE
                .fill(Color32::from_rgb(24, 30, 42))
                .corner_radius(CornerRadius {
                    nw: 8,
                    ne: 8,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    ui.set_width((width - 28.0).max(160.0));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        if let Some(ic) = icon {
                            let (ic_r, _) =
                                ui.allocate_exact_size(Vec2::splat(19.0), Sense::hover());
                            paint_icon(ui.painter(), ic_r, ic, TEXT_PRIMARY);
                        }
                        ui.label(
                            RichText::new(&title_str)
                                .color(TEXT_PRIMARY)
                                .strong()
                                .size(13.5),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(
                                ui,
                                ObsIcon::Close,
                                26.0,
                                ICON_IDLE,
                                Color32::from_rgb(44, 52, 68),
                                "Close",
                            )
                            .clicked()
                            {
                                keep_open = false;
                            }
                        });
                    });
                });

            // Crisp 1px header hairline
            let line_y = ui.cursor().min.y;
            ui.painter().line_segment(
                [
                    Pos2::new(ui.max_rect().min.x, line_y),
                    Pos2::new(ui.max_rect().max.x, line_y),
                ],
                Stroke::new(1.0_f32, BORDER_SUBTLE),
            );

            // Padded modal body
            let inner_w = (width - 32.0).max(180.0);
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.set_width(inner_w);
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    add_contents(ui, inner_w);
                });
        });

    *open = keep_open;
}

fn modal_footer_sep(ui: &mut egui::Ui, width: f32) {
    ui.add_space(6.0);
    let y = ui.cursor().min.y;
    let x0 = ui.cursor().min.x;
    ui.painter().line_segment(
        [Pos2::new(x0, y), Pos2::new(x0 + width, y)],
        Stroke::new(1.0_f32, BORDER_SUBTLE),
    );
    ui.add_space(10.0);
}

fn modal_primary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let fill = if enabled {
        OBS_BLUE_SELECTED
    } else {
        Color32::from_rgb(36, 44, 62)
    };
    let fg = if enabled { Color32::WHITE } else { TEXT_MUTED };
    ui.add_enabled_ui(enabled, |ui| {
        ui.add_sized(
            [82.0, 28.0],
            egui::Button::new(RichText::new(label).color(fg).strong().size(12.0))
                .fill(fill)
                .stroke(Stroke::new(
                    1.0_f32,
                    if enabled {
                        OBS_BLUE_ACCENT
                    } else {
                        BORDER_SUBTLE
                    },
                ))
                .corner_radius(CornerRadius::same(5)),
        )
    })
    .inner
}

fn modal_secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add_sized(
        [76.0, 28.0],
        egui::Button::new(RichText::new(label).color(TEXT_PRIMARY).size(12.0))
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0_f32, BORDER_CONTROL))
            .corner_radius(CornerRadius::same(5)),
    )
}

struct LiveFeedCardPalette {
    ribbon_top: Color32,
    ribbon_bot: Color32,
    ribbon_tail: Color32,
    frame_outer: Color32,
    frame_corner_dark: Color32,
    ornament: Color32,
    avatar_bg: Color32,
    avatar_fg: Color32,
    role_tag: Option<&'static str>,
}

fn live_feed_card_palette(item: &crate::obs_model::LiveFeedItem) -> LiveFeedCardPalette {
    match item.kind {
        LiveFeedKind::Follow => LiveFeedCardPalette {
            ribbon_top: Color32::from_rgb(146, 212, 34),
            ribbon_bot: Color32::from_rgb(86, 138, 10),
            ribbon_tail: Color32::from_rgb(62, 104, 8),
            frame_outer: Color32::from_rgb(118, 178, 20),
            frame_corner_dark: Color32::from_rgb(76, 122, 12),
            ornament: Color32::from_rgb(140, 208, 32),
            avatar_bg: Color32::from_rgb(28, 48, 20),
            avatar_fg: Color32::from_rgb(224, 252, 168),
            role_tag: Some("FOLLOW"),
        },
        LiveFeedKind::Like => LiveFeedCardPalette {
            ribbon_top: Color32::from_rgb(244, 72, 114),
            ribbon_bot: Color32::from_rgb(180, 24, 66),
            ribbon_tail: Color32::from_rgb(132, 16, 48),
            frame_outer: Color32::from_rgb(218, 44, 88),
            frame_corner_dark: Color32::from_rgb(148, 22, 58),
            ornament: Color32::from_rgb(251, 113, 133),
            avatar_bg: Color32::from_rgb(56, 20, 34),
            avatar_fg: Color32::from_rgb(255, 214, 224),
            role_tag: Some("LIKE"),
        },
        LiveFeedKind::Join => LiveFeedCardPalette {
            ribbon_top: Color32::from_rgb(58, 146, 184),
            ribbon_bot: Color32::from_rgb(30, 88, 122),
            ribbon_tail: Color32::from_rgb(20, 62, 88),
            frame_outer: Color32::from_rgb(46, 118, 154),
            frame_corner_dark: Color32::from_rgb(26, 74, 102),
            ornament: Color32::from_rgb(94, 194, 232),
            avatar_bg: Color32::from_rgb(18, 38, 52),
            avatar_fg: Color32::from_rgb(186, 234, 252),
            role_tag: Some("JOIN"),
        },
        LiveFeedKind::Chat if item.is_follower => LiveFeedCardPalette {
            ribbon_top: Color32::from_rgb(138, 198, 30),
            ribbon_bot: Color32::from_rgb(88, 136, 10),
            ribbon_tail: Color32::from_rgb(64, 102, 8),
            frame_outer: Color32::from_rgb(112, 168, 18),
            frame_corner_dark: Color32::from_rgb(76, 118, 12),
            ornament: Color32::from_rgb(122, 184, 24),
            avatar_bg: Color32::from_rgb(30, 48, 22),
            avatar_fg: Color32::from_rgb(217, 249, 157),
            role_tag: None,
        },
        LiveFeedKind::Gift => LiveFeedCardPalette {
            ribbon_top: Color32::from_rgb(232, 162, 28),
            ribbon_bot: Color32::from_rgb(168, 98, 10),
            ribbon_tail: Color32::from_rgb(124, 70, 6),
            frame_outer: Color32::from_rgb(198, 124, 16),
            frame_corner_dark: Color32::from_rgb(138, 82, 10),
            ornament: Color32::from_rgb(245, 168, 24),
            avatar_bg: Color32::from_rgb(54, 34, 14),
            avatar_fg: Color32::from_rgb(254, 240, 138),
            role_tag: None,
        },
        LiveFeedKind::Share => LiveFeedCardPalette {
            ribbon_top: Color32::from_rgb(36, 174, 206),
            ribbon_bot: Color32::from_rgb(18, 114, 142),
            ribbon_tail: Color32::from_rgb(12, 82, 106),
            frame_outer: Color32::from_rgb(26, 142, 174),
            frame_corner_dark: Color32::from_rgb(16, 94, 120),
            ornament: Color32::from_rgb(56, 189, 248),
            avatar_bg: Color32::from_rgb(16, 42, 56),
            avatar_fg: Color32::from_rgb(186, 230, 253),
            role_tag: Some("SHARE"),
        },
        LiveFeedKind::Subscribe => LiveFeedCardPalette {
            ribbon_top: Color32::from_rgb(148, 98, 250),
            ribbon_bot: Color32::from_rgb(94, 44, 198),
            ribbon_tail: Color32::from_rgb(66, 28, 148),
            frame_outer: Color32::from_rgb(124, 68, 232),
            frame_corner_dark: Color32::from_rgb(80, 38, 168),
            ornament: Color32::from_rgb(167, 139, 250),
            avatar_bg: Color32::from_rgb(38, 22, 68),
            avatar_fg: Color32::from_rgb(233, 213, 255),
            role_tag: Some("SUB"),
        },
        LiveFeedKind::HostChat => LiveFeedCardPalette {
            ribbon_top: Color32::from_rgb(254, 52, 92),
            ribbon_bot: Color32::from_rgb(184, 22, 58),
            ribbon_tail: Color32::from_rgb(134, 14, 42),
            frame_outer: Color32::from_rgb(225, 34, 76),
            frame_corner_dark: Color32::from_rgb(154, 18, 50),
            ornament: Color32::from_rgb(251, 113, 133),
            avatar_bg: Color32::from_rgb(58, 18, 32),
            avatar_fg: Color32::from_rgb(255, 228, 230),
            role_tag: Some("HOST"),
        },
        _ => LiveFeedCardPalette {
            ribbon_top: Color32::from_rgb(80, 84, 92),
            ribbon_bot: Color32::from_rgb(44, 47, 54),
            ribbon_tail: Color32::from_rgb(30, 33, 38),
            frame_outer: Color32::from_rgb(64, 67, 74),
            frame_corner_dark: Color32::from_rgb(44, 46, 52),
            ornament: Color32::from_rgb(96, 102, 114),
            avatar_bg: Color32::from_rgb(42, 47, 58),
            avatar_fg: Color32::from_rgb(226, 232, 240),
            role_tag: None,
        },
    }
}

fn paint_rotated_diamond(painter: &egui::Painter, center: Pos2, r: f32, fill: Color32) {
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y - r),
            Pos2::new(center.x + r, center.y),
            Pos2::new(center.x, center.y + r),
            Pos2::new(center.x - r, center.y),
        ],
        fill,
        Stroke::NONE,
    ));
}

fn paint_faceted_gold_diamond(painter: &egui::Painter, center: Pos2, r: f32) {
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y - r),
            Pos2::new(center.x + r * 0.88, center.y),
            Pos2::new(center.x, center.y + r),
            Pos2::new(center.x - r * 0.88, center.y),
        ],
        Color32::from_rgb(245, 158, 11),
        Stroke::new(0.8_f32, Color32::from_rgb(254, 240, 138)),
    ));
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y - r * 0.92),
            Pos2::new(center.x + r * 0.2, center.y - r * 0.05),
            Pos2::new(center.x - r * 0.78, center.y - r * 0.05),
        ],
        Color32::from_rgb(254, 243, 199),
        Stroke::NONE,
    ));
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y + r * 0.92),
            Pos2::new(center.x + r * 0.78, center.y + r * 0.05),
            Pos2::new(center.x - r * 0.1, center.y + r * 0.05),
        ],
        Color32::from_rgb(180, 83, 9),
        Stroke::NONE,
    ));
}

fn paint_faceted_gem_diamond(painter: &egui::Painter, center: Pos2, r: f32) {
    // Outer indigo-violet facet matching the RPG diamond icon
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y - r),
            Pos2::new(center.x + r * 0.88, center.y),
            Pos2::new(center.x, center.y + r),
            Pos2::new(center.x - r * 0.88, center.y),
        ],
        Color32::from_rgb(108, 116, 236),
        Stroke::new(0.7_f32, Color32::from_rgb(206, 212, 255)),
    ));
    // Upper-left bright specular facet
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y - r * 0.92),
            Pos2::new(center.x + r * 0.2, center.y - r * 0.05),
            Pos2::new(center.x - r * 0.78, center.y - r * 0.05),
        ],
        Color32::from_rgb(186, 196, 255),
        Stroke::NONE,
    ));
    // Lower-right deep sapphire facet
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y + r * 0.92),
            Pos2::new(center.x + r * 0.78, center.y + r * 0.05),
            Pos2::new(center.x - r * 0.1, center.y + r * 0.05),
        ],
        Color32::from_rgb(72, 78, 198),
        Stroke::NONE,
    ));
}

fn paint_faceted_gem_heart(painter: &egui::Painter, center: Pos2, r: f32) {
    let base = Color32::from_rgb(236, 72, 88);
    let hl = Color32::from_rgb(255, 168, 162);
    painter.circle_filled(
        Pos2::new(center.x - r * 0.42, center.y - r * 0.24),
        r * 0.48,
        base,
    );
    painter.circle_filled(
        Pos2::new(center.x + r * 0.42, center.y - r * 0.24),
        r * 0.48,
        base,
    );
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x - r * 0.86, center.y - r * 0.06),
            Pos2::new(center.x + r * 0.86, center.y - r * 0.06),
            Pos2::new(center.x, center.y + r * 0.92),
        ],
        base,
        Stroke::NONE,
    ));
    painter.circle_filled(
        Pos2::new(center.x - r * 0.38, center.y - r * 0.34),
        r * 0.2,
        hl,
    );
}

fn paint_tactical_avatar_frame(
    painter: &egui::Painter,
    av_rect: Rect,
    pin_top_y: f32,
    pal: &LiveFeedCardPalette,
    monogram: &str,
    avatar_tex: Option<&TextureHandle>,
) {
    // Vertical antenna pin + tiny anchor dot directly above the avatar box
    let cx = av_rect.center().x;
    let pin_bot_y = av_rect.min.y - 3.0;
    if pin_bot_y > pin_top_y + 2.0 {
        painter.line_segment(
            [Pos2::new(cx, pin_top_y), Pos2::new(cx, pin_bot_y)],
            Stroke::new(1.2_f32, pal.frame_outer),
        );
        painter.circle_filled(Pos2::new(cx, pin_bot_y), 1.7, pal.ornament);
    }

    // 4 L-shaped tactical corner brackets framing the avatar square
    let b = av_rect.expand(2.8);
    let arm = 6.5_f32;
    let bs = Stroke::new(1.9_f32, pal.frame_outer);
    // Top-left
    painter.line_segment([b.min, Pos2::new(b.min.x + arm, b.min.y)], bs);
    painter.line_segment([b.min, Pos2::new(b.min.x, b.min.y + arm)], bs);
    // Top-right
    let tr = Pos2::new(b.max.x, b.min.y);
    painter.line_segment([tr, Pos2::new(tr.x - arm, tr.y)], bs);
    painter.line_segment([tr, Pos2::new(tr.x, tr.y + arm)], bs);
    // Bottom-left
    let bl = Pos2::new(b.min.x, b.max.y);
    painter.line_segment([bl, Pos2::new(bl.x + arm, bl.y)], bs);
    painter.line_segment([bl, Pos2::new(bl.x, bl.y - arm)], bs);
    // Bottom-right
    painter.line_segment([b.max, Pos2::new(b.max.x - arm, b.max.y)], bs);
    painter.line_segment([b.max, Pos2::new(b.max.x, b.max.y - arm)], bs);

    // Metallic gold outer bezel + real TikTok profile photo (or monogram fallback while loading)
    painter.rect_filled(av_rect, CornerRadius::ZERO, pal.avatar_bg);
    if let Some(tex) = avatar_tex {
        painter.image(
            tex.id(),
            av_rect.shrink(2.2),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        painter.text(
            av_rect.center(),
            egui::Align2::CENTER_CENTER,
            monogram,
            FontId::proportional(13.0),
            pal.avatar_fg,
        );
    }
    painter.rect_stroke(
        av_rect,
        CornerRadius::ZERO,
        Stroke::new(1.7_f32, Color32::from_rgb(206, 166, 56)),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        av_rect.shrink(1.7),
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, Color32::from_rgb(12, 15, 22)),
        StrokeKind::Inside,
    );
}

fn paint_live_feed_row(
    ui: &mut egui::Ui,
    item: &crate::obs_model::LiveFeedItem,
    light_cards: bool,
    avatar_tex: Option<&TextureHandle>,
) {
    let row_w = ui.available_width().max(200.0);

    // Compact system notices only; all user events (Chat, Follow, Like, Join, Gift, Share, Sub, Host)
    // render as full RPG/HUD tactical framed cards with real profile pictures.
    if item.kind == LiveFeedKind::System {
        egui::Frame::new()
            .fill(Color32::from_rgb(20, 24, 34))
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.set_min_width((row_w - 18.0).max(120.0));
                ui.add(
                    egui::Label::new(RichText::new(&item.text).color(TEXT_MUTED).size(10.5)).wrap(),
                );
            });
        return;
    }

    // RPG/HUD Tactical Framed Card (Avatar brackets + overlapping swallowtail ribbon + inner gold frame)
    let pal = live_feed_card_palette(item);
    let body_bg = if light_cards {
        Color32::from_rgb(244, 246, 249)
    } else {
        Color32::from_rgb(20, 24, 33)
    };
    let body_fg = if light_cards {
        Color32::from_rgb(30, 36, 44)
    } else {
        Color32::from_rgb(238, 242, 248)
    };
    let inner_gold = if light_cards {
        Color32::from_rgb(186, 158, 108)
    } else {
        Color32::from_rgb(148, 124, 82)
    };
    let side_break_col = if light_cards {
        Color32::WHITE
    } else {
        Color32::from_rgb(36, 43, 56)
    };

    let body_text = match item.kind {
        LiveFeedKind::Gift => {
            if item.diamonds > 0 {
                format!(
                    "Sent {} x{} ({} diamonds)",
                    item.gift_name, item.count, item.diamonds
                )
            } else {
                format!("Sent {} x{}", item.gift_name, item.count)
            }
        }
        LiveFeedKind::Follow => "New follower! Followed your channel".to_string(),
        LiveFeedKind::Share => "Shared the LIVE stream!".to_string(),
        LiveFeedKind::Like => {
            if item.count > 1 {
                format!("Sent {} likes to the LIVE!", item.count)
            } else {
                "Liked the LIVE stream!".to_string()
            }
        }
        LiveFeedKind::Join => "Joined the LIVE room!".to_string(),
        _ => item.text.clone(),
    };

    let avatar_col_w = 40.0_f32;
    let card_left_offset = avatar_col_w + 6.0;
    let card_w = (row_w - card_left_offset - 2.0).max(148.0);
    let ribbon_h = 20.5_f32;
    let ribbon_above_body = 8.5_f32;
    let text_wrap_w = (card_w - 28.0).max(96.0);

    let text_galley =
        ui.painter()
            .layout(body_text, FontId::proportional(11.5), body_fg, text_wrap_w);
    let body_h = (text_galley.size().y + 24.0).max(38.0);
    let total_h = (ribbon_above_body + body_h + 2.0).max(48.0);

    let (full_rect, _) = ui.allocate_exact_size(Vec2::new(row_w, total_h), Sense::hover());
    let painter = ui.painter();

    // 1. Left tactical avatar frame (28x28) with antenna pin, 4 corner brackets, and real user photo
    let av_size = 28.0_f32;
    let av_x = full_rect.min.x + 4.0;
    let av_y = full_rect.min.y + 9.0;
    let av_rect = Rect::from_min_size(Pos2::new(av_x, av_y), Vec2::splat(av_size));
    let monogram = item
        .username
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    paint_tactical_avatar_frame(
        painter,
        av_rect,
        full_rect.min.y + 1.0,
        &pal,
        &monogram,
        avatar_tex,
    );

    // 2. Message body box with thick themed outer frame, bottom reinforcement bars,
    //    warm gold inner hairline, 4 inner corner diamonds, and left/right midpoint dot-ticks
    let body_rect = Rect::from_min_size(
        Pos2::new(
            full_rect.min.x + card_left_offset,
            full_rect.min.y + ribbon_above_body,
        ),
        Vec2::new(card_w, body_h),
    );
    painter.rect_filled(body_rect, CornerRadius::ZERO, body_bg);
    painter.rect_stroke(
        body_rect,
        CornerRadius::ZERO,
        Stroke::new(2.8_f32, pal.frame_outer),
        StrokeKind::Inside,
    );
    // Dual-tone bottom-left & bottom-right frame accents
    let corner_bar_w = (card_w * 0.14).clamp(16.0, 28.0);
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(body_rect.min.x + 2.5, body_rect.max.y - 4.8),
            Vec2::new(corner_bar_w, 2.4),
        ),
        CornerRadius::ZERO,
        pal.frame_corner_dark,
    );
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(body_rect.max.x - 2.5 - corner_bar_w, body_rect.max.y - 4.8),
            Vec2::new(corner_bar_w, 2.4),
        ),
        CornerRadius::ZERO,
        pal.frame_corner_dark,
    );

    // Inner champagne-gold hairline rectangle
    let inner_rect = body_rect.shrink(5.2);
    painter.rect_stroke(
        inner_rect,
        CornerRadius::ZERO,
        Stroke::new(0.9_f32, inner_gold),
        StrokeKind::Inside,
    );

    // 4 inner corner rotated diamonds
    let d_off = 3.2_f32;
    paint_rotated_diamond(
        painter,
        Pos2::new(inner_rect.max.x - d_off, inner_rect.min.y + d_off),
        2.5,
        pal.ornament,
    );
    paint_rotated_diamond(
        painter,
        Pos2::new(inner_rect.min.x + d_off, inner_rect.max.y - d_off),
        2.5,
        pal.ornament,
    );
    paint_rotated_diamond(
        painter,
        Pos2::new(inner_rect.max.x - d_off, inner_rect.max.y - d_off),
        2.5,
        pal.ornament,
    );

    // Left & right midpoint tick breaks + accent dots
    let mid_y = body_rect.center().y + 2.0;
    painter.line_segment(
        [
            Pos2::new(body_rect.min.x + 1.5, mid_y),
            Pos2::new(inner_rect.min.x + 1.5, mid_y),
        ],
        Stroke::new(1.5_f32, side_break_col),
    );
    painter.circle_filled(Pos2::new(inner_rect.min.x + 3.2, mid_y), 1.6, pal.ornament);
    painter.line_segment(
        [
            Pos2::new(inner_rect.max.x - 1.5, mid_y),
            Pos2::new(body_rect.max.x - 1.5, mid_y),
        ],
        Stroke::new(1.5_f32, side_break_col),
    );
    painter.circle_filled(Pos2::new(inner_rect.max.x - 3.2, mid_y), 1.6, pal.ornament);

    // 3. Wrapped message body text
    painter.galley(
        Pos2::new(body_rect.min.x + 14.0, body_rect.min.y + 13.5),
        text_galley,
        body_fg,
    );

    // 4. Overlapping swallowtail header ribbon (username + faceted diamond + heart/tier badge)
    let display_name: String = item
        .username
        .trim()
        .to_uppercase()
        .chars()
        .take(18)
        .collect();
    let name_galley =
        painter.layout_no_wrap(display_name, FontId::proportional(10.5), Color32::WHITE);

    let gem_val = if item.diamonds > 0 {
        Some(item.diamonds)
    } else if item.badge_level > 0 {
        Some(item.badge_level as u64)
    } else {
        None
    };
    let gem_galley = gem_val.map(|v| {
        painter.layout_no_wrap(
            v.to_string(),
            FontId::proportional(10.0),
            Color32::from_rgb(232, 238, 248),
        )
    });

    let heart_label = if !item.fan_tier.is_empty() {
        Some(item.fan_tier.clone())
    } else if item.kind == LiveFeedKind::Follow {
        Some("NEW".to_string())
    } else if item.kind == LiveFeedKind::Like {
        Some(format!("x{}", item.count.max(1)))
    } else if item.kind == LiveFeedKind::Subscribe {
        Some(format!("{}M", item.count.max(1)))
    } else {
        None
    };
    let heart_galley = heart_label.map(|t| {
        painter.layout_no_wrap(
            t,
            FontId::proportional(10.0),
            Color32::from_rgb(245, 248, 235),
        )
    });

    let combo_galley = if item.kind == LiveFeedKind::Gift {
        Some(painter.layout_no_wrap(
            format!("x{}", item.count),
            FontId::proportional(10.5),
            Color32::from_rgb(255, 251, 235),
        ))
    } else {
        pal.role_tag.filter(|_| heart_galley.is_none()).map(|tag| {
            painter.layout_no_wrap(
                tag.to_string(),
                FontId::proportional(9.0),
                Color32::from_rgb(240, 245, 255),
            )
        })
    };

    let mut content_w = 10.0 + name_galley.size().x + 10.0;
    if let Some(ref g) = gem_galley {
        content_w += 15.0 + g.size().x + 6.0;
    }
    if let Some(ref h) = heart_galley {
        content_w += 15.0 + h.size().x + 5.0;
    }
    if let Some(ref c) = combo_galley {
        content_w += c.size().x + 8.0;
    }

    let ribbon_x0 = body_rect.min.x + 7.0;
    let max_ribbon_w = (card_w - 6.0).max(100.0);
    let ribbon_w = content_w.clamp((card_w * 0.52).min(max_ribbon_w), max_ribbon_w);
    let ribbon_rect = Rect::from_min_size(
        Pos2::new(ribbon_x0, full_rect.min.y),
        Vec2::new(ribbon_w, ribbon_h),
    );

    // Swallowtail ribbon tail on the left + dark fold crease triangle beneath
    let tail_x = ribbon_rect.min.x - 6.5;
    let tail_top = ribbon_rect.min.y + 1.5;
    let tail_bot = ribbon_rect.max.y + 2.5;
    let tail_mid = (tail_top + tail_bot) * 0.5;
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(tail_x, tail_top),
            Pos2::new(ribbon_rect.min.x + 1.0, tail_top),
            Pos2::new(ribbon_rect.min.x + 1.0, tail_mid),
            Pos2::new(tail_x + 3.0, tail_mid),
        ],
        pal.ribbon_tail,
        Stroke::NONE,
    ));
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(tail_x + 3.0, tail_mid),
            Pos2::new(ribbon_rect.min.x + 1.0, tail_mid),
            Pos2::new(ribbon_rect.min.x + 1.0, tail_bot),
            Pos2::new(tail_x, tail_bot),
        ],
        pal.ribbon_tail,
        Stroke::NONE,
    ));
    // Dark fold crease triangle under ribbon left corner
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(ribbon_rect.min.x, ribbon_rect.max.y),
            Pos2::new(ribbon_rect.min.x + 5.5, ribbon_rect.max.y),
            Pos2::new(ribbon_rect.min.x + 5.5, ribbon_rect.max.y + 4.5),
        ],
        Color32::from_rgba_unmultiplied(8, 10, 14, 210),
        Stroke::NONE,
    ));

    // Drop shadow beneath ribbon onto card body
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(ribbon_rect.min.x + 1.0, ribbon_rect.max.y),
            Vec2::new(ribbon_rect.width(), 2.2),
        ),
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(0, 0, 0, 85),
    );

    // 2-band shaded ribbon body (upper specular band + lower rich base)
    let split_y = ribbon_rect.min.y + ribbon_h * 0.48;
    painter.rect_filled(
        Rect::from_min_max(ribbon_rect.min, Pos2::new(ribbon_rect.max.x, split_y)),
        CornerRadius::ZERO,
        pal.ribbon_top,
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(ribbon_rect.min.x, split_y), ribbon_rect.max),
        CornerRadius::ZERO,
        pal.ribbon_bot,
    );

    // Paint ribbon contents (clipped safely to ribbon_rect)
    let r_painter = painter.with_clip_rect(ribbon_rect);
    let mut cx = ribbon_rect.min.x + 9.0;
    let cy = ribbon_rect.center().y;
    let name_y = cy - name_galley.size().y * 0.5;
    let name_w = name_galley.size().x;
    r_painter.galley(Pos2::new(cx, name_y), name_galley, Color32::WHITE);
    cx += name_w + 8.0;

    if let Some(g) = gem_galley {
        paint_faceted_gem_diamond(&r_painter, Pos2::new(cx + 5.0, cy), 5.4);
        cx += 13.5;
        let gy = cy - g.size().y * 0.5;
        let gw = g.size().x;
        r_painter.galley(Pos2::new(cx, gy), g, Color32::from_rgb(232, 238, 248));
        cx += gw + 7.0;
    }

    if let Some(h) = heart_galley {
        paint_faceted_gem_heart(&r_painter, Pos2::new(cx + 5.0, cy), 5.2);
        cx += 13.5;
        let hy = cy - h.size().y * 0.5;
        let hw = h.size().x;
        r_painter.galley(Pos2::new(cx, hy), h, Color32::from_rgb(245, 248, 235));
        cx += hw + 6.0;
    }

    if let Some(c) = combo_galley {
        let cy_txt = cy - c.size().y * 0.5;
        r_painter.galley(Pos2::new(cx, cy_txt), c, Color32::from_rgb(255, 251, 235));
    }
}

fn render_qr_texture(ctx: &egui::Context, content: &str) -> Option<TextureHandle> {
    let code = QrCode::new(content.as_bytes()).ok()?;
    let width = code.width();
    let quiet = 4usize;
    let scale = 6usize;
    let side = (width + quiet * 2) * scale;
    let mut pixels = vec![Color32::WHITE; side * side];

    for y in 0..width {
        for x in 0..width {
            if code[(x, y)] == qrcode::Color::Dark {
                for dy in 0..scale {
                    for dx in 0..scale {
                        let px = (x + quiet) * scale + dx;
                        let py = (y + quiet) * scale + dy;
                        pixels[py * side + px] = Color32::from_rgb(12, 14, 18);
                    }
                }
            }
        }
    }

    let img = ColorImage {
        size: [side, side],
        pixels,
    };
    Some(ctx.load_texture("tiktok_login_qr", img, TextureOptions::NEAREST))
}

fn paint_status_pill(
    ui: &mut egui::Ui,
    dot_color: Color32,
    bg_color: Color32,
    border_color: Color32,
    text_color: Color32,
    label: &str,
) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_string(), FontId::proportional(11.5), text_color);
    let width = galley.size().x + 24.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(11),
        bg_color,
        Stroke::new(1.0_f32, border_color),
        StrokeKind::Inside,
    );
    painter.circle_filled(
        Pos2::new(rect.min.x + 10.0, rect.center().y),
        3.0,
        dot_color,
    );
    painter.galley(
        Pos2::new(rect.min.x + 17.0, rect.center().y - galley.size().y * 0.5),
        galley,
        text_color,
    );
    resp
}

fn paint_count_pill(ui: &mut egui::Ui, count: usize) {
    let text = count.to_string();
    let galley = ui
        .painter()
        .layout_no_wrap(text, FontId::proportional(11.0), TEXT_SECONDARY);
    let width = (galley.size().x + 12.0).max(22.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(9),
        Color32::from_rgb(27, 33, 44),
        Stroke::new(1.0_f32, BORDER_DOCK),
        StrokeKind::Inside,
    );
    painter.galley(
        Pos2::new(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        TEXT_SECONDARY,
    );
}

fn paint_telemetry_pill(ui: &mut egui::Ui, text: &str, text_col: Color32) {
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_string(), FontId::proportional(11.5), text_col);
    let width = galley.size().x + 14.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(4),
        BG_DOCK,
        Stroke::new(1.0_f32, BORDER_DOCK),
        StrokeKind::Inside,
    );
    painter.galley(
        Pos2::new(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        text_col,
    );
}

fn compact_toggle_pill(ui: &mut egui::Ui, active: bool, label: &str) -> egui::Response {
    let (bg, border, fg) = if active {
        (BG_ROW_SELECTED, BORDER_SELECTED, TEXT_PRIMARY)
    } else {
        (BG_DOCK, BORDER_DOCK, TEXT_MUTED)
    };
    ui.add(
        egui::Button::new(RichText::new(label).color(fg).size(12.0))
            .fill(bg)
            .stroke(Stroke::new(1.0_f32, border))
            .corner_radius(CornerRadius::same(4)),
    )
}

fn text_input_focused(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused())
        .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
}

fn dock_button(ui: &mut egui::Ui, enabled: bool, label: &str) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(label).size(12.0)).min_size(Vec2::new(0.0, DOCK_BUTTON_H)),
    )
}

/// Draws a ring around the widget that holds keyboard focus (Tab navigation).
fn paint_keyboard_focus_ring(ctx: &egui::Context) {
    let Some(id) = ctx.memory(|m| m.focused()) else {
        return;
    };
    if egui::TextEdit::load_state(ctx, id).is_some() {
        return;
    }
    let Some(resp) = ctx.read_response(id) else {
        return;
    };
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        Id::new("keyboard_focus_ring"),
    ));
    painter.rect_stroke(
        resp.rect.expand(1.5),
        CornerRadius::same(5),
        Stroke::new(1.5_f32, TEXT_PRIMARY),
        StrokeKind::Outside,
    );
}

fn layer_menu_items(
    ui: &mut egui::Ui,
    layer: &ObsLayer,
    can_move_up: bool,
    can_move_down: bool,
    has_filter_clipboard: bool,
) -> Option<LayerAction> {
    ui.set_min_width(176.0);
    let is_visual = layer.kind.is_visual_renderable();
    let entries = [
        ("Properties", "", true, LayerAction::Properties),
        ("Filters", "", is_visual, LayerAction::Filters),
        (
            "Copy Filters",
            "",
            is_visual && !layer.filters.is_empty(),
            LayerAction::CopyFilters,
        ),
        (
            "Paste Filters",
            "",
            is_visual && has_filter_clipboard,
            LayerAction::PasteFilters,
        ),
        ("Fit", "", is_visual, LayerAction::Fit),
        ("Fill", "F", is_visual, LayerAction::Fill),
        ("Stretch", "", is_visual, LayerAction::Stretch),
        ("Center", "", is_visual, LayerAction::Center),
        ("Duplicate", "Ctrl+D", true, LayerAction::Duplicate),
        (
            if layer.visible { "Hide" } else { "Show" },
            "H",
            true,
            LayerAction::ToggleVisible,
        ),
        (
            if layer.locked { "Unlock" } else { "Lock" },
            "L",
            true,
            LayerAction::ToggleLock,
        ),
        ("Move Up", "", can_move_up, LayerAction::MoveUp),
        ("Move Down", "", can_move_down, LayerAction::MoveDown),
        ("Remove", "Del", true, LayerAction::Remove),
    ];
    let mut picked = None;
    for (label, shortcut, enabled, action) in entries {
        if matches!(
            action,
            LayerAction::CopyFilters
                | LayerAction::Fit
                | LayerAction::Duplicate
                | LayerAction::MoveUp
                | LayerAction::Remove
        ) {
            ui.separator();
        }
        let btn = egui::Button::new(RichText::new(label).size(12.0))
            .shortcut_text(RichText::new(shortcut).size(11.0).color(TEXT_MUTED))
            .min_size(Vec2::new(0.0, DOCK_BUTTON_H));
        if ui.add_enabled(enabled, btn).clicked() {
            picked = Some(action);
            ui.close_menu();
        }
    }
    picked
}

impl StudioLiteApp {
    fn ui_bottom_status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("obs_status_strip")
            .exact_height(34.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_CHROME)
                    .inner_margin(Margin::symmetric(10, 0))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;

                    // Real runtime status pill (LIVE / Ready / Starting / Offline)
                    let bridge_ok = self.bridge.as_ref().is_some_and(|b| b.is_connected());
                    if self.is_live {
                        let secs = self.live_started_at.map_or(0, |t| t.elapsed().as_secs());
                        let live_lbl = format!(
                            "LIVE {:02}:{:02}:{:02}",
                            secs / 3600,
                            (secs % 3600) / 60,
                            secs % 60
                        );
                        let health = link_health(
                            self.telemetry_bitrate_kbps,
                            self.profile.bitrate_kbps,
                            self.health_drop_delta,
                            self.health_ticks,
                        );
                        let (dot, tip) = match health {
                            LinkHealth::Good => (STATE_EMERALD, "Connection good"),
                            LinkHealth::Fair => (STATE_AMBER, "Connection unstable"),
                            LinkHealth::Poor => (STATE_RED, "Connection poor"),
                            LinkHealth::Unknown => (Color32::WHITE, "Checking connection"),
                        };
                        paint_status_pill(
                            ui,
                            dot,
                            ACCENT_CRIMSON,
                            ACCENT_CRIMSON,
                            Color32::WHITE,
                            &live_lbl,
                        )
                        .on_hover_text(tip);
                    } else if bridge_ok
                        && self.ttnet_ready
                        && self.metasec_ready
                        && self.mediasdk_ready
                    {
                        paint_status_pill(
                            ui,
                            STATE_EMERALD,
                            Color32::from_rgb(17, 34, 28),
                            Color32::from_rgb(26, 58, 46),
                            STATE_EMERALD,
                            "Ready",
                        );
                    } else if self.busy_label.is_some() {
                        paint_status_pill(
                            ui,
                            STATE_AMBER,
                            Color32::from_rgb(36, 29, 16),
                            Color32::from_rgb(66, 51, 24),
                            STATE_AMBER,
                            "Starting",
                        );
                    } else {
                        paint_status_pill(
                            ui,
                            STATE_RED,
                            Color32::from_rgb(38, 19, 24),
                            Color32::from_rgb(72, 32, 40),
                            STATE_RED,
                            "Offline",
                        );
                    }

                    if self.is_recording {
                        let rsecs = self.record_started_at.map_or(0, |t| t.elapsed().as_secs());
                        let rec_lbl = format!(
                            "REC {:02}:{:02}:{:02}",
                            rsecs / 3600,
                            (rsecs % 3600) / 60,
                            rsecs % 60
                        );
                        paint_status_pill(
                            ui,
                            STATE_RED,
                            Color32::from_rgb(56, 18, 22),
                            Color32::from_rgb(120, 32, 38),
                            Color32::from_rgb(254, 202, 202),
                            &rec_lbl,
                        )
                        .on_hover_text(&self.record_output_path);
                    }

                    if let Some(busy) = &self.busy_label {
                        ui.spinner();
                        ui.label(RichText::new(busy).color(TEXT_MUTED).size(11.0));
                    }

                    ui.separator();

                    // Segmented 16:9 | 9:16 Aspect Toggle
                    egui::Frame::new()
                        .fill(BG_STAGE)
                        .stroke(Stroke::new(1.0_f32, BORDER_DOCK))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::same(2))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            ui.spacing_mut().button_padding = Vec2::new(6.0, 1.0);
                            let land_sel = !self.profile.is_portrait;
                            let land_btn = egui::Button::new(
                                RichText::new("16:9").size(11.0).color(if land_sel {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_MUTED
                                }),
                            )
                            .fill(if land_sel {
                                BG_ROW_SELECTED
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(3));
                            if ui
                                .add_enabled(!self.is_live, land_btn)
                                .on_hover_text("Landscape")
                                .clicked()
                            {
                                self.apply_orientation(false);
                            }

                            let port_sel = self.profile.is_portrait;
                            let port_btn = egui::Button::new(
                                RichText::new("9:16").size(11.0).color(if port_sel {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_MUTED
                                }),
                            )
                            .fill(if port_sel {
                                BG_ROW_SELECTED
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(3));
                            if ui
                                .add_enabled(!self.is_live, port_btn)
                                .on_hover_text("Portrait")
                                .clicked()
                            {
                                self.apply_orientation(true);
                            }
                        });

                    if compact_toggle_pill(ui, self.profile.preview_enabled, "Preview")
                        .on_hover_text("Canvas preview")
                        .clicked()
                    {
                        self.profile.preview_enabled = !self.profile.preview_enabled;
                        self.save_profile();
                        if let Some(client) = self.bridge.clone() {
                            let en = self.profile.preview_enabled;
                            thread::spawn(move || {
                                let _ = client.call(
                                    "mediasdk.setPreviewEnabled",
                                    json!({ "enabled": en }),
                                    Duration::from_secs(5),
                                );
                            });
                        }
                    }
                    if compact_toggle_pill(ui, self.show_canvas_grid, "Grid")
                        .on_hover_text("Thirds grid")
                        .clicked()
                    {
                        self.show_canvas_grid = !self.show_canvas_grid;
                    }
                    let eco_on = self.profile.eco_mode;
                    let eco_btn =
                        egui::Button::new(RichText::new("Eco").size(11.5).color(if eco_on {
                            STATE_EMERALD
                        } else {
                            TEXT_SECONDARY
                        }))
                        .fill(if eco_on {
                            Color32::from_rgb(18, 36, 30)
                        } else {
                            BG_CHROME
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if eco_on {
                                Color32::from_rgb(32, 74, 58)
                            } else {
                                BORDER_SUBTLE
                            },
                        ))
                        .corner_radius(CornerRadius::same(4));
                    if ui
                        .add(eco_btn)
                        .on_hover_text("Eco mode: pause preview while live and cap offline preview")
                        .clicked()
                    {
                        self.profile.eco_mode = !self.profile.eco_mode;
                        self.save_profile();
                    }
                    if compact_toggle_pill(ui, self.profile.show_live_feed, "Feed")
                        .on_hover_text("Toggle Live Feed (chat, follows, gifts, shares)")
                        .clicked()
                    {
                        self.profile.show_live_feed = !self.profile.show_live_feed;
                        self.save_profile();
                    }

                    // Right cluster: Settings icon, Account / Sign In, Telemetry pills
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;

                        if icon_button(ui, ObsIcon::Gear, 26.0, ICON_IDLE, BG_ROW_HOVER, "Settings")
                            .clicked()
                        {
                            self.show_settings_modal = true;
                        }

                        if self.logged_in {
                            let handle = format_account_handle(&self.nickname, &self.uid);
                            let acc_btn = egui::Button::new(
                                RichText::new(handle)
                                    .color(TEXT_PRIMARY)
                                    .strong()
                                    .size(11.5),
                            )
                            .fill(Color32::from_rgb(20, 35, 31))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(32, 68, 56)))
                            .min_size(Vec2::new(0.0, 22.0));
                            if ui.add(acc_btn).clicked() {
                                self.show_account_modal = true;
                            }
                        } else if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Sign In")
                                        .color(Color32::WHITE)
                                        .strong()
                                        .size(11.5),
                                )
                                .fill(ACCENT_CRIMSON)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(0.0, 22.0)),
                            )
                            .clicked()
                        {
                            self.show_account_modal = true;
                        }

                        ui.separator();

                        paint_telemetry_pill(
                            ui,
                            &format!("GPU {:.0}%", self.telemetry_gpu_pct),
                            TEXT_SECONDARY,
                        );
                        paint_telemetry_pill(
                            ui,
                            &format!("CPU {:.0}%", self.telemetry_cpu_pct),
                            TEXT_SECONDARY,
                        );
                        let drop_col = if self.telemetry_drops > 0 {
                            STATE_AMBER
                        } else {
                            TEXT_SECONDARY
                        };
                        paint_telemetry_pill(
                            ui,
                            &format!("Drops {}", self.telemetry_drops),
                            drop_col,
                        );
                        let shown_kbps = if self.is_live && self.telemetry_bitrate_kbps > 0.0 {
                            self.telemetry_bitrate_kbps.round() as i32
                        } else {
                            self.profile.bitrate_kbps
                        };
                        paint_telemetry_pill(ui, &format!("{shown_kbps} kbps"), TEXT_SECONDARY);
                        let shown_fps = if self.is_live && self.telemetry_fps > 0.0 {
                            self.telemetry_fps
                        } else {
                            self.profile.fps as f64
                        };
                        paint_telemetry_pill(ui, &format!("{shown_fps:.1} FPS"), TEXT_PRIMARY);
                        if let Some(sync_msg) = &self.stream_sync_status {
                            paint_telemetry_pill(ui, sync_msg, STATE_AMBER);
                        } else if self.is_live && self.telemetry_delay_ms >= 800 {
                            let delay_col = if self.telemetry_delay_ms >= 2500 {
                                STATE_AMBER
                            } else {
                                TEXT_SECONDARY
                            };
                            paint_telemetry_pill(
                                ui,
                                &format!("Delay {:.1}s", self.telemetry_delay_ms as f64 / 1000.0),
                                delay_col,
                            );
                        }
                        if self.has_active_boost() && self.boosted_users > 0 {
                            paint_telemetry_pill(
                                ui,
                                &format!("+{} boosted", self.boosted_users),
                                STATE_EMERALD,
                            );
                        }
                    });
                });
            });
    }

    fn ui_obs_docks(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("obs_docks_panel")
            .resizable(true)
            .default_height(254.0)
            .min_height(220.0)
            .max_height(380.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_CHROME)
                    .inner_margin(Margin::symmetric(8, 6))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                let total_rect = ui.available_rect_before_wrap();
                let gap = 6.0_f32;
                let avail_w = (total_rect.width() - gap * 4.0).max(560.0);
                // Exact 5-dock OBS Studio proportions: Scenes, Sources, Audio Mixer, Scene Transitions, Controls
                let weights: [f32; 5] = [0.145, 0.195, 0.285, 0.155, 0.220];
                let card_h = total_rect.height().max(182.0);
                ui.allocate_space(Vec2::new(total_rect.width(), card_h));

                let mut cursor_x = total_rect.min.x;
                for (col_idx, &wt) in weights.iter().enumerate() {
                    let max_x = if col_idx == 4 {
                        total_rect.max.x
                    } else {
                        cursor_x + (avail_w * wt).floor()
                    };
                    let card_rect = Rect::from_min_max(
                        Pos2::new(cursor_x, total_rect.min.y),
                        Pos2::new(max_x, total_rect.min.y + card_h),
                    );
                    cursor_x = max_x + gap;

                    ui.painter().rect(
                        card_rect,
                        CornerRadius::same(5),
                        BG_DOCK,
                        Stroke::new(1.0_f32, BORDER_DOCK),
                        StrokeKind::Inside,
                    );

                    let inner_rect = card_rect.shrink(8.0);
                    let mut card_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(inner_rect)
                            .layout(Layout::top_down(Align::LEFT)),
                    );
                    match col_idx {
                        0 => self.ui_dock_scenes(&mut card_ui, inner_rect),
                        1 => self.ui_dock_sources(&mut card_ui, inner_rect),
                        2 => self.ui_dock_audio_mixer(&mut card_ui, inner_rect),
                        3 => self.ui_dock_scene_transitions(&mut card_ui, inner_rect),
                        _ => self.ui_dock_controls(&mut card_ui, inner_rect),
                    }
                }
            });
    }

    fn ui_dock_scenes(&mut self, ui: &mut egui::Ui, inner_rect: Rect) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Scenes")
                    .color(TEXT_PRIMARY)
                    .strong()
                    .size(12.5),
            );
        });

        let header_line_y = inner_rect.min.y + 22.0;
        let footer_line_y = (inner_rect.max.y - 32.0).max(header_line_y + 36.0);
        ui.painter().line_segment(
            [
                Pos2::new(inner_rect.min.x, header_line_y),
                Pos2::new(inner_rect.max.x, header_line_y),
            ],
            Stroke::new(1.0_f32, BORDER_SUBTLE),
        );
        ui.painter().line_segment(
            [
                Pos2::new(inner_rect.min.x, footer_line_y),
                Pos2::new(inner_rect.max.x, footer_line_y),
            ],
            Stroke::new(1.0_f32, BORDER_SUBTLE),
        );

        let body_rect = Rect::from_min_max(
            Pos2::new(inner_rect.min.x, header_line_y + 4.0),
            Pos2::new(inner_rect.max.x, footer_line_y - 4.0),
        );
        let mut switch_to = None;
        let mut rename_start = None;
        let mut rename_done = None;
        let mut duplicate_idx = None;
        let mut remove_idx = None;
        let mut move_dir: Option<(usize, isize)> = None;
        let scene_count = self.profile.scenes.len();

        let mut body_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        egui::ScrollArea::vertical()
            .id_salt("obs_scenes_scroll")
            .max_height(body_rect.height())
            .show(&mut body_ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (idx, scene) in self.profile.scenes.iter().enumerate() {
                    let is_active = idx == self.profile.active_scene_idx;
                    let is_program = self.studio_mode && idx == self.program_scene_idx;
                    if self.scene_rename_idx == Some(idx) {
                        let (row_rect, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 24.0),
                            Sense::hover(),
                        );
                        let edit = ui.put(
                            row_rect,
                            egui::TextEdit::singleline(&mut self.scene_rename_buf)
                                .margin(Margin::symmetric(6, 3))
                                .font(FontId::proportional(12.0)),
                        );
                        if self.scene_rename_needs_focus {
                            edit.request_focus();
                            self.scene_rename_needs_focus = false;
                        } else if edit.lost_focus() {
                            let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
                            rename_done = Some((idx, !cancel));
                        }
                        continue;
                    }
                    let (row_rect, resp) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                    let bg = if is_active {
                        OBS_BLUE_SELECTED
                    } else if resp.hovered() {
                        BG_ROW_HOVER
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter()
                        .rect_filled(row_rect, CornerRadius::same(3), bg);
                    if is_program {
                        ui.painter().circle_filled(
                            Pos2::new(row_rect.max.x - 8.0, row_rect.center().y),
                            3.0,
                            ACCENT_CRIMSON,
                        );
                    }
                    ui.painter().text(
                        Pos2::new(row_rect.min.x + 8.0, row_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        &scene.name,
                        FontId::proportional(12.0),
                        if is_active {
                            Color32::WHITE
                        } else {
                            TEXT_SECONDARY
                        },
                    );
                    if resp.double_clicked() {
                        rename_start = Some(idx);
                    } else if resp.clicked() && !is_active {
                        switch_to = Some(idx);
                    }
                    resp.context_menu(|ui| {
                        ui.set_min_width(140.0);
                        if ui.button("Rename").clicked() {
                            rename_start = Some(idx);
                            ui.close_menu();
                        }
                        if ui.button("Duplicate").clicked() {
                            duplicate_idx = Some(idx);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(idx > 0, egui::Button::new("Move Up"))
                            .clicked()
                        {
                            move_dir = Some((idx, -1));
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(idx + 1 < scene_count, egui::Button::new("Move Down"))
                            .clicked()
                        {
                            move_dir = Some((idx, 1));
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(scene_count > 1, egui::Button::new("Remove"))
                            .clicked()
                        {
                            remove_idx = Some(idx);
                            ui.close_menu();
                        }
                    });
                }
            });

        if let Some(new_idx) = switch_to {
            self.switch_scene(new_idx);
        }
        if let Some(idx) = rename_start {
            self.switch_scene(idx);
            self.begin_scene_rename(idx);
        }
        if let Some((idx, apply)) = rename_done {
            let new_name = self.scene_rename_buf.trim().to_string();
            if apply
                && !new_name.is_empty()
                && let Some(scene) = self.profile.scenes.get_mut(idx)
            {
                scene.name = new_name;
                self.save_profile();
            }
            self.scene_rename_idx = None;
        }
        if let Some(idx) = duplicate_idx
            && let Some(src) = self.profile.scenes.get(idx).cloned()
        {
            let mut cloned = src;
            cloned.id = next_unique_id("scene");
            cloned.name = format!("{} Copy", cloned.name);
            for l in &mut cloned.layers {
                l.id = next_unique_id("layer");
            }
            self.profile.scenes.push(cloned);
            self.profile.active_scene_idx = self.profile.scenes.len() - 1;
            self.selected_layer_id = self.active_scene().layers.last().map(|l| l.id.clone());
            self.mark_scene_dirty();
        }
        if let Some((idx, delta)) = move_dir {
            let target = (idx as isize + delta) as usize;
            if move_item(&mut self.profile.scenes, idx, target) {
                if self.profile.active_scene_idx == idx {
                    self.profile.active_scene_idx = target;
                }
                self.save_profile();
            }
        }
        if let Some(idx) = remove_idx {
            self.pending_confirm = Some(ConfirmAction::RemoveScene(idx));
        }

        let footer_rect = Rect::from_min_max(
            Pos2::new(inner_rect.min.x, footer_line_y + 3.0),
            inner_rect.max,
        );
        let mut footer_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(footer_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        footer_ui.spacing_mut().item_spacing.x = 3.0;

        if icon_button(
            &mut footer_ui,
            ObsIcon::Plus,
            26.0,
            TEXT_PRIMARY,
            BG_ROW_HOVER,
            "Add scene",
        )
        .clicked()
        {
            let next_n = self.profile.scenes.len() + 1;
            self.profile.scenes.push(ObsScene {
                id: next_unique_id("scene"),
                name: format!("Scene {next_n}"),
                layers: Vec::new(),
            });
            self.profile.active_scene_idx = self.profile.scenes.len() - 1;
            self.selected_layer_id = None;
            if !self.studio_mode {
                self.program_scene_idx = self.profile.active_scene_idx;
                self.begin_scene_transition(false);
            }
            self.mark_scene_dirty();
        }
        let can_del = self.profile.scenes.len() > 1;
        if icon_button(
            &mut footer_ui,
            ObsIcon::Trash,
            26.0,
            if can_del { ICON_IDLE } else { TEXT_MUTED },
            BG_ROW_HOVER,
            "Remove scene",
        )
        .clicked()
            && can_del
        {
            self.pending_confirm = Some(ConfirmAction::RemoveScene(self.profile.active_scene_idx));
        }
        let cur_idx = self.profile.active_scene_idx;
        if icon_button(
            &mut footer_ui,
            ObsIcon::Up,
            26.0,
            if cur_idx > 0 { ICON_IDLE } else { TEXT_MUTED },
            BG_ROW_HOVER,
            "Move scene up",
        )
        .clicked()
            && cur_idx > 0
            && move_item(&mut self.profile.scenes, cur_idx, cur_idx - 1)
        {
            self.profile.active_scene_idx -= 1;
            self.save_profile();
        }
        let can_down = cur_idx + 1 < self.profile.scenes.len();
        if icon_button(
            &mut footer_ui,
            ObsIcon::Down,
            26.0,
            if can_down { ICON_IDLE } else { TEXT_MUTED },
            BG_ROW_HOVER,
            "Move scene down",
        )
        .clicked()
            && can_down
            && move_item(&mut self.profile.scenes, cur_idx, cur_idx + 1)
        {
            self.profile.active_scene_idx += 1;
            self.save_profile();
        }
    }

    fn ui_dock_sources(&mut self, ui: &mut egui::Ui, inner_rect: Rect) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Sources")
                    .color(TEXT_PRIMARY)
                    .strong()
                    .size(12.5),
            );
        });

        let header_line_y = inner_rect.min.y + 22.0;
        let footer_line_y = (inner_rect.max.y - 32.0).max(header_line_y + 36.0);
        ui.painter().line_segment(
            [
                Pos2::new(inner_rect.min.x, header_line_y),
                Pos2::new(inner_rect.max.x, header_line_y),
            ],
            Stroke::new(1.0_f32, BORDER_SUBTLE),
        );
        ui.painter().line_segment(
            [
                Pos2::new(inner_rect.min.x, footer_line_y),
                Pos2::new(inner_rect.max.x, footer_line_y),
            ],
            Stroke::new(1.0_f32, BORDER_SUBTLE),
        );

        let body_rect = Rect::from_min_max(
            Pos2::new(inner_rect.min.x, header_line_y + 4.0),
            Pos2::new(inner_rect.max.x, footer_line_y - 4.0),
        );
        let mut pending_action: Option<(String, LayerAction)> = None;
        let mut clicked_select_id = None;
        let mut drag_start_id: Option<String> = None;
        let mut drop_slot: Option<usize> = None;
        let mut toggle_group_collapse: Option<String> = None;
        let dragging_id = self.source_row_drag.clone();
        let has_vflt_clip = !self.visual_filter_clipboard.is_empty();

        let mut body_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        egui::ScrollArea::vertical()
            .id_salt("obs_sources_scroll")
            .max_height(body_rect.height())
            .show(&mut body_ui, |ui| {
                let layers = &self.active_scene().layers;
                if layers.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new("No sources").color(TEXT_MUTED).size(12.0));
                    return;
                }
                let collapsed_groups: HashSet<&str> = layers
                    .iter()
                    .filter(|l| l.kind == LayerKind::Group && l.group_collapsed)
                    .map(|l| l.id.as_str())
                    .collect();

                ui.spacing_mut().item_spacing.y = 2.0;
                let len = layers.len();
                let mut row_rects: Vec<Rect> = Vec::with_capacity(len);
                for (pos, layer) in layers.iter().enumerate().rev() {
                    if let Some(gid) = layer.group_id.as_deref()
                        && collapsed_groups.contains(gid)
                    {
                        continue;
                    }
                    let is_sel = self.selected_layer_id.as_deref() == Some(layer.id.as_str());
                    let is_dragged = dragging_id.as_deref() == Some(layer.id.as_str());
                    let (row_rect, row_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 27.0),
                        Sense::click_and_drag(),
                    );
                    row_rects.push(row_rect);
                    let row_fill = if is_sel {
                        OBS_BLUE_SELECTED
                    } else if is_dragged || row_resp.hovered() {
                        BG_ROW_HOVER
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter()
                        .rect_filled(row_rect, CornerRadius::same(3), row_fill);

                    let indent = if layer.group_id.is_some() { 16.0 } else { 0.0 };
                    let icon_col = if is_sel {
                        Color32::WHITE
                    } else if layer.visible {
                        TEXT_PRIMARY
                    } else {
                        TEXT_MUTED
                    };
                    let mut x = row_rect.min.x + 6.0 + indent;

                    if layer.kind == LayerKind::Group {
                        let chev_rect = Rect::from_min_size(
                            Pos2::new(x, row_rect.center().y - 7.0),
                            Vec2::splat(14.0),
                        );
                        let chev_resp =
                            ui.interact(chev_rect, row_resp.id.with("grp_chev"), Sense::click());
                        paint_icon(
                            ui.painter(),
                            chev_rect,
                            if layer.group_collapsed {
                                ObsIcon::ChevronRight
                            } else {
                                ObsIcon::Down
                            },
                            icon_col,
                        );
                        if chev_resp.clicked() {
                            toggle_group_collapse = Some(layer.id.clone());
                        }
                        x += 16.0;
                    }

                    let kind_icon_rect = Rect::from_min_size(
                        Pos2::new(x, row_rect.center().y - 8.75),
                        Vec2::splat(17.5),
                    );
                    let kind_icon_col = if layer.kind == LayerKind::Color {
                        Color32::from_rgba_unmultiplied(
                            layer.color_rgba[0],
                            layer.color_rgba[1],
                            layer.color_rgba[2],
                            255,
                        )
                    } else {
                        icon_col
                    };
                    paint_icon(
                        ui.painter(),
                        kind_icon_rect,
                        ObsIcon::for_layer(layer.kind),
                        kind_icon_col,
                    );
                    x += 23.0;

                    // Right-aligned Eye & Lock vector icon buttons (exact OBS Sources dock)
                    let lock_rect = Rect::from_min_size(
                        Pos2::new(row_rect.max.x - 25.0, row_rect.center().y - 11.5),
                        Vec2::splat(23.0),
                    );
                    let eye_rect = Rect::from_min_size(
                        Pos2::new(row_rect.max.x - 50.0, row_rect.center().y - 11.5),
                        Vec2::splat(23.0),
                    );

                    let name_clip = Rect::from_min_max(
                        Pos2::new(x, row_rect.min.y),
                        Pos2::new((eye_rect.min.x - 4.0).max(x + 12.0), row_rect.max.y),
                    );
                    let name_col = if is_sel {
                        Color32::WHITE
                    } else if layer.visible {
                        TEXT_PRIMARY
                    } else {
                        TEXT_MUTED
                    };
                    let galley = ui.painter().layout_no_wrap(
                        layer_display_name(&layer.name).to_string(),
                        FontId::proportional(12.0),
                        name_col,
                    );
                    ui.painter().with_clip_rect(name_clip).galley(
                        Pos2::new(name_clip.min.x, row_rect.center().y - galley.size().y * 0.5),
                        galley,
                        name_col,
                    );

                    let eye_resp = ui
                        .interact(eye_rect, row_resp.id.with("eye"), Sense::click())
                        .on_hover_text(if layer.visible {
                            "Hide (H)"
                        } else {
                            "Show (H)"
                        });
                    if eye_resp.hovered() {
                        ui.painter()
                            .rect_filled(eye_rect, CornerRadius::same(4), BG_SURFACE);
                    }
                    paint_icon(
                        ui.painter(),
                        eye_rect.shrink(2.2),
                        if layer.visible {
                            ObsIcon::EyeOpen
                        } else {
                            ObsIcon::EyeClosed
                        },
                        if layer.visible {
                            if is_sel { Color32::WHITE } else { TEXT_PRIMARY }
                        } else {
                            TEXT_MUTED
                        },
                    );
                    if eye_resp.clicked() {
                        pending_action = Some((layer.id.clone(), LayerAction::ToggleVisible));
                    }

                    let lock_resp = ui
                        .interact(lock_rect, row_resp.id.with("lock"), Sense::click())
                        .on_hover_text(if layer.locked {
                            "Unlock (L)"
                        } else {
                            "Lock (L)"
                        });
                    if lock_resp.hovered() {
                        ui.painter()
                            .rect_filled(lock_rect, CornerRadius::same(4), BG_SURFACE);
                    }
                    paint_icon(
                        ui.painter(),
                        lock_rect.shrink(2.2),
                        if layer.locked {
                            ObsIcon::LockClosed
                        } else {
                            ObsIcon::LockOpen
                        },
                        if layer.locked {
                            STATE_AMBER
                        } else if is_sel {
                            Color32::from_rgb(218, 228, 246)
                        } else {
                            ICON_IDLE
                        },
                    );
                    if lock_resp.clicked() {
                        pending_action = Some((layer.id.clone(), LayerAction::ToggleLock));
                    }

                    if !eye_resp.clicked() && !lock_resp.clicked() {
                        if row_resp.double_clicked() {
                            pending_action = Some((layer.id.clone(), LayerAction::Properties));
                        } else if row_resp.clicked() || row_resp.secondary_clicked() {
                            clicked_select_id = Some(layer.id.clone());
                        }
                        if row_resp.drag_started() {
                            drag_start_id = Some(layer.id.clone());
                        }
                    }
                    row_resp.context_menu(|ui| {
                        if let Some(action) =
                            layer_menu_items(ui, layer, pos + 1 < len, pos > 0, has_vflt_clip)
                        {
                            pending_action = Some((layer.id.clone(), action));
                        }
                    });
                }

                if dragging_id.is_some()
                    && let Some(p) = ui.ctx().pointer_interact_pos()
                    && let (Some(first), Some(last)) = (row_rects.first(), row_rects.last())
                {
                    let slot = row_rects
                        .iter()
                        .position(|r| p.y < r.center().y)
                        .unwrap_or(row_rects.len());
                    let line_y = if slot < row_rects.len() {
                        row_rects[slot].min.y - 1.5
                    } else {
                        last.max.y + 1.5
                    };
                    ui.painter().line_segment(
                        [
                            Pos2::new(first.min.x, line_y),
                            Pos2::new(first.max.x, line_y),
                        ],
                        Stroke::new(2.0_f32, OBS_BLUE_ACCENT),
                    );
                    drop_slot = Some(slot);
                }
            });

        if let Some(gid) = toggle_group_collapse
            && let Some(g) = self
                .active_scene_mut()
                .layers
                .iter_mut()
                .find(|l| l.id == gid)
        {
            g.group_collapsed = !g.group_collapsed;
            self.save_profile();
        }
        if let Some(id) = clicked_select_id {
            self.selected_layer_id = Some(id);
        }
        if let Some(id) = drag_start_id {
            self.selected_layer_id = Some(id.clone());
            self.source_row_drag = Some(id);
        } else if let Some(drag_id) = dragging_id
            && !ui.input(|i| i.pointer.primary_down())
        {
            self.source_row_drag = None;
            let layers = &mut self.active_scene_mut().layers;
            let len = layers.len();
            if let Some(slot) = drop_slot
                && let Some(from) = layers.iter().position(|l| l.id == drag_id)
            {
                let to = display_slot_to_layer_index(from, slot, len);
                if move_item(layers, from, to) {
                    self.mark_scene_dirty();
                }
            }
        }
        if let Some((id, action)) = pending_action {
            if action != LayerAction::Remove {
                self.selected_layer_id = Some(id.clone());
            }
            self.apply_layer_action(&id, action);
        }

        let footer_rect = Rect::from_min_max(
            Pos2::new(inner_rect.min.x, footer_line_y + 3.0),
            inner_rect.max,
        );
        let mut footer_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(footer_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        footer_ui.spacing_mut().item_spacing.x = 3.0;

        // OBS-style `+` popup menu (Ref Image 3)
        let add_popup_id = Id::new("obs_sources_add_popup");
        let add_resp = icon_button(
            &mut footer_ui,
            ObsIcon::Plus,
            26.0,
            TEXT_PRIMARY,
            BG_ROW_HOVER,
            "Add source",
        );
        if add_resp.clicked() {
            footer_ui.memory_mut(|m| m.toggle_popup(add_popup_id));
        }
        let mut picked_source_choice = None;
        egui::popup_above_or_below_widget(
            &footer_ui,
            add_popup_id,
            &add_resp,
            egui::AboveOrBelow::Above,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                picked_source_choice = sources_add_popup_menu(ui);
            },
        );
        if let Some(choice) = picked_source_choice {
            match choice {
                AddSourceChoice::Layer(LayerKind::Group) => {
                    let grp = ObsLayer {
                        id: next_unique_id("group"),
                        name: format!(
                            "Group {}",
                            self.active_scene()
                                .layers
                                .iter()
                                .filter(|l| l.kind == LayerKind::Group)
                                .count()
                                + 1
                        ),
                        kind: LayerKind::Group,
                        ..ObsLayer::default()
                    };
                    let id = grp.id.clone();
                    self.active_scene_mut().layers.push(grp);
                    self.selected_layer_id = Some(id);
                    self.save_profile();
                }
                AddSourceChoice::Layer(kind) => {
                    self.add_source_kind = kind;
                    self.add_source_idx = 0;
                    self.add_source_name = format!(
                        "{} {}",
                        kind.obs_name(),
                        self.active_scene().layers.len() + 1
                    );
                    if matches!(
                        kind,
                        LayerKind::Monitor
                            | LayerKind::Game
                            | LayerKind::Window
                            | LayerKind::Camera
                    ) {
                        self.refresh_sources_silent();
                    }
                    self.show_add_source_modal = true;
                }
                AddSourceChoice::Audio(kind) => {
                    self.add_audio_kind = kind;
                    self.add_audio_kind_locked = true;
                    self.add_audio_idx = 0;
                    self.add_audio_name = kind.label().to_string();
                    self.refresh_sources_silent();
                    self.show_add_audio_modal = true;
                }
            }
        }

        let sel_id = self
            .selected_layer_id
            .clone()
            .filter(|id| self.active_scene().layers.iter().any(|l| &l.id == id));
        let has_sel = sel_id.is_some();
        let mut footer_action = None;
        if icon_button(
            &mut footer_ui,
            ObsIcon::Trash,
            26.0,
            if has_sel { ICON_IDLE } else { TEXT_MUTED },
            BG_ROW_HOVER,
            "Remove (Del)",
        )
        .clicked()
            && has_sel
        {
            footer_action = Some(LayerAction::Remove);
        }
        if icon_button(
            &mut footer_ui,
            ObsIcon::Gear,
            26.0,
            if has_sel { ICON_IDLE } else { TEXT_MUTED },
            BG_ROW_HOVER,
            "Properties",
        )
        .clicked()
            && has_sel
        {
            footer_action = Some(LayerAction::Properties);
        }
        if icon_button(
            &mut footer_ui,
            ObsIcon::Up,
            26.0,
            if has_sel { ICON_IDLE } else { TEXT_MUTED },
            BG_ROW_HOVER,
            "Move up",
        )
        .clicked()
            && has_sel
        {
            footer_action = Some(LayerAction::MoveUp);
        }
        if icon_button(
            &mut footer_ui,
            ObsIcon::Down,
            26.0,
            if has_sel { ICON_IDLE } else { TEXT_MUTED },
            BG_ROW_HOVER,
            "Move down",
        )
        .clicked()
            && has_sel
        {
            footer_action = Some(LayerAction::MoveDown);
        }
        if let (Some(action), Some(id)) = (footer_action, sel_id) {
            self.apply_layer_action(&id, action);
        }
    }

    fn ui_dock_audio_mixer(&mut self, ui: &mut egui::Ui, inner_rect: Rect) {
        let hidden_count = self
            .profile
            .audio_channels
            .iter()
            .filter(|c| c.hidden)
            .count();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Audio Mixer")
                    .color(TEXT_PRIMARY)
                    .strong()
                    .size(12.5),
            );
            if hidden_count > 0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{hidden_count} hidden"))
                            .color(TEXT_MUTED)
                            .size(10.5),
                    );
                });
            }
        });

        let header_line_y = inner_rect.min.y + 22.0;
        let footer_line_y = (inner_rect.max.y - 32.0).max(header_line_y + 36.0);
        ui.painter().line_segment(
            [
                Pos2::new(inner_rect.min.x, header_line_y),
                Pos2::new(inner_rect.max.x, header_line_y),
            ],
            Stroke::new(1.0_f32, BORDER_SUBTLE),
        );
        ui.painter().line_segment(
            [
                Pos2::new(inner_rect.min.x, footer_line_y),
                Pos2::new(inner_rect.max.x, footer_line_y),
            ],
            Stroke::new(1.0_f32, BORDER_SUBTLE),
        );

        let body_rect = Rect::from_min_max(
            Pos2::new(inner_rect.min.x, header_line_y + 4.0),
            Pos2::new(inner_rect.max.x, footer_line_y - 4.0),
        );
        let mut updated_idx = None;
        let mut menu_action: Option<(usize, AudioMenuAction)> = None;
        let mut rename_done: Option<(String, bool)> = None;
        let has_clip = self.audio_filter_clipboard.is_some();
        let vertical_layout = self.profile.mixer_layout == AudioMixerLayout::Vertical;

        let mut body_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );

        let visible_count = self
            .profile
            .audio_channels
            .iter()
            .filter(|c| !c.hidden)
            .count();

        if visible_count == 0 {
            body_ui.add_space(6.0);
            body_ui.label(
                RichText::new("No active audio")
                    .color(TEXT_MUTED)
                    .size(12.0),
            );
        } else if vertical_layout {
            egui::ScrollArea::horizontal()
                .id_salt("obs_audio_mixer_hscroll")
                .max_height(body_rect.height())
                .show(&mut body_ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let strip_h = (body_rect.height() - 62.0).clamp(52.0, 140.0);
                        for (idx, ch) in self.profile.audio_channels.iter_mut().enumerate() {
                            if ch.hidden {
                                continue;
                            }
                            let peaks = self.audio_peaks.get(&ch.id).copied().unwrap_or([0.0, 0.0]);
                            egui::Frame::new()
                                .fill(Color32::from_rgb(23, 28, 37))
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(Margin::symmetric(6, 5))
                                .show(ui, |ui| {
                                    ui.set_width(72.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&ch.name).color(TEXT_PRIMARY).size(11.0),
                                        )
                                        .truncate(),
                                    );
                                    ui.label(
                                        RichText::new(linear_gain_to_db_label(ch.volume, ch.muted))
                                            .size(10.0)
                                            .color(TEXT_SECONDARY),
                                    );
                                    ui.horizontal(|ui| {
                                        paint_obs_db_meter_vertical(
                                            ui, strip_h, peaks[0], peaks[1], ch.muted,
                                        );
                                        if obs_vertical_fader(
                                            ui,
                                            strip_h,
                                            &mut ch.volume,
                                            ch.muted,
                                            ch.locked,
                                        ) {
                                            updated_idx = Some(idx);
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        let mute_icon = if ch.muted {
                                            ObsIcon::SpeakerMuted
                                        } else {
                                            ObsIcon::SpeakerOn
                                        };
                                        let mute_col =
                                            if ch.muted { STATE_RED } else { TEXT_PRIMARY };
                                        if icon_button(
                                            ui,
                                            mute_icon,
                                            24.0,
                                            mute_col,
                                            BG_ROW_HOVER,
                                            if ch.muted { "Unmute" } else { "Mute" },
                                        )
                                        .clicked()
                                        {
                                            ch.muted = !ch.muted;
                                            updated_idx = Some(idx);
                                        }
                                        let dots_id = Id::new(("aud_v_dots", &ch.id));
                                        let dots_resp = icon_button(
                                            ui,
                                            ObsIcon::DotsVertical,
                                            24.0,
                                            ICON_IDLE,
                                            BG_ROW_HOVER,
                                            "Audio options",
                                        );
                                        if dots_resp.clicked() {
                                            ui.memory_mut(|m| m.toggle_popup(dots_id));
                                        }
                                        egui::popup_above_or_below_widget(
                                            ui,
                                            dots_id,
                                            &dots_resp,
                                            egui::AboveOrBelow::Above,
                                            egui::PopupCloseBehavior::CloseOnClickOutside,
                                            |ui| {
                                                if let Some(act) = audio_dots_menu_items(
                                                    ui,
                                                    ch,
                                                    has_clip,
                                                    hidden_count,
                                                    vertical_layout,
                                                ) {
                                                    menu_action = Some((idx, act));
                                                }
                                            },
                                        );
                                    });
                                });
                        }
                    });
                });
        } else {
            egui::ScrollArea::vertical()
                .id_salt("obs_audio_mixer_scroll")
                .max_height(body_rect.height())
                .show(&mut body_ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let mut rendered_any = false;
                    for (idx, ch) in self.profile.audio_channels.iter_mut().enumerate() {
                        if ch.hidden {
                            continue;
                        }
                        if rendered_any {
                            let sep_y = ui.cursor().min.y + 1.0;
                            ui.painter().line_segment(
                                [
                                    Pos2::new(ui.max_rect().min.x, sep_y),
                                    Pos2::new(ui.max_rect().max.x, sep_y),
                                ],
                                Stroke::new(1.0_f32, BORDER_SUBTLE),
                            );
                            ui.add_space(4.0);
                        }
                        rendered_any = true;
                        let peaks = self.audio_peaks.get(&ch.id).copied().unwrap_or([0.0, 0.0]);
                        let renaming_this = self.audio_rename_id.as_deref() == Some(ch.id.as_str());

                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            // Top row: Channel name left, calibrated dB readout right (Ref Image 1 & 2)
                            ui.horizontal(|ui| {
                                if renaming_this {
                                    let edit = ui.add(
                                        egui::TextEdit::singleline(&mut self.audio_rename_buf)
                                            .desired_width(130.0)
                                            .font(FontId::proportional(11.5)),
                                    );
                                    if self.audio_rename_needs_focus {
                                        edit.request_focus();
                                        self.audio_rename_needs_focus = false;
                                    } else if edit.lost_focus() {
                                        let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
                                        rename_done = Some((ch.id.clone(), !cancel));
                                    }
                                } else {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&ch.name).color(TEXT_PRIMARY).size(11.5),
                                        )
                                        .truncate(),
                                    );
                                    if ch.locked {
                                        ui.label(
                                            RichText::new("[Locked]").color(STATE_AMBER).size(9.5),
                                        );
                                    }
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(linear_gain_to_db_label(ch.volume, ch.muted))
                                            .size(11.0)
                                            .color(TEXT_SECONDARY),
                                    );
                                });
                            });

                            // Meter row: `⋮` icon left + calibrated green/amber/red stereo dB meter with ruler
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let dots_id = Id::new(("aud_h_dots", &ch.id));
                                let dots_resp = icon_button(
                                    ui,
                                    ObsIcon::DotsVertical,
                                    24.0,
                                    ICON_IDLE,
                                    BG_ROW_HOVER,
                                    "Audio options",
                                );
                                if dots_resp.clicked() {
                                    ui.memory_mut(|m| m.toggle_popup(dots_id));
                                }
                                egui::popup_above_or_below_widget(
                                    ui,
                                    dots_id,
                                    &dots_resp,
                                    egui::AboveOrBelow::Above,
                                    egui::PopupCloseBehavior::CloseOnClickOutside,
                                    |ui| {
                                        if let Some(act) = audio_dots_menu_items(
                                            ui,
                                            ch,
                                            has_clip,
                                            hidden_count,
                                            vertical_layout,
                                        ) {
                                            menu_action = Some((idx, act));
                                        }
                                    },
                                );
                                paint_obs_db_meter_horizontal(ui, peaks[0], peaks[1], ch.muted);
                            });

                            // Fader row: Speaker mute button left + OBS blue fader rail
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let mute_icon = if ch.muted {
                                    ObsIcon::SpeakerMuted
                                } else {
                                    ObsIcon::SpeakerOn
                                };
                                let mute_col = if ch.muted { STATE_RED } else { TEXT_PRIMARY };
                                if icon_button(
                                    ui,
                                    mute_icon,
                                    24.0,
                                    mute_col,
                                    BG_ROW_HOVER,
                                    if ch.muted { "Unmute" } else { "Mute" },
                                )
                                .clicked()
                                {
                                    ch.muted = !ch.muted;
                                    updated_idx = Some(idx);
                                }
                                if obs_horizontal_fader(ui, &mut ch.volume, ch.muted, ch.locked) {
                                    updated_idx = Some(idx);
                                }
                            });
                        });
                    }
                });
        }

        if let Some((aid, apply)) = rename_done {
            let trimmed = self.audio_rename_buf.trim().to_string();
            if apply
                && !trimmed.is_empty()
                && let Some(ch) = self.profile.audio_channels.iter_mut().find(|c| c.id == aid)
            {
                ch.name = trimmed;
                self.save_profile();
            }
            self.audio_rename_id = None;
        }
        if let Some(idx) = updated_idx
            && let Some(ch) = self.profile.audio_channels.get(idx).cloned()
        {
            self.push_single_audio_channel(&ch);
            self.save_profile();
        }
        if let Some((idx, act)) = menu_action {
            match act {
                AudioMenuAction::ToggleLockVolume => {
                    if let Some(ch) = self.profile.audio_channels.get_mut(idx) {
                        ch.locked = !ch.locked;
                        self.save_profile();
                    }
                }
                AudioMenuAction::UnhideAll => {
                    for c in &mut self.profile.audio_channels {
                        c.hidden = false;
                    }
                    self.save_profile();
                }
                AudioMenuAction::Hide => {
                    if let Some(ch) = self.profile.audio_channels.get_mut(idx) {
                        ch.hidden = true;
                        self.save_profile();
                    }
                }
                AudioMenuAction::Rename => {
                    if let Some(ch) = self.profile.audio_channels.get(idx) {
                        self.audio_rename_id = Some(ch.id.clone());
                        self.audio_rename_buf = ch.name.clone();
                        self.audio_rename_needs_focus = true;
                    }
                }
                AudioMenuAction::CopyFilters => {
                    if let Some(ch) = self.profile.audio_channels.get(idx) {
                        self.audio_filter_clipboard = Some(ch.copy_filters());
                    }
                }
                AudioMenuAction::PasteFilters => {
                    if let Some(clip) = self.audio_filter_clipboard.clone()
                        && let Some(ch) = self.profile.audio_channels.get_mut(idx)
                    {
                        ch.paste_filters(&clip);
                        let cloned = ch.clone();
                        self.push_single_audio_channel(&cloned);
                        self.save_profile();
                    }
                }
                AudioMenuAction::ToggleVerticalLayout => {
                    self.profile.mixer_layout = match self.profile.mixer_layout {
                        AudioMixerLayout::Horizontal => AudioMixerLayout::Vertical,
                        AudioMixerLayout::Vertical => AudioMixerLayout::Horizontal,
                    };
                    self.save_profile();
                }
                AudioMenuAction::OpenFilters => {
                    if let Some(ch) = self.profile.audio_channels.get(idx) {
                        self.edit_audio_filters_channel_id = Some(ch.id.clone());
                    }
                }
                AudioMenuAction::OpenProperties => {
                    if let Some(ch) = self.profile.audio_channels.get(idx) {
                        self.edit_audio_channel_id = Some(ch.id.clone());
                    }
                }
                AudioMenuAction::OpenAdvancedAudioProperties => {
                    self.show_advanced_audio_modal = true;
                }
                AudioMenuAction::Remove => {
                    if idx < self.profile.audio_channels.len() {
                        self.profile.audio_channels.remove(idx);
                        self.mark_scene_dirty();
                    }
                }
            }
        }

        // Bottom Audio Mixer toolbar: [Gear] Advanced Audio Properties + [⋮] Global Mixer Menu + [+] Add Audio
        let footer_rect = Rect::from_min_max(
            Pos2::new(inner_rect.min.x, footer_line_y + 3.0),
            inner_rect.max,
        );
        let mut footer_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(footer_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        footer_ui.spacing_mut().item_spacing.x = 3.0;
        if icon_button(
            &mut footer_ui,
            ObsIcon::Gear,
            26.0,
            ICON_IDLE,
            BG_ROW_HOVER,
            "Advanced Audio Properties",
        )
        .clicked()
        {
            self.show_advanced_audio_modal = true;
        }
        let global_dots_id = Id::new("obs_mixer_global_menu");
        let global_dots_resp = icon_button(
            &mut footer_ui,
            ObsIcon::DotsVertical,
            26.0,
            ICON_IDLE,
            BG_ROW_HOVER,
            "Mixer options",
        );
        if global_dots_resp.clicked() {
            footer_ui.memory_mut(|m| m.toggle_popup(global_dots_id));
        }
        let mut unhide_all_now = false;
        let mut toggle_vert_now = false;
        let mut open_add_audio_now = false;
        egui::popup_above_or_below_widget(
            &footer_ui,
            global_dots_id,
            &global_dots_resp,
            egui::AboveOrBelow::Above,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_min_width(172.0);
                if ui
                    .add_enabled(hidden_count > 0, egui::Button::new("Unhide All"))
                    .clicked()
                {
                    unhide_all_now = true;
                    ui.close_menu();
                }
                let v_lbl = if vertical_layout {
                    "[x]  Vertical Layout"
                } else {
                    "[ ]  Vertical Layout"
                };
                if ui.button(v_lbl).clicked() {
                    toggle_vert_now = true;
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Add Audio Source...").clicked() {
                    open_add_audio_now = true;
                    ui.close_menu();
                }
            },
        );
        if unhide_all_now {
            for c in &mut self.profile.audio_channels {
                c.hidden = false;
            }
            self.save_profile();
        }
        if toggle_vert_now {
            self.profile.mixer_layout = match self.profile.mixer_layout {
                AudioMixerLayout::Horizontal => AudioMixerLayout::Vertical,
                AudioMixerLayout::Vertical => AudioMixerLayout::Horizontal,
            };
            self.save_profile();
        }
        if open_add_audio_now {
            self.add_audio_kind_locked = false;
            self.add_audio_idx = 0;
            self.add_audio_name = self.add_audio_kind.label().to_string();
            self.show_add_audio_modal = true;
        }
    }

    fn ui_dock_scene_transitions(&mut self, ui: &mut egui::Ui, inner_rect: Rect) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Scene Transitions")
                    .color(TEXT_PRIMARY)
                    .strong()
                    .size(12.5),
            );
        });

        let header_line_y = inner_rect.min.y + 22.0;
        ui.painter().line_segment(
            [
                Pos2::new(inner_rect.min.x, header_line_y),
                Pos2::new(inner_rect.max.x, header_line_y),
            ],
            Stroke::new(1.0_f32, BORDER_SUBTLE),
        );

        let body_rect = Rect::from_min_max(
            Pos2::new(inner_rect.min.x, header_line_y + 6.0),
            inner_rect.max,
        );
        let mut body_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        body_ui.spacing_mut().item_spacing.y = 6.0;
        let w = body_rect.width();

        let mut changed = false;
        egui::ComboBox::from_id_salt("obs_scene_transition_combo")
            .selected_text(self.profile.transition.kind.label())
            .width(w)
            .show_ui(&mut body_ui, |ui| {
                for kind in SceneTransitionKind::ALL {
                    if ui
                        .selectable_value(&mut self.profile.transition.kind, kind, kind.label())
                        .changed()
                    {
                        changed = true;
                    }
                }
            });

        body_ui.horizontal(|ui| {
            ui.label(RichText::new("Duration").color(TEXT_SECONDARY).size(11.5));
            let is_cut = self.profile.transition.kind == SceneTransitionKind::Cut;
            let dur_w = (w - 58.0).max(64.0);
            if ui
                .add_enabled_ui(!is_cut, |ui| {
                    ui.add_sized(
                        [dur_w, 22.0],
                        egui::DragValue::new(&mut self.profile.transition.duration_ms)
                            .range(50..=5000)
                            .speed(25)
                            .suffix(" ms"),
                    )
                })
                .inner
                .changed()
            {
                changed = true;
            }
        });

        if self.profile.transition.kind == SceneTransitionKind::FadeToColor {
            body_ui.horizontal(|ui| {
                ui.label(RichText::new("Color").color(TEXT_SECONDARY).size(11.5));
                if ui
                    .color_edit_button_srgba_unmultiplied(&mut self.profile.transition.color)
                    .changed()
                {
                    changed = true;
                }
            });
        }

        if matches!(
            self.profile.transition.kind,
            SceneTransitionKind::Slide | SceneTransitionKind::Swipe
        ) {
            let dir_labels = ["Left", "Right", "Up", "Down"];
            let cur_dir = dir_labels
                .get(self.profile.transition.direction as usize)
                .copied()
                .unwrap_or("Left");
            body_ui.horizontal(|ui| {
                ui.label(RichText::new("Direction").color(TEXT_SECONDARY).size(11.5));
                egui::ComboBox::from_id_salt("obs_trans_dir_combo")
                    .selected_text(cur_dir)
                    .width((w - 64.0).max(60.0))
                    .show_ui(ui, |ui| {
                        for (i, lbl) in dir_labels.iter().enumerate() {
                            if ui
                                .selectable_value(
                                    &mut self.profile.transition.direction,
                                    i as i32,
                                    *lbl,
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        }
                    });
            });
        }

        if changed {
            self.save_profile();
            self.apply_scene_transition_to_bridge();
        }
    }

    fn ui_dock_controls(&mut self, ui: &mut egui::Ui, inner_rect: Rect) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Controls")
                    .color(TEXT_PRIMARY)
                    .strong()
                    .size(12.5),
            );
        });

        let header_line_y = inner_rect.min.y + 22.0;
        ui.painter().line_segment(
            [
                Pos2::new(inner_rect.min.x, header_line_y),
                Pos2::new(inner_rect.max.x, header_line_y),
            ],
            Stroke::new(1.0_f32, BORDER_SUBTLE),
        );

        let body_rect = Rect::from_min_max(
            Pos2::new(inner_rect.min.x, header_line_y + 6.0),
            inner_rect.max,
        );
        let mut body_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        body_ui.spacing_mut().item_spacing = Vec2::new(4.0, 5.0);
        let w = body_rect.width();
        let row_h = 26.0_f32;
        let pair_gap = 4.0_f32;
        let half_w = ((w - pair_gap) * 0.5).floor().max(48.0);
        let right_half_w = (w - half_w - pair_gap).max(48.0);

        // Row 1 (Ref Image 1): [Start Streaming] | [Manage Broadcast]
        body_ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = pair_gap;
            ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
            if !self.is_live {
                let engine_ready = self.bridge.as_ref().is_some_and(|b| b.is_connected());
                let prog_layers =
                    flatten_scene_layers(&self.profile.scenes, self.program_scene_idx_safe());
                let blocker = go_live_blocker(
                    engine_ready,
                    self.busy_label.is_some(),
                    self.logged_in,
                    &prog_layers,
                );
                let btn = egui::Button::new(
                    RichText::new("Start Streaming")
                        .color(Color32::WHITE)
                        .strong()
                        .size(11.5),
                )
                .fill(ACCENT_CRIMSON)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(4));
                let resp = ui
                    .add_enabled_ui(blocker.is_none(), |ui| ui.add_sized([half_w, row_h], btn))
                    .inner;
                if let Some(reason) = blocker {
                    resp.on_disabled_hover_text(reason);
                } else if resp.clicked() {
                    self.start_live_broadcast();
                }
            } else {
                let btn = egui::Button::new(
                    RichText::new("Stop Streaming")
                        .color(Color32::WHITE)
                        .strong()
                        .size(11.5),
                )
                .fill(Color32::from_rgb(56, 20, 28))
                .stroke(Stroke::new(1.0_f32, ACCENT_CRIMSON))
                .corner_radius(CornerRadius::same(4));
                if ui.add_sized([half_w, row_h], btn).clicked() {
                    self.pending_confirm = Some(ConfirmAction::EndLive);
                }
            }

            if ui
                .add_sized(
                    [right_half_w, row_h],
                    egui::Button::new(RichText::new("Manage Broadcast").size(11.5)),
                )
                .on_hover_text("Stream title, game category, and boost cards")
                .clicked()
            {
                self.show_manage_broadcast_modal = true;
                if !self.game_tags_fetched_session || self.profile.cached_game_tags.is_empty() {
                    self.fetch_game_tags();
                }
                if self.logged_in && !self.boost_cards_fetched_session {
                    self.fetch_boost_cards(false);
                }
            }
        });

        // Row 2 (Ref Image 1): [Start Recording] / [Stop Recording]
        if !self.is_recording {
            let can_rec = self.mediasdk_ready && self.busy_label.is_none();
            if body_ui
                .add_enabled_ui(can_rec, |ui| {
                    ui.add_sized(
                        [w, row_h],
                        egui::Button::new(RichText::new("Start Recording").size(12.0)),
                    )
                })
                .inner
                .on_hover_text("Record local video file")
                .clicked()
            {
                self.start_recording();
            }
        } else {
            let btn = egui::Button::new(
                RichText::new("Stop Recording")
                    .color(Color32::WHITE)
                    .strong()
                    .size(12.0),
            )
            .fill(OBS_BLUE_SELECTED)
            .stroke(Stroke::new(1.0_f32, OBS_BLUE_ACCENT));
            if body_ui
                .add_sized([w, row_h], btn)
                .on_hover_text(&self.record_output_path)
                .clicked()
            {
                self.stop_recording();
            }
        }

        // Row 3 (Ref Image 1): [Studio Mode]
        let studio_btn = if self.studio_mode {
            egui::Button::new(
                RichText::new("Studio Mode")
                    .color(Color32::WHITE)
                    .strong()
                    .size(12.0),
            )
            .fill(OBS_BLUE_SELECTED)
            .stroke(Stroke::new(1.0_f32, OBS_BLUE_ACCENT))
        } else {
            egui::Button::new(RichText::new("Studio Mode").size(12.0))
        };
        if body_ui
            .add_sized([w, row_h], studio_btn)
            .on_hover_text("Dual Preview / Program mode")
            .clicked()
        {
            self.studio_mode = !self.studio_mode;
            if self.studio_mode {
                self.program_scene_idx = self.profile.active_scene_idx;
            } else {
                self.program_scene_idx = self.profile.active_scene_idx;
                self.mark_scene_dirty();
            }
        }

        // Row 4 (Ref Image 1): [Settings]
        if body_ui
            .add_sized(
                [w, row_h],
                egui::Button::new(RichText::new("Settings").size(12.0)),
            )
            .clicked()
        {
            self.show_settings_modal = true;
        }

        // Row 5: compact quick strip [Boost] | [Refresh] | [Account]
        let tri_gap = 4.0_f32;
        let tri_w = ((w - tri_gap * 2.0) / 3.0).floor().max(40.0);
        let tri_last_w = (w - tri_w * 2.0 - tri_gap * 2.0).max(40.0);
        let boost_count = self.boost_cards.len();
        let boost_label = if boost_count > 0 {
            format!("Boost ({boost_count})")
        } else {
            "Boost".to_string()
        };
        let boost_active = self.has_active_boost();

        body_ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tri_gap;
            ui.spacing_mut().button_padding = Vec2::new(3.0, 2.0);
            let boost_btn = if boost_active {
                egui::Button::new(
                    RichText::new(&boost_label)
                        .color(STATE_EMERALD)
                        .strong()
                        .size(11.5),
                )
                .fill(Color32::from_rgb(17, 36, 29))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(26, 58, 46)))
            } else {
                egui::Button::new(RichText::new(&boost_label).size(11.5))
            };
            if ui
                .add_sized(Vec2::new(tri_w, DOCK_BUTTON_H), boost_btn)
                .on_hover_text("Boost cards")
                .clicked()
            {
                self.show_boost_cards_modal = true;
                if self.logged_in && !self.boost_cards_fetched_session {
                    self.fetch_boost_cards(false);
                }
            }
            if ui
                .add_enabled_ui(self.busy_label.is_none(), |ui| {
                    ui.add_sized(
                        Vec2::new(tri_w, DOCK_BUTTON_H),
                        egui::Button::new(RichText::new("Refresh").size(11.5)),
                    )
                })
                .inner
                .on_hover_text("Refresh devices")
                .clicked()
            {
                self.refresh_sources();
            }
            if ui
                .add_sized(
                    Vec2::new(tri_last_w, DOCK_BUTTON_H),
                    egui::Button::new(RichText::new("Account").size(11.5)),
                )
                .on_hover_text("TikTok account")
                .clicked()
            {
                self.show_account_modal = true;
            }
        });
    }

    fn ui_live_feed_dock(&mut self, ctx: &egui::Context) {
        if !self.profile.show_live_feed {
            return;
        }
        let mut send_now = false;
        let mut clear_now = false;
        let mut settings_changed = false;
        let mut gear_btn_rect = Rect::NOTHING;
        let mut avatars_to_fetch: Vec<(String, Vec<String>)> = Vec::new();

        egui::SidePanel::right("obs_live_feed_panel")
            .resizable(true)
            .default_width(326.0)
            .width_range(268.0..=450.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_DOCK)
                    .inner_margin(Margin::symmetric(10, 8))
                    .stroke(Stroke::new(1.0_f32, BORDER_DOCK)),
            )
            .show(ctx, |ui| {
                let inner_w = ui.available_width();

                // Clean header row: status dot + title + compact counters + Gear Settings button
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let dot_col = if self.live_feed.connected {
                        STATE_EMERALD
                    } else if self.is_live {
                        STATE_AMBER
                    } else {
                        TEXT_MUTED
                    };
                    let (dot_rect, dot_resp) =
                        ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 3.5, dot_col);
                    let status_tip = if self.live_feed.connected {
                        if self.live_feed.transport == "ws" {
                            "Connected (WebSocket)"
                        } else {
                            "Connected (Polling)"
                        }
                    } else if self.is_live {
                        "Connecting to LIVE feed"
                    } else {
                        "Offline"
                    };
                    dot_resp.on_hover_text(status_tip);

                    ui.label(
                        RichText::new("Live Feed")
                            .color(TEXT_PRIMARY)
                            .strong()
                            .size(12.5),
                    );

                    if self.profile.live_feed_settings.filter != LiveFeedFilter::All {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(28, 38, 62))
                            .stroke(Stroke::new(1.0_f32, OBS_BLUE_ACCENT))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(Margin::symmetric(5, 1))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(self.profile.live_feed_settings.filter.label())
                                        .color(Color32::from_rgb(191, 219, 254))
                                        .size(9.5),
                                );
                            });
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        // Collapsible Gear Settings icon button
                        let gear_fg = if self.live_feed_settings_open {
                            Color32::WHITE
                        } else {
                            ICON_IDLE
                        };
                        let gear_resp = icon_button(
                            ui,
                            ObsIcon::Gear,
                            26.0,
                            gear_fg,
                            BG_SURFACE,
                            "Live Feed Settings",
                        );
                        gear_btn_rect = gear_resp.rect;
                        if self.live_feed_settings_open {
                            ui.painter().rect_stroke(
                                gear_resp.rect,
                                CornerRadius::same(4),
                                Stroke::new(1.0_f32, OBS_BLUE_ACCENT),
                                StrokeKind::Inside,
                            );
                        }
                        if self.profile.live_feed_settings.is_filtered() {
                            ui.painter().circle_filled(
                                Pos2::new(gear_resp.rect.max.x - 3.5, gear_resp.rect.min.y + 3.5),
                                2.4,
                                Color32::from_rgb(56, 189, 248),
                            );
                        }
                        if gear_resp.clicked() {
                            self.live_feed_settings_open = !self.live_feed_settings_open;
                        }

                        // Diamonds counter
                        let dia_txt = format_compact_count(self.live_feed.total_diamonds);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let (dr, dresp) =
                                ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                            paint_faceted_gold_diamond(ui.painter(), dr.center(), 6.0);
                            ui.label(
                                RichText::new(dia_txt)
                                    .color(Color32::from_rgb(252, 211, 77))
                                    .size(11.5),
                            )
                            .on_hover_text("Diamonds");
                            dresp.on_hover_text("Diamonds");
                        });

                        // Likes counter
                        let like_txt = format_compact_count(self.live_feed.total_likes);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let (hr, hresp) =
                                ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                            paint_faceted_gem_heart(ui.painter(), hr.center(), 5.8);
                            ui.label(
                                RichText::new(like_txt)
                                    .color(Color32::from_rgb(253, 164, 175))
                                    .size(11.5),
                            )
                            .on_hover_text("Likes");
                            hresp.on_hover_text("Likes");
                        });

                        // Viewers counter
                        let view_txt = format_compact_count(self.live_feed.viewer_count);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let (er, eresp) =
                                ui.allocate_exact_size(Vec2::splat(15.5), Sense::hover());
                            paint_icon(ui.painter(), er, ObsIcon::EyeOpen, ICON_IDLE);
                            ui.label(RichText::new(view_txt).color(TEXT_PRIMARY).size(11.5))
                                .on_hover_text("Viewers");
                            eresp.on_hover_text("Viewers");
                        });
                    });
                });

                ui.add_space(6.0);

                // Scrollable live feed body (reserves bottom 40px for Host chat input bar)
                let feed_h = (ui.available_height() - 40.0).max(90.0);
                let feed_settings = self.profile.live_feed_settings.clone();
                egui::Frame::new()
                    .fill(BG_STAGE)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 8))
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new((inner_w - 18.0).max(160.0), feed_h - 18.0));
                        ui.set_max_height(feed_h - 18.0);

                        let matching_count = self
                            .live_feed
                            .items
                            .iter()
                            .filter(|it| feed_settings.matches(it.kind))
                            .count();

                        if matching_count == 0 {
                            ui.centered_and_justified(|ui| {
                                let empty_txt = if self.is_live {
                                    "Waiting for activity..."
                                } else {
                                    "Go live to see comments, follows, gifts, and shares."
                                };
                                ui.label(RichText::new(empty_txt).color(TEXT_MUTED).size(11.5));
                            });
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("live_feed_scroll")
                                .auto_shrink([false, false])
                                .stick_to_bottom(feed_settings.auto_scroll)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 8.0;
                                    for item in &self.live_feed.items {
                                        if !feed_settings.matches(item.kind) {
                                            continue;
                                        }
                                        let avatar_tex = if item.avatar_url.is_empty() {
                                            None
                                        } else if let Some(tex) =
                                            self.avatar_textures.get(&item.avatar_url)
                                        {
                                            Some(tex)
                                        } else {
                                            let retry_blocked = self
                                                .avatar_failed
                                                .get(&item.avatar_url)
                                                .is_some_and(|(at, tries)| {
                                                    *tries >= 3
                                                        || at.elapsed() < Duration::from_secs(15)
                                                });
                                            if !self.avatar_pending.contains(&item.avatar_url)
                                                && !retry_blocked
                                                && !avatars_to_fetch
                                                    .iter()
                                                    .any(|(u, _)| u == &item.avatar_url)
                                            {
                                                avatars_to_fetch.push((
                                                    item.avatar_url.clone(),
                                                    item.avatar_fallback_urls.clone(),
                                                ));
                                            }
                                            None
                                        };
                                        paint_live_feed_row(
                                            ui,
                                            item,
                                            feed_settings.light_cards,
                                            avatar_tex,
                                        );
                                    }
                                });
                        }
                    });

                ui.add_space(6.0);

                // Bottom Host Chat Input Bar (POST /webcast/room/chat/)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let input_w = (inner_w - 60.0).max(120.0);
                    let resp = ui.add_enabled(
                        self.is_live && !self.live_chat_sending,
                        egui::TextEdit::singleline(&mut self.live_chat_draft)
                            .desired_width(input_w)
                            .margin(Margin::symmetric(8, 5))
                            .hint_text(if self.is_live {
                                "Say something..."
                            } else {
                                "Go live to chat"
                            }),
                    );
                    let can_send = self.is_live
                        && !self.live_chat_sending
                        && !self.live_chat_draft.trim().is_empty();
                    if resp.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        && can_send
                    {
                        send_now = true;
                    }
                    let send_btn = egui::Button::new(
                        RichText::new("Send")
                            .size(11.5)
                            .strong()
                            .color(if can_send { Color32::WHITE } else { TEXT_MUTED }),
                    )
                    .fill(if can_send {
                        OBS_BLUE_SELECTED
                    } else {
                        BG_SURFACE
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if can_send {
                            OBS_BLUE_ACCENT
                        } else {
                            BORDER_SUBTLE
                        },
                    ))
                    .corner_radius(CornerRadius::same(5));
                    if ui.add_enabled(can_send, send_btn).clicked() {
                        send_now = true;
                    }
                });
            });

        // Floating Gear Settings Popover anchored directly beneath the Gear button
        if self.live_feed_settings_open && gear_btn_rect != Rect::NOTHING {
            let pop_w = 244.0_f32;
            let pop_pos = Pos2::new(
                (gear_btn_rect.max.x - pop_w).max(8.0),
                gear_btn_rect.max.y + 6.0,
            );
            let mut close_pop = false;
            let has_items = !self.live_feed.items.is_empty();
            let area_resp = egui::Area::new(Id::new("live_feed_settings_popover"))
                .order(egui::Order::Foreground)
                .fixed_pos(pop_pos)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(22, 26, 36))
                        .stroke(Stroke::new(1.0_f32, BORDER_CONTROL))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .shadow(egui::Shadow {
                            offset: [0, 6],
                            blur: 18,
                            spread: 2,
                            color: Color32::from_black_alpha(150),
                        })
                        .show(ui, |ui| {
                            ui.set_width(pop_w - 22.0);
                            ui.spacing_mut().item_spacing.y = 6.0;

                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Live Feed Settings")
                                        .color(TEXT_PRIMARY)
                                        .strong()
                                        .size(11.5),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_button(
                                        ui,
                                        ObsIcon::Close,
                                        22.0,
                                        ICON_IDLE,
                                        BG_SURFACE,
                                        "Close",
                                    )
                                    .clicked()
                                    {
                                        close_pop = true;
                                    }
                                });
                            });
                            ui.separator();

                            ui.label(RichText::new("Filter").color(TEXT_MUTED).size(10.5));
                            egui::Frame::new()
                                .fill(BG_STAGE)
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(Margin::same(2))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        let seg_w = ((pop_w - 38.0) / 4.0).floor().max(42.0);
                                        for filter in LiveFeedFilter::ALL {
                                            let active =
                                                self.profile.live_feed_settings.filter == filter;
                                            let btn = egui::Button::new(
                                                RichText::new(filter.label()).size(10.5).color(
                                                    if active {
                                                        Color32::WHITE
                                                    } else {
                                                        TEXT_MUTED
                                                    },
                                                ),
                                            )
                                            .fill(if active {
                                                OBS_BLUE_SELECTED
                                            } else {
                                                Color32::TRANSPARENT
                                            })
                                            .stroke(Stroke::NONE)
                                            .corner_radius(CornerRadius::same(4));
                                            if ui.add_sized([seg_w, 22.0], btn).clicked() {
                                                self.profile.live_feed_settings.filter = filter;
                                                settings_changed = true;
                                            }
                                        }
                                    });
                                });

                            ui.label(RichText::new("Show Events").color(TEXT_MUTED).size(10.5));
                            let s = &mut self.profile.live_feed_settings;
                            settings_changed |= ui.checkbox(&mut s.show_chat, "Comments").changed();
                            settings_changed |= ui.checkbox(&mut s.show_gifts, "Gifts").changed();
                            settings_changed |= ui
                                .checkbox(&mut s.show_follows_shares, "Follows, Shares & Subs")
                                .changed();
                            settings_changed |= ui.checkbox(&mut s.show_likes, "Likes").changed();
                            settings_changed |= ui.checkbox(&mut s.show_joins, "Joins").changed();

                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Card Theme").color(TEXT_MUTED).size(10.5));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let is_light = self.profile.live_feed_settings.light_cards;
                                    if ui
                                        .add_sized(
                                            [48.0, 22.0],
                                            egui::Button::new(
                                                RichText::new("Light").size(10.5).color(
                                                    if is_light {
                                                        Color32::WHITE
                                                    } else {
                                                        TEXT_MUTED
                                                    },
                                                ),
                                            )
                                            .fill(if is_light {
                                                OBS_BLUE_SELECTED
                                            } else {
                                                BG_STAGE
                                            })
                                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                            .corner_radius(CornerRadius::same(4)),
                                        )
                                        .clicked()
                                    {
                                        self.profile.live_feed_settings.light_cards = true;
                                        settings_changed = true;
                                    }
                                    if ui
                                        .add_sized(
                                            [48.0, 22.0],
                                            egui::Button::new(
                                                RichText::new("Dark").size(10.5).color(
                                                    if !is_light {
                                                        Color32::WHITE
                                                    } else {
                                                        TEXT_MUTED
                                                    },
                                                ),
                                            )
                                            .fill(if !is_light {
                                                OBS_BLUE_SELECTED
                                            } else {
                                                BG_STAGE
                                            })
                                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                            .corner_radius(CornerRadius::same(4)),
                                        )
                                        .clicked()
                                    {
                                        self.profile.live_feed_settings.light_cards = false;
                                        settings_changed = true;
                                    }
                                });
                            });
                            settings_changed |= ui
                                .checkbox(
                                    &mut self.profile.live_feed_settings.auto_scroll,
                                    "Auto-scroll to latest",
                                )
                                .changed();

                            ui.separator();
                            let clear_btn = egui::Button::new(
                                RichText::new("Clear Feed").size(11.0).color(if has_items {
                                    Color32::from_rgb(254, 202, 202)
                                } else {
                                    TEXT_MUTED
                                }),
                            )
                            .fill(if has_items {
                                Color32::from_rgb(56, 22, 30)
                            } else {
                                BG_STAGE
                            })
                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(5));
                            if ui
                                .add_enabled(has_items, clear_btn)
                                .on_hover_text("Clear messages in this panel")
                                .clicked()
                            {
                                clear_now = true;
                                close_pop = true;
                            }
                        });
                });

            // Close popover cleanly on click outside (ignore clicks on the Gear button itself)
            if ctx.input(|i| i.pointer.any_pressed())
                && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
                && !area_resp.response.rect.contains(pos)
                && !gear_btn_rect.contains(pos)
            {
                close_pop = true;
            }
            if close_pop {
                self.live_feed_settings_open = false;
            }
        }

        if !avatars_to_fetch.is_empty()
            && let Some(client) = self.bridge.clone()
        {
            for (url, fallbacks) in avatars_to_fetch {
                if self.avatar_pending.insert(url.clone())
                    && self
                        .avatar_worker_tx
                        .try_send((Arc::clone(&client), url.clone(), fallbacks))
                        .is_err()
                {
                    self.avatar_pending.remove(&url);
                }
            }
        }
        if settings_changed {
            self.save_profile();
        }
        if clear_now {
            self.live_feed.clear_messages();
        }
        if send_now {
            self.send_live_chat_message();
        }
    }

    fn ui_central_obs_stage(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG_CHROME)
                    .inner_margin(Margin::symmetric(10, 6)),
            )
            .show(ctx, |ui| {
                let panel_w = ui.available_width();
                if let Some(err) = self.error_banner.clone() {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(46, 18, 24))
                        .stroke(Stroke::new(1.0_f32, STATE_RED))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            ui.set_width((panel_w - 22.0).max(200.0));
                            ui.horizontal(|ui| {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button("Dismiss").clicked() {
                                        self.error_banner = None;
                                    }
                                    let text_w = ui.available_width().max(80.0);
                                    ui.add_sized(
                                        [text_w, 18.0],
                                        egui::Label::new(
                                            RichText::new(&err)
                                                .color(Color32::from_rgb(254, 205, 211))
                                                .size(12.0),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&err);
                                });
                            });
                        });
                    ui.add_space(6.0);
                }

                let total_avail = ui.available_rect_before_wrap();
                let zoom_bar_h = 24.0_f32;
                let context_bar_h = 38.0_f32;
                let viewport_rect = Rect::from_min_max(
                    total_avail.min,
                    Pos2::new(
                        total_avail.min.x + panel_w,
                        (total_avail.max.y - zoom_bar_h - context_bar_h - 14.0)
                            .max(total_avail.min.y + 80.0),
                    ),
                );

                let cw = self.profile.width as f32;
                let ch = self.profile.height as f32;
                let ppp = ui.ctx().pixels_per_point();

                let (preview_vp_rect, program_vp_rect, transition_col_rect) = if self.studio_mode {
                    let mid_w = 104.0_f32;
                    let gap = 8.0_f32;
                    let half_w = ((viewport_rect.width() - mid_w - gap * 2.0) * 0.5)
                        .floor()
                        .max(120.0);
                    let left = Rect::from_min_max(
                        viewport_rect.min,
                        Pos2::new(viewport_rect.min.x + half_w, viewport_rect.max.y),
                    );
                    let mid = Rect::from_min_max(
                        Pos2::new(left.max.x + gap, viewport_rect.min.y),
                        Pos2::new(left.max.x + gap + mid_w, viewport_rect.max.y),
                    );
                    let right = Rect::from_min_max(
                        Pos2::new(mid.max.x + gap, viewport_rect.min.y),
                        viewport_rect.max,
                    );
                    (left, Some(right), Some(mid))
                } else {
                    (viewport_rect, None, None)
                };

                let stage_empty = self.active_scene().layers.is_empty();
                let sense = if stage_empty {
                    Sense::hover()
                } else {
                    Sense::click_and_drag()
                };
                let (vp_resp, painter) = ui.allocate_painter(viewport_rect.size(), sense);
                painter.rect(
                    preview_vp_rect,
                    CornerRadius::same(5),
                    BG_STAGE,
                    Stroke::new(1.0_f32, BORDER_DOCK),
                    StrokeKind::Inside,
                );

                let preview_inner = if self.studio_mode {
                    painter.text(
                        Pos2::new(preview_vp_rect.center().x, preview_vp_rect.min.y + 11.0),
                        egui::Align2::CENTER_CENTER,
                        format!("Preview: {}", self.active_scene().name),
                        FontId::proportional(11.5),
                        TEXT_SECONDARY,
                    );
                    Rect::from_min_max(
                        Pos2::new(preview_vp_rect.min.x, preview_vp_rect.min.y + 20.0),
                        preview_vp_rect.max,
                    )
                } else {
                    preview_vp_rect
                };

                // Middle-mouse drag pans manual zoomed canvas
                if matches!(self.canvas_zoom, CanvasZoomMode::Manual(_))
                    && vp_resp.hovered()
                    && ui.input(|i| i.pointer.middle_down())
                {
                    let d = ui.input(|i| i.pointer.delta());
                    self.canvas_pan += d;
                }

                let (stage_rect, stage_phys_size, eff_scale) = compute_zoomed_stage_rect(
                    preview_inner,
                    cw,
                    ch,
                    self.canvas_zoom,
                    self.canvas_pan,
                    ppp,
                );
                self.last_stage_phys_size = Some(stage_phys_size);
                self.last_canvas_scale = eff_scale;

                let stage_painter = painter.with_clip_rect(preview_inner.shrink(2.0));
                stage_painter.rect_filled(stage_rect, CornerRadius::ZERO, BG_CANVAS);

                let mut normal_transition_drawn = false;
                let mut clear_normal_transition = false;
                if self.profile.preview_enabled
                    && !self.preview_paused_by_eco
                    && !self.studio_mode
                    && let Some(tr) = &mut self.active_transition
                    && !tr.target_program
                {
                    if tr.started_at.is_none()
                        && tr.created_at.elapsed() >= Duration::from_millis(90)
                    {
                        tr.started_at = Some(Instant::now());
                    }
                    let dur = (tr.duration_ms.max(50) as f32) / 1000.0;
                    let raw_t = tr
                        .started_at
                        .map_or(0.0, |t0| (t0.elapsed().as_secs_f32() / dur).clamp(0.0, 1.0));
                    if raw_t < 1.0 {
                        let comp = compute_transition_composite(
                            stage_rect,
                            tr.kind,
                            tr.direction,
                            tr.color,
                            raw_t,
                        );
                        let to_tex = if stage_empty {
                            None
                        } else {
                            self.preview_texture.as_ref()
                        };
                        paint_stage_with_transition(
                            &stage_painter,
                            stage_rect,
                            tr.from_texture.as_ref(),
                            to_tex,
                            comp,
                        );
                        ui.ctx().request_repaint();
                        normal_transition_drawn = true;
                    } else {
                        clear_normal_transition = true;
                    }
                }
                if clear_normal_transition {
                    self.active_transition = None;
                }

                if normal_transition_drawn {
                    // Transition frame already composited cleanly across stage_rect
                } else if self.profile.preview_enabled
                    && !self.preview_paused_by_eco
                    && !stage_empty
                    && let Some(tex) = &self.preview_texture
                {
                    stage_painter.image(
                        tex.id(),
                        stage_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else if self.preview_paused_by_eco && !stage_empty {
                    let banner =
                        Rect::from_center_size(stage_rect.center(), Vec2::new(260.0, 56.0));
                    stage_painter.text(
                        Pos2::new(banner.center().x, banner.min.y + 12.0),
                        egui::Align2::CENTER_CENTER,
                        "Eco mode: preview paused while live",
                        FontId::proportional(12.0),
                        TEXT_SECONDARY,
                    );
                    let mut resume_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(Rect::from_center_size(
                                Pos2::new(banner.center().x, banner.max.y - 14.0),
                                Vec2::new(112.0, 26.0),
                            ))
                            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
                    );
                    if resume_ui.button("Show Preview").clicked() {
                        self.profile.eco_mode = false;
                        self.save_profile();
                    }
                } else {
                    for layer in &self.active_scene().layers {
                        if !layer.visible || !layer.kind.is_visual_renderable() {
                            continue;
                        }
                        let lr = canvas_to_screen_rect(
                            stage_rect,
                            cw,
                            ch,
                            layer.x,
                            layer.y,
                            layer.width,
                            layer.height,
                        )
                        .intersect(stage_rect);
                        if lr.width() > 2.0 && lr.height() > 2.0 {
                            stage_painter.rect_filled(lr, CornerRadius::ZERO, BG_DOCK);
                            stage_painter.text(
                                lr.center(),
                                egui::Align2::CENTER_CENTER,
                                layer_display_name(&layer.name),
                                FontId::proportional(12.5),
                                TEXT_SECONDARY,
                            );
                        }
                    }
                }

                if self.show_canvas_grid {
                    let grid_stroke =
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 16));
                    let safe_ppp = if ppp.is_finite() && ppp > 0.0 {
                        ppp
                    } else {
                        1.0
                    };
                    for frac in [1.0_f32 / 3.0, 2.0 / 3.0] {
                        let vx = ((stage_rect.min.x + stage_rect.width() * frac) * safe_ppp)
                            .round()
                            / safe_ppp;
                        let hy = ((stage_rect.min.y + stage_rect.height() * frac) * safe_ppp)
                            .round()
                            / safe_ppp;
                        stage_painter.line_segment(
                            [
                                Pos2::new(vx, stage_rect.min.y),
                                Pos2::new(vx, stage_rect.max.y),
                            ],
                            grid_stroke,
                        );
                        stage_painter.line_segment(
                            [
                                Pos2::new(stage_rect.min.x, hy),
                                Pos2::new(stage_rect.max.x, hy),
                            ],
                            grid_stroke,
                        );
                    }
                }

                stage_painter.rect_stroke(
                    stage_rect,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, Color32::from_rgb(45, 54, 70)),
                    StrokeKind::Outside,
                );

                // Studio Mode: Center Transition column + Right Program canvas
                if let (Some(mid_rect), Some(prog_rect)) = (transition_col_rect, program_vp_rect) {
                    painter.rect(
                        prog_rect,
                        CornerRadius::same(5),
                        BG_STAGE,
                        Stroke::new(1.0_f32, BORDER_DOCK),
                        StrokeKind::Inside,
                    );
                    let prog_name = self
                        .profile
                        .scenes
                        .get(self.program_scene_idx_safe())
                        .map_or("Program", |s| s.name.as_str());
                    painter.text(
                        Pos2::new(prog_rect.center().x, prog_rect.min.y + 11.0),
                        egui::Align2::CENTER_CENTER,
                        format!("Program: {prog_name}"),
                        FontId::proportional(11.5),
                        if self.is_live {
                            ACCENT_CRIMSON
                        } else {
                            TEXT_SECONDARY
                        },
                    );
                    let prog_inner = Rect::from_min_max(
                        Pos2::new(prog_rect.min.x, prog_rect.min.y + 20.0),
                        prog_rect.max,
                    );
                    let (prog_stage, _, _) = compute_zoomed_stage_rect(
                        prog_inner,
                        cw,
                        ch,
                        CanvasZoomMode::ScaleToWindow,
                        Vec2::ZERO,
                        ppp,
                    );
                    painter.rect_filled(prog_stage, CornerRadius::ZERO, BG_CANVAS);
                    let prog_stage_empty =
                        flatten_scene_layers(&self.profile.scenes, self.program_scene_idx_safe())
                            .iter()
                            .all(|l| !l.visible || !l.kind.is_visual_renderable());
                    let mut prog_transition_drawn = false;
                    let mut clear_prog_transition = false;
                    if let Some(tr) = &mut self.active_transition
                        && tr.target_program
                    {
                        if tr.started_at.is_none()
                            && tr.created_at.elapsed() >= Duration::from_millis(90)
                        {
                            tr.started_at = Some(Instant::now());
                        }
                        let dur = (tr.duration_ms.max(50) as f32) / 1000.0;
                        let raw_t = tr
                            .started_at
                            .map_or(0.0, |t0| (t0.elapsed().as_secs_f32() / dur).clamp(0.0, 1.0));
                        if raw_t < 1.0 {
                            let comp = compute_transition_composite(
                                prog_stage,
                                tr.kind,
                                tr.direction,
                                tr.color,
                                raw_t,
                            );
                            let to_tex = if prog_stage_empty {
                                None
                            } else {
                                self.program_preview_texture.as_ref()
                            };
                            paint_stage_with_transition(
                                &painter,
                                prog_stage,
                                tr.from_texture.as_ref(),
                                to_tex,
                                comp,
                            );
                            ui.ctx().request_repaint();
                            prog_transition_drawn = true;
                        } else {
                            clear_prog_transition = true;
                        }
                    }
                    if clear_prog_transition {
                        self.active_transition = None;
                    }
                    if !prog_transition_drawn
                        && !prog_stage_empty
                        && let Some(tex) = self
                            .program_preview_texture
                            .as_ref()
                            .or(self.preview_texture.as_ref())
                    {
                        painter.image(
                            tex.id(),
                            prog_stage,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    painter.rect_stroke(
                        prog_stage,
                        CornerRadius::ZERO,
                        Stroke::new(
                            1.0_f32,
                            if self.is_live {
                                ACCENT_CRIMSON
                            } else {
                                Color32::from_rgb(45, 54, 70)
                            },
                        ),
                        StrokeKind::Outside,
                    );

                    // Center Transition button stack
                    let mut mid_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(Rect::from_center_size(
                                mid_rect.center(),
                                Vec2::new(mid_rect.width(), 88.0),
                            ))
                            .layout(Layout::top_down(Align::Center)),
                    );
                    mid_ui.spacing_mut().item_spacing.y = 6.0;
                    if mid_ui
                        .add(
                            egui::Button::new(
                                RichText::new("Transition")
                                    .color(Color32::WHITE)
                                    .strong()
                                    .size(12.0),
                            )
                            .fill(OBS_BLUE_SELECTED)
                            .min_size(Vec2::new(mid_rect.width() - 4.0, 28.0)),
                        )
                        .on_hover_text("Push Preview to live Program")
                        .clicked()
                    {
                        self.execute_studio_transition();
                    }
                    mid_ui.label(
                        RichText::new(format!(
                            "{}\n{} ms",
                            self.profile.transition.kind.label(),
                            self.profile.transition.duration_ms
                        ))
                        .color(TEXT_MUTED)
                        .size(10.5),
                    );
                }

                let scale_x = stage_rect.width() / cw.max(1.0);
                let scale_y = stage_rect.height() / ch.max(1.0);

                if !stage_empty
                    && (vp_resp.clicked() || vp_resp.secondary_clicked())
                    && let Some(pos) = vp_resp.interact_pointer_pos()
                {
                    let mut picked = None;
                    for layer in self.active_scene().layers.iter().rev() {
                        if !layer.visible {
                            continue;
                        }
                        let lr = canvas_to_screen_rect(
                            stage_rect,
                            cw,
                            ch,
                            layer.x,
                            layer.y,
                            layer.width,
                            layer.height,
                        );
                        if lr.contains(pos) {
                            picked = Some(layer.id.clone());
                            break;
                        }
                    }
                    self.selected_layer_id = picked;
                }

                if !stage_empty
                    && vp_resp.drag_started()
                    && let Some(pos) = vp_resp.interact_pointer_pos()
                {
                    let mut started_drag = None;
                    if let Some(sel_id) = &self.selected_layer_id
                        && let Some(sel_layer) = self
                            .active_scene()
                            .layers
                            .iter()
                            .find(|l| &l.id == sel_id && l.visible && !l.locked)
                    {
                        let lr = canvas_to_screen_rect(
                            stage_rect,
                            cw,
                            ch,
                            sel_layer.x,
                            sel_layer.y,
                            sel_layer.width,
                            sel_layer.height,
                        );
                        if let Some(handle) = hit_test_handles(lr, pos, 9.0) {
                            started_drag = Some((sel_layer.id.clone(), handle));
                        }
                    }

                    if started_drag.is_none() {
                        for layer in self.active_scene().layers.iter().rev() {
                            if !layer.visible || layer.locked {
                                continue;
                            }
                            let lr = canvas_to_screen_rect(
                                stage_rect,
                                cw,
                                ch,
                                layer.x,
                                layer.y,
                                layer.width,
                                layer.height,
                            );
                            if let Some(handle) = hit_test_handles(lr, pos, 9.0) {
                                started_drag = Some((layer.id.clone(), handle));
                                break;
                            }
                        }
                    }

                    if let Some((layer_id, handle)) = started_drag {
                        let raw_layer = self
                            .active_scene()
                            .layers
                            .iter()
                            .find(|l| l.id == layer_id)
                            .cloned();
                        if let Some(raw_layer) = raw_layer {
                            self.pending_auto_frame_layers.remove(&layer_id);
                            self.selected_layer_id = Some(layer_id.clone());
                            self.active_drag = Some(ActiveCanvasDrag {
                                layer_id,
                                handle,
                                last_bridge_push: Instant::now(),
                                raw_layer,
                            });
                        }
                    }
                }

                if vp_resp.dragged()
                    && let Some(drag_state) = &mut self.active_drag
                {
                    let delta_screen = vp_resp.drag_delta();
                    if delta_screen.length_sq() > 0.0 {
                        let delta_canvas = Vec2::new(
                            delta_screen.x / scale_x.max(0.01),
                            delta_screen.y / scale_y.max(0.01),
                        );
                        let target_id = drag_state.layer_id.clone();
                        let handle = drag_state.handle;
                        let should_push =
                            drag_state.last_bridge_push.elapsed() >= Duration::from_millis(70);
                        if should_push {
                            drag_state.last_bridge_push = Instant::now();
                        }

                        let mut updated_clone = None;
                        let mut guides = SnapGuides::default();
                        let raw = &mut drag_state.raw_layer;
                        if let Some(l) = self
                            .profile
                            .scenes
                            .get_mut(self.profile.active_scene_idx)
                            .and_then(|s| s.layers.iter_mut().find(|l| l.id == target_id))
                            && !l.locked
                        {
                            guides = apply_drag_step(raw, l, handle, delta_canvas, cw, ch, 12.0);
                            updated_clone = Some(l.clone());
                        }
                        self.snap_guides = guides;
                        if should_push && let Some(layer_copy) = updated_clone {
                            self.push_single_layer_transform(&layer_copy);
                        }
                    }
                }

                if vp_resp.drag_stopped()
                    && let Some(done_drag) = self.active_drag.take()
                {
                    self.snap_guides = SnapGuides::default();
                    let found = self
                        .active_scene()
                        .layers
                        .iter()
                        .find(|l| l.id == done_drag.layer_id)
                        .cloned();
                    if let Some(l) = found {
                        self.push_single_layer_transform(&l);
                        self.save_profile();
                    }
                }

                for layer in &self.active_scene().layers {
                    if !layer.visible {
                        continue;
                    }
                    let lr = canvas_to_screen_rect(
                        stage_rect,
                        cw,
                        ch,
                        layer.x,
                        layer.y,
                        layer.width,
                        layer.height,
                    );
                    let is_selected = self.selected_layer_id.as_deref() == Some(layer.id.as_str());
                    if is_selected {
                        let box_col = if layer.locked {
                            STATE_AMBER
                        } else {
                            ACCENT_CRIMSON
                        };
                        painter.rect_stroke(
                            lr,
                            CornerRadius::ZERO,
                            Stroke::new(1.5_f32, box_col),
                            StrokeKind::Outside,
                        );

                        if !layer.locked {
                            for (_, hp) in handle_positions(lr) {
                                let hrect = Rect::from_center_size(hp, Vec2::splat(8.0));
                                painter.rect_filled(hrect, CornerRadius::same(1), Color32::WHITE);
                                painter.rect_stroke(
                                    hrect,
                                    CornerRadius::same(1),
                                    Stroke::new(1.5_f32, box_col),
                                    StrokeKind::Outside,
                                );
                            }
                        }

                        let tag = format!(
                            "{}  {:.0}x{:.0}",
                            layer_display_name(&layer.name),
                            layer.width,
                            layer.height
                        );
                        let galley =
                            painter.layout_no_wrap(tag, FontId::proportional(11.0), TEXT_PRIMARY);
                        let tag_origin = Pos2::new(
                            lr.min.x.max(stage_rect.min.x + 6.0),
                            (lr.min.y - 22.0).max(stage_rect.min.y + 6.0),
                        );
                        let pill_rect = Rect::from_min_size(
                            tag_origin,
                            Vec2::new(galley.size().x + 12.0, galley.size().y + 4.0),
                        );
                        painter.rect_filled(
                            pill_rect,
                            CornerRadius::same(3),
                            Color32::from_rgba_unmultiplied(15, 18, 24, 220),
                        );
                        painter.galley(
                            Pos2::new(pill_rect.min.x + 6.0, pill_rect.min.y + 2.0),
                            galley,
                            TEXT_PRIMARY,
                        );
                    } else {
                        painter.rect_stroke(
                            lr,
                            CornerRadius::ZERO,
                            Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(148, 163, 184, 45),
                            ),
                            StrokeKind::Inside,
                        );
                    }
                }

                if self.active_drag.is_some() {
                    let guide = Stroke::new(1.0_f32, ACCENT_CRIMSON);
                    if let Some(gx) = self.snap_guides.x {
                        let x = stage_rect.min.x + gx * scale_x;
                        painter.line_segment(
                            [
                                Pos2::new(x, stage_rect.min.y),
                                Pos2::new(x, stage_rect.max.y),
                            ],
                            guide,
                        );
                    }
                    if let Some(gy) = self.snap_guides.y {
                        let y = stage_rect.min.y + gy * scale_y;
                        painter.line_segment(
                            [
                                Pos2::new(stage_rect.min.x, y),
                                Pos2::new(stage_rect.max.x, y),
                            ],
                            guide,
                        );
                    }
                }

                if !stage_empty && self.active_drag.is_none() {
                    let has_vflt_clip = !self.visual_filter_clipboard.is_empty();
                    let menu_target = self.selected_layer_id.as_ref().and_then(|id| {
                        let layers = &self.active_scene().layers;
                        let pos = layers.iter().position(|l| &l.id == id)?;
                        Some((layers[pos].clone(), pos + 1 < layers.len(), pos > 0))
                    });
                    let mut menu_action = None;
                    if let Some((layer, can_up, can_down)) = &menu_target {
                        vp_resp.context_menu(|ui| {
                            menu_action =
                                layer_menu_items(ui, layer, *can_up, *can_down, has_vflt_clip);
                        });
                    }
                    if let (Some(action), Some((layer, _, _))) = (menu_action, menu_target) {
                        self.apply_layer_action(&layer.id, action);
                    }
                }

                if stage_empty {
                    let kinds = [
                        LayerKind::Monitor,
                        LayerKind::Window,
                        LayerKind::Game,
                        LayerKind::Camera,
                        LayerKind::Image,
                    ];
                    let btn_w = 84.0_f32;
                    let gap = 6.0_f32;
                    let row_w = btn_w * kinds.len() as f32 + gap * (kinds.len() - 1) as f32;
                    let area = Rect::from_center_size(stage_rect.center(), Vec2::new(row_w, 60.0));
                    painter.text(
                        Pos2::new(area.center().x, area.min.y + 8.0),
                        egui::Align2::CENTER_CENTER,
                        "Add a source",
                        FontId::proportional(12.5),
                        TEXT_SECONDARY,
                    );
                    let mut empty_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(Rect::from_min_max(
                                Pos2::new(area.min.x, area.min.y + 24.0),
                                area.max,
                            ))
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    empty_ui.spacing_mut().item_spacing.x = gap;
                    for kind in kinds {
                        let btn = egui::Button::new(
                            RichText::new(kind.badge())
                                .color(TEXT_PRIMARY)
                                .strong()
                                .size(12.5),
                        )
                        .fill(BG_DOCK)
                        .stroke(Stroke::new(1.0_f32, BORDER_CONTROL))
                        .corner_radius(CornerRadius::same(5))
                        .min_size(Vec2::new(btn_w, 32.0));
                        if empty_ui.add(btn).clicked() {
                            self.quick_add_source(kind);
                        }
                    }
                }

                ui.add_space(4.0);
                self.ui_canvas_zoom_bar(ui, panel_w);
                ui.add_space(4.0);
                self.ui_transform_quick_bar(ui, panel_w);
            });
    }

    fn ui_canvas_zoom_bar(&mut self, ui: &mut egui::Ui, bar_w: f32) {
        ui.allocate_ui_with_layout(
            Vec2::new(bar_w, 22.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let pct = (self.last_canvas_scale * 100.0).round() as i32;
                if ui
                    .add(egui::Button::new(RichText::new("-").size(12.0)).min_size(Vec2::new(22.0, 20.0)))
                    .on_hover_text("Zoom out")
                    .clicked()
                {
                    let next = (self.last_canvas_scale - 0.1).clamp(0.15, 3.0);
                    self.canvas_zoom = CanvasZoomMode::Manual(next);
                }
                ui.label(
                    RichText::new(format!("{pct}%"))
                        .color(TEXT_SECONDARY)
                        .size(11.5),
                );
                if ui
                    .add(egui::Button::new(RichText::new("+").size(12.0)).min_size(Vec2::new(22.0, 20.0)))
                    .on_hover_text("Zoom in")
                    .clicked()
                {
                    let next = (self.last_canvas_scale + 0.1).clamp(0.15, 3.0);
                    self.canvas_zoom = CanvasZoomMode::Manual(next);
                }

                let cur_mode_lbl = match self.canvas_zoom {
                    CanvasZoomMode::ScaleToWindow => "Scale to Window".to_string(),
                    CanvasZoomMode::Manual(z) => format!("Manual ({}%)", (z * 100.0).round() as i32),
                };
                egui::ComboBox::from_id_salt("obs_canvas_zoom_combo")
                    .selected_text(cur_mode_lbl)
                    .width(126.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                matches!(self.canvas_zoom, CanvasZoomMode::ScaleToWindow),
                                "Scale to Window",
                            )
                            .clicked()
                        {
                            self.canvas_zoom = CanvasZoomMode::ScaleToWindow;
                            self.canvas_pan = Vec2::ZERO;
                        }
                        for (lbl, scale) in [
                            ("Canvas (100%)", 1.0_f32),
                            ("50%", 0.5),
                            ("75%", 0.75),
                            ("150%", 1.5),
                            ("200%", 2.0),
                        ] {
                            let active = matches!(self.canvas_zoom, CanvasZoomMode::Manual(z) if (z - scale).abs() < 0.02);
                            if ui.selectable_label(active, lbl).clicked() {
                                self.canvas_zoom = CanvasZoomMode::Manual(scale);
                                self.canvas_pan = Vec2::ZERO;
                            }
                        }
                    });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} x {}  |  {} FPS",
                            self.profile.width, self.profile.height, self.profile.fps
                        ))
                        .size(11.0)
                        .color(TEXT_MUTED),
                    );
                });
            },
        );
    }

    fn ui_transform_quick_bar(&mut self, ui: &mut egui::Ui, bar_w: f32) {
        egui::Frame::new()
            .fill(BG_DOCK)
            .stroke(Stroke::new(1.0_f32, BORDER_DOCK))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.set_width((bar_w - 18.0).max(200.0));
                ui.set_height(DOCK_BUTTON_H);
                let sel_id = self
                    .selected_layer_id
                    .clone()
                    .filter(|id| self.active_scene().layers.iter().any(|l| &l.id == id));

                if sel_id.is_none() {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(
                            RichText::new("No source selected")
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                        icon_label_button(
                            ui,
                            ObsIcon::Gear,
                            "Properties",
                            94.0,
                            DOCK_BUTTON_H,
                            false,
                        );
                        icon_label_button(
                            ui,
                            ObsIcon::Filters,
                            "Filters",
                            78.0,
                            DOCK_BUTTON_H,
                            false,
                        );
                    });
                    return;
                }

                let Some(sel_id) = sel_id else {
                    return;
                };
                let mut changed_layer = None;
                let mut bar_action = None;

                if let Some(layer) = self
                    .active_scene_mut()
                    .layers
                    .iter_mut()
                    .find(|l| l.id == sel_id)
                {
                    let is_visual = layer.kind.is_visual_renderable();
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let bar_w = ui.available_width();
                        let (ic_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(19.0), Sense::hover());
                        paint_icon(
                            ui.painter(),
                            ic_rect,
                            ObsIcon::for_layer(layer.kind),
                            TEXT_PRIMARY,
                        );
                        let name_max_w = if bar_w < 860.0 { 105.0 } else { 150.0 };
                        ui.scope(|ui| {
                            ui.set_max_width(name_max_w);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(layer_display_name(&layer.name))
                                        .color(TEXT_PRIMARY)
                                        .strong()
                                        .size(12.0),
                                )
                                .truncate(),
                            );
                        });

                        // Exact Ref Image 1 OBS Source Context Buttons: [Gear Properties] [Filters]
                        if icon_label_button(
                            ui,
                            ObsIcon::Gear,
                            "Properties",
                            94.0,
                            DOCK_BUTTON_H,
                            true,
                        )
                        .clicked()
                        {
                            bar_action = Some(LayerAction::Properties);
                        }
                        let flt_count = layer.filters.len();
                        let flt_lbl = if flt_count > 0 {
                            format!("Filters ({flt_count})")
                        } else {
                            "Filters".to_string()
                        };
                        if icon_label_button(
                            ui,
                            ObsIcon::Filters,
                            &flt_lbl,
                            78.0,
                            DOCK_BUTTON_H,
                            is_visual,
                        )
                        .clicked()
                        {
                            bar_action = Some(LayerAction::Filters);
                        }

                        let mut modified = false;
                        if is_visual {
                            if bar_w >= 930.0 {
                                ui.separator();
                                ui.label(RichText::new("X").color(TEXT_MUTED).size(11.0));
                                modified |= ui
                                    .add(
                                        egui::DragValue::new(&mut layer.x)
                                            .speed(2.0)
                                            .fixed_decimals(0),
                                    )
                                    .changed();
                                ui.label(RichText::new("Y").color(TEXT_MUTED).size(11.0));
                                modified |= ui
                                    .add(
                                        egui::DragValue::new(&mut layer.y)
                                            .speed(2.0)
                                            .fixed_decimals(0),
                                    )
                                    .changed();
                                ui.label(RichText::new("W").color(TEXT_MUTED).size(11.0));
                                modified |= ui
                                    .add(
                                        egui::DragValue::new(&mut layer.width)
                                            .range(32.0..=7680.0)
                                            .speed(2.0)
                                            .fixed_decimals(0),
                                    )
                                    .changed();
                                ui.label(RichText::new("H").color(TEXT_MUTED).size(11.0));
                                modified |= ui
                                    .add(
                                        egui::DragValue::new(&mut layer.height)
                                            .range(32.0..=7680.0)
                                            .speed(2.0)
                                            .fixed_decimals(0),
                                    )
                                    .changed();
                            } else {
                                ui.menu_button(RichText::new("Pos").size(11.5), |ui| {
                                    ui.set_min_width(150.0);
                                    egui::Grid::new("compact_transform_pos_grid")
                                        .num_columns(2)
                                        .spacing([8.0, 5.0])
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new("X").color(TEXT_MUTED).size(11.5),
                                            );
                                            modified |= ui
                                                .add(
                                                    egui::DragValue::new(&mut layer.x)
                                                        .speed(2.0)
                                                        .fixed_decimals(0),
                                                )
                                                .changed();
                                            ui.end_row();
                                            ui.label(
                                                RichText::new("Y").color(TEXT_MUTED).size(11.5),
                                            );
                                            modified |= ui
                                                .add(
                                                    egui::DragValue::new(&mut layer.y)
                                                        .speed(2.0)
                                                        .fixed_decimals(0),
                                                )
                                                .changed();
                                            ui.end_row();
                                            ui.label(
                                                RichText::new("W").color(TEXT_MUTED).size(11.5),
                                            );
                                            modified |= ui
                                                .add(
                                                    egui::DragValue::new(&mut layer.width)
                                                        .range(32.0..=7680.0)
                                                        .speed(2.0)
                                                        .fixed_decimals(0),
                                                )
                                                .changed();
                                            ui.end_row();
                                            ui.label(
                                                RichText::new("H").color(TEXT_MUTED).size(11.5),
                                            );
                                            modified |= ui
                                                .add(
                                                    egui::DragValue::new(&mut layer.height)
                                                        .range(32.0..=7680.0)
                                                        .speed(2.0)
                                                        .fixed_decimals(0),
                                                )
                                                .changed();
                                            ui.end_row();
                                        });
                                });
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                for ((lbl, tip), action) in TRANSFORM_BAR_BUTTONS
                                    .iter()
                                    .zip(TRANSFORM_BAR_ACTIONS)
                                    .rev()
                                {
                                    if ui
                                        .add(
                                            egui::Button::new(RichText::new(*lbl).size(11.5))
                                                .min_size(Vec2::new(0.0, DOCK_BUTTON_H)),
                                        )
                                        .on_hover_text(*tip)
                                        .clicked()
                                    {
                                        bar_action = Some(action);
                                    }
                                }
                            });
                        }

                        if modified {
                            changed_layer = Some(layer.clone());
                        }
                    });
                }

                if let Some(action) = bar_action {
                    self.apply_layer_action(&sel_id, action);
                }
                if let Some(updated) = changed_layer {
                    self.pending_auto_frame_layers.remove(&updated.id);
                    self.push_single_layer_transform(&updated);
                    self.save_profile();
                }
            });
    }

    fn ui_modals(&mut self, ctx: &egui::Context) {
        self.ui_modal_account_and_qr(ctx);
        self.ui_modal_add_source(ctx);
        self.ui_modal_edit_source(ctx);
        self.ui_modal_source_filters(ctx);
        self.ui_modal_add_audio(ctx);
        self.ui_modal_edit_audio(ctx);
        self.ui_modal_audio_filters(ctx);
        self.ui_modal_advanced_audio_properties(ctx);
        self.ui_modal_manage_broadcast(ctx);
        self.ui_modal_boost_cards(ctx);
        self.ui_modal_confirm(ctx);
        self.ui_modal_obs_settings(ctx);
        self.ui_modal_engine_bootstrap(ctx);
    }

    fn ui_modal_engine_bootstrap(&mut self, ctx: &egui::Context) {
        if !self.engine_bootstrap_open {
            return;
        }
        let mut open = self.engine_bootstrap_open;
        let mut trigger_check = false;
        let mut trigger_install: Option<EngineReleaseInfo> = None;
        let mut trigger_cancel = false;

        show_studio_modal(
            ctx,
            "obs_engine_bootstrap_modal",
            "TikTok LIVE Engine Setup",
            Some(ObsIcon::Refresh),
            440.0,
            &mut open,
            |ui, _inner_w| {
                ui.label(
                    RichText::new(
                        "Standalone mode: downloads only the core streaming engine (~279 MB) from TikTok CDN without Chromium UI or AR bloat.",
                    )
                    .color(TEXT_SECONDARY)
                    .size(12.0),
                );
                ui.add_space(8.0);

                if let Some(prog) = &self.engine_download_progress {
                    let frac = if prog.total_bytes > 0 {
                        (prog.downloaded_bytes as f32 / prog.total_bytes as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .desired_width(ui.available_width())
                            .text(if prog.files_total > 0 {
                                format!(
                                    "{:.0}%  ({}/{})",
                                    frac * 100.0,
                                    prog.files_done,
                                    prog.files_total
                                )
                            } else {
                                prog.stage.clone()
                            }),
                    );
                    ui.add_space(4.0);
                }

                if !self.engine_status_text.is_empty() {
                    ui.label(
                        RichText::new(&self.engine_status_text)
                            .color(TEXT_PRIMARY)
                            .size(11.5),
                    );
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if self.engine_download_inflight {
                        if ui.button("Cancel").clicked() {
                            trigger_cancel = true;
                        }
                    } else if let Some(info) = &self.engine_update_info {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!("Download v{}", info.latest.version))
                                        .color(Color32::WHITE)
                                        .strong(),
                                )
                                .fill(OBS_BLUE_SELECTED),
                            )
                            .clicked()
                        {
                            trigger_install = Some(info.latest.clone());
                        }
                    } else if !self.engine_check_inflight && ui.button("Retry").clicked() {
                        trigger_check = true;
                    }
                });
            },
        );

        if trigger_cancel {
            self.engine_download_cancel.store(true, Ordering::SeqCst);
        }
        if trigger_check {
            self.check_engine_updates(true);
        }
        if let Some(rel) = trigger_install {
            self.start_engine_cdn_install(rel, ctx);
        }
        self.engine_bootstrap_open = open || self.engine_download_inflight;
    }

    fn ui_modal_account_and_qr(&mut self, ctx: &egui::Context) {
        if !self.show_account_modal {
            return;
        }
        let mut open = self.show_account_modal;
        show_studio_modal(
            ctx,
            "obs_account_modal",
            "Account",
            None,
            390.0,
            &mut open,
            |ui, _inner_w| {
                if self.logged_in {
                    egui::Frame::new()
                        .fill(BG_STAGE)
                        .stroke(Stroke::new(1.0_f32, BORDER_DOCK))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                paint_status_pill(
                                    ui,
                                    STATE_EMERALD,
                                    Color32::from_rgb(17, 34, 28),
                                    Color32::from_rgb(26, 58, 46),
                                    STATE_EMERALD,
                                    "Connected",
                                );
                                ui.label(
                                    RichText::new(format_account_handle(&self.nickname, &self.uid))
                                        .color(TEXT_PRIMARY)
                                        .strong()
                                        .size(13.5),
                                );
                            });
                            if !self.uid.is_empty() {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(format!("ID {}", self.uid))
                                        .color(TEXT_MUTED)
                                        .size(11.5),
                                );
                            }
                        });
                    ui.add_space(8.0);
                    if ui
                        .add_enabled(!self.is_live, egui::Button::new("Sign Out"))
                        .clicked()
                    {
                        self.logout_account();
                    }
                } else {
                    let can_act = self.busy_label.is_none() && !self.is_live;

                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(can_act, egui::Button::new("Import Session"))
                            .clicked()
                        {
                            self.import_original_session();
                        }
                        if ui
                            .add_enabled(
                                can_act && self.bridge.is_some(),
                                egui::Button::new("Browser Login"),
                            )
                            .clicked()
                        {
                            self.start_browser_login();
                        }
                        let qr_btn_lbl = if self.qr_texture.is_some() {
                            "Reload QR"
                        } else {
                            "QR Code"
                        };
                        if ui
                            .add_enabled(
                                can_act && self.bridge.is_some(),
                                egui::Button::new(qr_btn_lbl),
                            )
                            .clicked()
                        {
                            self.request_qr_login();
                        }
                    });

                    if let Some(tex_id) = self.qr_texture.as_ref().map(TextureHandle::id) {
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.vertical_centered(|ui| {
                            ui.image((tex_id, Vec2::new(200.0, 200.0)));
                            ui.add_space(6.0);
                            match self.qr_scan_status.as_str() {
                                "scanned" => {
                                    ui.label(
                                        RichText::new("Confirm on your phone")
                                            .color(STATE_EMERALD)
                                            .strong(),
                                    );
                                }
                                "expired" | "refuse" => {
                                    ui.label(
                                        RichText::new("Code expired").color(STATE_RED).strong(),
                                    );
                                }
                                _ => {
                                    ui.label(
                                        RichText::new("Scan with TikTok app").color(TEXT_SECONDARY),
                                    );
                                }
                            }
                        });
                    }
                }
            },
        );
        self.show_account_modal = open;
    }

    fn ui_modal_add_source(&mut self, ctx: &egui::Context) {
        if !self.show_add_source_modal {
            return;
        }
        let mut open = self.show_add_source_modal;
        let mut should_close = false;
        let mut confirm_add = false;
        let mut trigger_refresh = false;
        let mut browse_image = false;
        let mut browse_media = false;
        let mut created_generated_id: Option<String> = None;

        let cur_scene_id = self.active_scene().id.clone();
        let other_scenes: Vec<(String, String)> = if self.add_source_kind == LayerKind::NestedScene
        {
            self.profile
                .scenes
                .iter()
                .filter(|s| s.id != cur_scene_id)
                .map(|s| (s.id.clone(), s.name.clone()))
                .collect()
        } else {
            Vec::new()
        };

        let add_src_title = format!("Create {}", self.add_source_kind.obs_name());
        let add_src_icon = ObsIcon::for_layer(self.add_source_kind);
        show_studio_modal(
            ctx,
            "obs_add_source_modal",
            add_src_title,
            Some(add_src_icon),
            428.0,
            &mut open,
            |ui, inner_w| {
                ui.label(RichText::new("Name").color(TEXT_SECONDARY).size(11.5));
                ui.add_space(2.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.add_source_name)
                        .desired_width(inner_w)
                        .margin(Margin::symmetric(10, 6)),
                );

                let can_add = match self.add_source_kind {
                    LayerKind::Image => {
                        ui.add_space(10.0);
                        ui.label(RichText::new("Image File").color(TEXT_SECONDARY).size(11.5));
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.add(
                                egui::TextEdit::singleline(&mut self.add_source_image_path)
                                    .desired_width((inner_w - 82.0).max(160.0))
                                    .margin(Margin::symmetric(10, 6)),
                            );
                            if modal_secondary_button(ui, "Browse").clicked() {
                                browse_image = true;
                            }
                        });
                        !self.add_source_image_path.trim().is_empty()
                            && Path::new(self.add_source_image_path.trim()).is_file()
                    }
                    LayerKind::Media => {
                        ui.add_space(10.0);
                        ui.label(RichText::new("Local File").color(TEXT_SECONDARY).size(11.5));
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.add(
                                egui::TextEdit::singleline(&mut self.add_source_media_path)
                                    .desired_width((inner_w - 82.0).max(160.0))
                                    .margin(Margin::symmetric(10, 6)),
                            );
                            if modal_secondary_button(ui, "Browse").clicked() {
                                browse_media = true;
                            }
                        });
                        !self.add_source_media_path.trim().is_empty()
                            && Path::new(self.add_source_media_path.trim()).is_file()
                    }
                    LayerKind::Color => {
                        ui.add_space(10.0);
                        ui.label(RichText::new("Color").color(TEXT_SECONDARY).size(11.5));
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.color_edit_button_srgba_unmultiplied(&mut self.add_source_color);
                            let [r, g, b, _] = self.add_source_color;
                            ui.label(
                                RichText::new(format!("#{r:02X}{g:02X}{b:02X}"))
                                    .color(TEXT_SECONDARY)
                                    .size(12.0),
                            );
                        });
                        true
                    }
                    LayerKind::Text => {
                        ui.add_space(10.0);
                        ui.label(RichText::new("Text").color(TEXT_SECONDARY).size(11.5));
                        ui.add_space(2.0);
                        ui.add(
                            egui::TextEdit::multiline(&mut self.add_source_text)
                                .desired_rows(3)
                                .desired_width(inner_w)
                                .margin(Margin::symmetric(10, 6)),
                        );
                        true
                    }
                    LayerKind::ImageSlideshow => true,
                    LayerKind::NestedScene => {
                        ui.add_space(10.0);
                        ui.label(RichText::new("Scene").color(TEXT_SECONDARY).size(11.5));
                        ui.add_space(2.0);
                        if other_scenes.is_empty() {
                            egui::Frame::new()
                                .fill(BG_STAGE)
                                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(Margin::symmetric(10, 5))
                                .show(ui, |ui| {
                                    ui.set_min_size(Vec2::new((inner_w - 22.0).max(120.0), 18.0));
                                    ui.label(
                                        RichText::new("No other scenes")
                                            .color(TEXT_MUTED)
                                            .size(12.0),
                                    );
                                });
                            false
                        } else {
                            if self.add_source_nested_scene_idx >= other_scenes.len() {
                                self.add_source_nested_scene_idx = 0;
                            }
                            egui::ComboBox::from_id_salt("add_nested_scene_combo")
                                .selected_text(&other_scenes[self.add_source_nested_scene_idx].1)
                                .width(inner_w)
                                .height(260.0)
                                .show_ui(ui, |ui| {
                                    for (i, (_, sname)) in other_scenes.iter().enumerate() {
                                        ui.selectable_value(
                                            &mut self.add_source_nested_scene_idx,
                                            i,
                                            sname,
                                        );
                                    }
                                });
                            true
                        }
                    }
                    _ => {
                        let (list, field_lbl, empty_msg) = match self.add_source_kind {
                            LayerKind::Monitor => {
                                (&self.catalog.monitors, "Display", "No displays found")
                            }
                            LayerKind::Game => (&self.catalog.games, "Window", "No games found"),
                            LayerKind::Window => {
                                (&self.catalog.windows, "Window", "No windows found")
                            }
                            LayerKind::Camera => {
                                (&self.catalog.cameras, "Device", "No cameras found")
                            }
                            _ => (&self.catalog.monitors, "Source", "No sources found"),
                        };

                        ui.add_space(10.0);
                        ui.label(RichText::new(field_lbl).color(TEXT_SECONDARY).size(11.5));
                        ui.add_space(2.0);

                        let combo_w = (inner_w - 34.0).max(180.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if list.is_empty() {
                                egui::Frame::new()
                                    .fill(BG_STAGE)
                                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                    .corner_radius(CornerRadius::same(5))
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.set_min_size(Vec2::new(
                                            (combo_w - 22.0).max(120.0),
                                            18.0,
                                        ));
                                        ui.label(
                                            RichText::new(empty_msg).color(TEXT_MUTED).size(12.0),
                                        );
                                    });
                            } else {
                                if self.add_source_idx >= list.len() {
                                    self.add_source_idx = 0;
                                }
                                egui::ComboBox::from_id_salt("add_source_target_combo")
                                    .selected_text(&list[self.add_source_idx].label)
                                    .width(combo_w)
                                    .height(260.0)
                                    .show_ui(ui, |ui| {
                                        for (i, item) in list.iter().enumerate() {
                                            ui.selectable_value(
                                                &mut self.add_source_idx,
                                                i,
                                                &item.label,
                                            );
                                        }
                                    });
                            }

                            let (ref_rect, ref_resp) =
                                ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                            let ref_fill = if ref_resp.hovered() {
                                Color32::from_rgb(38, 46, 64)
                            } else {
                                BG_SURFACE
                            };
                            ui.painter().rect(
                                ref_rect,
                                CornerRadius::same(5),
                                ref_fill,
                                Stroke::new(1.0_f32, BORDER_CONTROL),
                                StrokeKind::Inside,
                            );
                            paint_icon(
                                ui.painter(),
                                ref_rect.shrink(4.5),
                                ObsIcon::Refresh,
                                if ref_resp.hovered() {
                                    Color32::WHITE
                                } else {
                                    ICON_IDLE
                                },
                            );
                            if ref_resp.on_hover_text("Refresh").clicked() {
                                trigger_refresh = true;
                            }
                        });
                        !list.is_empty()
                    }
                };

                modal_footer_sep(ui, inner_w);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if modal_primary_button(ui, "Add", can_add).clicked() && can_add {
                        confirm_add = true;
                    }
                    if modal_secondary_button(ui, "Cancel").clicked() {
                        should_close = true;
                    }
                });
            },
        );

        if trigger_refresh {
            self.refresh_sources();
        }
        if browse_image {
            self.spawn_native_image_picker(None);
        }
        if browse_media {
            self.spawn_native_media_picker(None);
        }

        if confirm_add {
            let cw = self.profile.width as f32;
            let ch = self.profile.height as f32;
            match self.add_source_kind {
                LayerKind::Image => {
                    let p = self.add_source_image_path.trim().to_string();
                    if Path::new(&p).is_file() {
                        let (iw, ih) = image::image_dimensions(&p)
                            .map(|(w, h)| (w as f32, h as f32))
                            .unwrap_or((512.0, 512.0));
                        let disp_w = iw.min(cw * 0.5);
                        let disp_h = (ih * (disp_w / iw.max(1.0))).round();
                        let layer = ObsLayer {
                            id: next_unique_id("layer"),
                            name: if self.add_source_name.trim().is_empty() {
                                "Image".into()
                            } else {
                                self.add_source_name.trim().into()
                            },
                            kind: LayerKind::Image,
                            source_key: p.clone(),
                            payload: json!({ "path": p }),
                            image_path: p,
                            x: ((cw - disp_w) * 0.5).round(),
                            y: ((ch - disp_h) * 0.5).round(),
                            width: disp_w,
                            height: disp_h,
                            source_width: iw,
                            source_height: ih,
                            show_cursor: false,
                            force_winrt: false,
                            ..ObsLayer::default()
                        };
                        let id = layer.id.clone();
                        self.active_scene_mut().layers.push(layer);
                        self.selected_layer_id = Some(id);
                        self.mark_scene_dirty();
                        should_close = true;
                    }
                }
                LayerKind::Media => {
                    let p = self.add_source_media_path.trim().to_string();
                    if Path::new(&p).is_file() {
                        let layer = ObsLayer {
                            id: next_unique_id("layer"),
                            name: if self.add_source_name.trim().is_empty() {
                                "Media Source".into()
                            } else {
                                self.add_source_name.trim().into()
                            },
                            kind: LayerKind::Media,
                            source_key: p.clone(),
                            payload: json!({ "path": p }),
                            media_path: p,
                            width: cw,
                            height: ch,
                            source_width: cw,
                            source_height: ch,
                            show_cursor: false,
                            force_winrt: false,
                            ..ObsLayer::default()
                        };
                        let id = layer.id.clone();
                        self.active_scene_mut().layers.push(layer);
                        self.selected_layer_id = Some(id);
                        self.mark_scene_dirty();
                        should_close = true;
                    }
                }
                LayerKind::Color => {
                    let layer = ObsLayer {
                        id: next_unique_id("layer"),
                        name: if self.add_source_name.trim().is_empty() {
                            "Color Source".into()
                        } else {
                            self.add_source_name.trim().into()
                        },
                        kind: LayerKind::Color,
                        color_rgba: self.add_source_color,
                        x: ((cw - 640.0) * 0.5).max(0.0).round(),
                        y: ((ch - 360.0) * 0.5).max(0.0).round(),
                        width: 640.0_f32.min(cw),
                        height: 360.0_f32.min(ch),
                        source_width: 640.0,
                        source_height: 360.0,
                        show_cursor: false,
                        force_winrt: false,
                        ..ObsLayer::default()
                    };
                    let id = layer.id.clone();
                    self.active_scene_mut().layers.push(layer);
                    self.selected_layer_id = Some(id.clone());
                    created_generated_id = Some(id);
                    should_close = true;
                }
                LayerKind::Text => {
                    let layer = ObsLayer {
                        id: next_unique_id("layer"),
                        name: if self.add_source_name.trim().is_empty() {
                            "Text (GDI+)".into()
                        } else {
                            self.add_source_name.trim().into()
                        },
                        kind: LayerKind::Text,
                        text_content: self.add_source_text.clone(),
                        x: 80.0,
                        y: 80.0,
                        width: 420.0,
                        height: 96.0,
                        source_width: 420.0,
                        source_height: 96.0,
                        show_cursor: false,
                        force_winrt: false,
                        ..ObsLayer::default()
                    };
                    let id = layer.id.clone();
                    self.active_scene_mut().layers.push(layer);
                    self.selected_layer_id = Some(id.clone());
                    created_generated_id = Some(id);
                    should_close = true;
                }
                LayerKind::ImageSlideshow => {
                    let layer = ObsLayer {
                        id: next_unique_id("layer"),
                        name: if self.add_source_name.trim().is_empty() {
                            "Image Slide Show".into()
                        } else {
                            self.add_source_name.trim().into()
                        },
                        kind: LayerKind::ImageSlideshow,
                        x: ((cw - 640.0) * 0.5).max(0.0).round(),
                        y: ((ch - 360.0) * 0.5).max(0.0).round(),
                        width: 640.0_f32.min(cw),
                        height: 360.0_f32.min(ch),
                        source_width: 640.0,
                        source_height: 360.0,
                        show_cursor: false,
                        force_winrt: false,
                        ..ObsLayer::default()
                    };
                    let id = layer.id.clone();
                    self.active_scene_mut().layers.push(layer);
                    self.selected_layer_id = Some(id.clone());
                    self.edit_source_layer_id = Some(id);
                    self.mark_scene_dirty();
                    should_close = true;
                }
                LayerKind::NestedScene => {
                    if let Some((sid, sname)) =
                        other_scenes.get(self.add_source_nested_scene_idx).cloned()
                    {
                        let layer = ObsLayer {
                            id: next_unique_id("layer"),
                            name: if self.add_source_name.trim().is_empty() {
                                sname
                            } else {
                                self.add_source_name.trim().into()
                            },
                            kind: LayerKind::NestedScene,
                            nested_scene_id: sid,
                            ..ObsLayer::default()
                        };
                        let id = layer.id.clone();
                        self.active_scene_mut().layers.push(layer);
                        self.selected_layer_id = Some(id);
                        self.mark_scene_dirty();
                        should_close = true;
                    }
                }
                _ => {
                    let list = match self.add_source_kind {
                        LayerKind::Monitor => &self.catalog.monitors,
                        LayerKind::Game => &self.catalog.games,
                        LayerKind::Window => &self.catalog.windows,
                        LayerKind::Camera => &self.catalog.cameras,
                        _ => &self.catalog.monitors,
                    };
                    if let Some(cand) = list.get(self.add_source_idx).cloned() {
                        let layer = self.layer_from_candidate(cand, &self.add_source_name);
                        self.push_new_layer(layer);
                        should_close = true;
                    }
                }
            }
        }

        if let Some(lid) = created_generated_id {
            self.regenerate_generated_layer_asset(&lid);
            self.mark_scene_dirty();
        }
        if should_close {
            open = false;
        }
        self.show_add_source_modal = open;
    }

    fn ui_modal_edit_source(&mut self, ctx: &egui::Context) {
        let Some(edit_id) = self.edit_source_layer_id.clone() else {
            return;
        };
        let mut open = true;
        let mut trigger_full_sync = false;
        let mut trigger_transform_only = None;
        let mut trigger_regen_asset = false;
        let mut browse_for_layer = None;
        let mut browse_media_for_layer = None;
        let mut browse_slideshow_for_layer = None;

        let catalog_snapshot = self.catalog.clone();
        let all_scenes_snap: Vec<(String, String)> = self
            .profile
            .scenes
            .iter()
            .map(|s| (s.id.clone(), s.name.clone()))
            .collect();
        let cur_scene_id = self.active_scene().id.clone();
        let groups_snap: Vec<(String, String)> = self
            .active_scene()
            .layers
            .iter()
            .filter(|l| l.kind == LayerKind::Group && l.id != edit_id)
            .map(|l| (l.id.clone(), l.name.clone()))
            .collect();
        show_studio_modal(
            ctx,
            "obs_edit_source_modal",
            "Source Properties",
            Some(ObsIcon::Gear),
            440.0,
            &mut open,
            |ui, inner_w| {
                let Some(layer) = self
                    .active_scene_mut()
                    .layers
                    .iter_mut()
                    .find(|l| l.id == edit_id)
                else {
                    return;
                };

                ui.label(RichText::new("Name").color(TEXT_SECONDARY).size(11.5));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut layer.name)
                            .desired_width(inner_w)
                            .margin(Margin::symmetric(8, 6)),
                    )
                    .changed()
                {
                    trigger_transform_only = Some(layer.clone());
                }
                ui.add_space(4.0);
                ui.separator();

                match layer.kind {
                    LayerKind::Monitor => {
                        let cur_lbl = catalog_snapshot
                            .monitors
                            .iter()
                            .find(|m| m.key == layer.source_key)
                            .map_or(layer.source_key.as_str(), |m| m.label.as_str());
                        ui.label(RichText::new("Display").color(TEXT_SECONDARY).size(12.0));
                        egui::ComboBox::from_id_salt("edit_mon_combo")
                            .selected_text(cur_lbl)
                            .width(360.0)
                            .show_ui(ui, |ui| {
                                for m in &catalog_snapshot.monitors {
                                    if ui
                                        .selectable_label(layer.source_key == m.key, &m.label)
                                        .clicked()
                                    {
                                        layer.source_key = m.key.clone();
                                        layer.payload = m.payload.clone();
                                        layer.source_width = m.source_width;
                                        layer.source_height = m.source_height;
                                        trigger_full_sync = true;
                                    }
                                }
                            });
                        if ui.checkbox(&mut layer.show_cursor, "Show Cursor").changed() {
                            trigger_full_sync = true;
                        }
                    }
                    LayerKind::Game => {
                        let cur_lbl = catalog_snapshot
                            .games
                            .iter()
                            .find(|g| g.key == layer.source_key)
                            .map_or(layer.name.as_str(), |g| g.label.as_str());
                        ui.label(RichText::new("Game").color(TEXT_SECONDARY).size(12.0));
                        egui::ComboBox::from_id_salt("edit_game_combo")
                            .selected_text(cur_lbl)
                            .width(360.0)
                            .show_ui(ui, |ui| {
                                for g in &catalog_snapshot.games {
                                    if ui
                                        .selectable_label(layer.source_key == g.key, &g.label)
                                        .clicked()
                                    {
                                        layer.source_key = g.key.clone();
                                        layer.payload = g.payload.clone();
                                        layer.source_width = g.source_width;
                                        layer.source_height = g.source_height;
                                        trigger_full_sync = true;
                                    }
                                }
                            });
                        if ui
                            .checkbox(&mut layer.forbid_game_inject, "Anti-Cheat Safe")
                            .changed()
                        {
                            trigger_full_sync = true;
                        }
                    }
                    LayerKind::Window => {
                        let cur_lbl = catalog_snapshot
                            .windows
                            .iter()
                            .find(|w| w.key == layer.source_key)
                            .map_or(layer.name.as_str(), |w| w.label.as_str());
                        ui.label(RichText::new("Window").color(TEXT_SECONDARY).size(12.0));
                        egui::ComboBox::from_id_salt("edit_win_combo")
                            .selected_text(cur_lbl)
                            .width(360.0)
                            .show_ui(ui, |ui| {
                                for w in &catalog_snapshot.windows {
                                    if ui
                                        .selectable_label(layer.source_key == w.key, &w.label)
                                        .clicked()
                                    {
                                        layer.source_key = w.key.clone();
                                        layer.payload = w.payload.clone();
                                        layer.source_width = w.source_width;
                                        layer.source_height = w.source_height;
                                        trigger_full_sync = true;
                                    }
                                }
                            });
                        if ui
                            .checkbox(&mut layer.force_winrt, "Window Capture Compatibility")
                            .changed()
                        {
                            trigger_full_sync = true;
                        }
                    }
                    LayerKind::Camera => {
                        let cur_lbl = catalog_snapshot
                            .cameras
                            .iter()
                            .find(|c| c.key == layer.source_key)
                            .map_or(layer.name.as_str(), |c| c.label.as_str());
                        ui.label(RichText::new("Camera").color(TEXT_SECONDARY).size(12.0));
                        egui::ComboBox::from_id_salt("edit_cam_combo")
                            .selected_text(cur_lbl)
                            .width(360.0)
                            .show_ui(ui, |ui| {
                                for c in &catalog_snapshot.cameras {
                                    if ui
                                        .selectable_label(layer.source_key == c.key, &c.label)
                                        .clicked()
                                    {
                                        layer.source_key = c.key.clone();
                                        layer.payload = c.payload.clone();
                                        trigger_full_sync = true;
                                    }
                                }
                            });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Resolution").color(TEXT_SECONDARY).size(12.0));
                            if ui
                                .add(
                                    egui::DragValue::new(&mut layer.source_width)
                                        .range(320.0..=3840.0)
                                        .fixed_decimals(0),
                                )
                                .changed()
                            {
                                trigger_full_sync = true;
                            }
                            ui.label("x");
                            if ui
                                .add(
                                    egui::DragValue::new(&mut layer.source_height)
                                        .range(240.0..=2160.0)
                                        .fixed_decimals(0),
                                )
                                .changed()
                            {
                                trigger_full_sync = true;
                            }
                            ui.label(RichText::new("FPS").color(TEXT_SECONDARY).size(12.0));
                            if ui
                                .add(egui::DragValue::new(&mut layer.camera_fps).range(15..=60))
                                .changed()
                            {
                                trigger_full_sync = true;
                            }
                        });
                    }
                    LayerKind::Image => {
                        ui.label(RichText::new("Image File").color(TEXT_SECONDARY).size(12.0));
                        ui.horizontal(|ui| {
                            if ui.text_edit_singleline(&mut layer.image_path).changed() {
                                trigger_full_sync = true;
                            }
                            if ui.button("Browse").clicked() {
                                browse_for_layer = Some(layer.id.clone());
                            }
                        });
                    }
                    LayerKind::Media => {
                        ui.label(RichText::new("Local File").color(TEXT_SECONDARY).size(12.0));
                        ui.horizontal(|ui| {
                            if ui.text_edit_singleline(&mut layer.media_path).changed() {
                                layer.source_key = layer.media_path.clone();
                                layer.payload = json!({ "path": layer.media_path });
                                trigger_full_sync = true;
                            }
                            if ui.button("Browse").clicked() {
                                browse_media_for_layer = Some(layer.id.clone());
                            }
                        });
                        if ui.checkbox(&mut layer.media_loop, "Loop").changed() {
                            trigger_full_sync = true;
                        }
                        if ui
                            .checkbox(&mut layer.media_hard_decode, "Hardware Decoding")
                            .changed()
                        {
                            trigger_full_sync = true;
                        }
                        if ui
                            .checkbox(
                                &mut layer.media_restart_on_active,
                                "Restart playback when source becomes active",
                            )
                            .changed()
                        {
                            trigger_full_sync = true;
                        }
                        ui.horizontal(|ui| {
                            ui.label("Volume");
                            if ui
                                .add(egui::Slider::new(&mut layer.media_volume, 0.0..=2.0))
                                .changed()
                            {
                                trigger_full_sync = true;
                            }
                            if ui.checkbox(&mut layer.media_muted, "Mute").changed() {
                                trigger_full_sync = true;
                            }
                        });
                    }
                    LayerKind::Color => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Color").color(TEXT_SECONDARY).size(12.0));
                            if ui
                                .color_edit_button_srgba_unmultiplied(&mut layer.color_rgba)
                                .changed()
                            {
                                trigger_regen_asset = true;
                            }
                        });
                    }
                    LayerKind::Text => {
                        ui.label(RichText::new("Text").color(TEXT_SECONDARY).size(12.0));
                        if ui
                            .add(
                                egui::TextEdit::multiline(&mut layer.text_content)
                                    .desired_rows(3)
                                    .desired_width(f32::INFINITY),
                            )
                            .changed()
                        {
                            trigger_regen_asset = true;
                        }
                        ui.horizontal(|ui| {
                            ui.label("Font");
                            let fonts = [
                                "Segoe UI", "Arial", "Impact", "Consolas", "Calibri", "Georgia",
                                "Verdana",
                            ];
                            egui::ComboBox::from_id_salt("edit_text_font_combo")
                                .selected_text(&layer.text_font_family)
                                .width(150.0)
                                .show_ui(ui, |ui| {
                                    for f in fonts {
                                        if ui
                                            .selectable_value(
                                                &mut layer.text_font_family,
                                                f.to_string(),
                                                f,
                                            )
                                            .changed()
                                        {
                                            trigger_regen_asset = true;
                                        }
                                    }
                                });
                            ui.label("Size");
                            if ui
                                .add(
                                    egui::DragValue::new(&mut layer.text_font_size)
                                        .range(12..=200)
                                        .suffix(" px"),
                                )
                                .changed()
                            {
                                trigger_regen_asset = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut layer.text_bold, "Bold").changed() {
                                trigger_regen_asset = true;
                            }
                            if ui.checkbox(&mut layer.text_italic, "Italic").changed() {
                                trigger_regen_asset = true;
                            }
                            if ui.checkbox(&mut layer.text_outline, "Outline").changed() {
                                trigger_regen_asset = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Color");
                            if ui
                                .color_edit_button_srgba_unmultiplied(&mut layer.text_color)
                                .changed()
                            {
                                trigger_regen_asset = true;
                            }
                            ui.label("Outline");
                            if ui
                                .color_edit_button_srgba_unmultiplied(&mut layer.text_outline_color)
                                .changed()
                            {
                                trigger_regen_asset = true;
                            }
                            ui.label("Background");
                            if ui
                                .color_edit_button_srgba_unmultiplied(&mut layer.text_bg_color)
                                .changed()
                            {
                                trigger_regen_asset = true;
                            }
                        });
                    }
                    LayerKind::ImageSlideshow => {
                        ui.horizontal(|ui| {
                            ui.label("Interval");
                            if ui
                                .add(
                                    egui::DragValue::new(&mut layer.slideshow_interval_sec)
                                        .range(1.0..=120.0)
                                        .speed(0.5)
                                        .suffix(" s"),
                                )
                                .changed()
                            {
                                trigger_full_sync = true;
                            }
                            if ui.checkbox(&mut layer.slideshow_loop, "Loop").changed() {
                                trigger_full_sync = true;
                            }
                            if ui.button("Add Files").clicked() {
                                browse_slideshow_for_layer = Some(layer.id.clone());
                            }
                        });
                        let mut remove_slide = None;
                        egui::ScrollArea::vertical()
                            .id_salt("edit_slideshow_list")
                            .max_height(100.0)
                            .show(ui, |ui| {
                                for (i, p) in layer.slideshow_paths.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        let short = Path::new(p)
                                            .file_name()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or(p);
                                        ui.label(RichText::new(short).size(11.5));
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if ui.small_button("X").clicked() {
                                                    remove_slide = Some(i);
                                                }
                                            },
                                        );
                                    });
                                }
                            });
                        if let Some(i) = remove_slide {
                            layer.slideshow_paths.remove(i);
                            if layer.slideshow_index >= layer.slideshow_paths.len() {
                                layer.slideshow_index = 0;
                            }
                            layer.image_path = layer
                                .slideshow_paths
                                .get(layer.slideshow_index)
                                .cloned()
                                .unwrap_or_default();
                            trigger_full_sync = true;
                        }
                    }
                    LayerKind::NestedScene => {
                        let cur_name = all_scenes_snap
                            .iter()
                            .find(|(id, _)| *id == layer.nested_scene_id)
                            .map_or("Select scene", |(_, n)| n.as_str());
                        egui::ComboBox::from_label("Scene")
                            .selected_text(cur_name)
                            .width(260.0)
                            .show_ui(ui, |ui| {
                                for (sid, sname) in &all_scenes_snap {
                                    if *sid == cur_scene_id {
                                        continue;
                                    }
                                    if ui
                                        .selectable_label(layer.nested_scene_id == *sid, sname)
                                        .clicked()
                                    {
                                        layer.nested_scene_id = sid.clone();
                                        trigger_full_sync = true;
                                    }
                                }
                            });
                    }
                    LayerKind::Group => {
                        ui.label(
                            RichText::new("Assign sources to this group from their Properties.")
                                .color(TEXT_MUTED)
                                .size(11.5),
                        );
                    }
                }

                if layer.kind != LayerKind::Group && !groups_snap.is_empty() {
                    ui.add_space(4.0);
                    let cur_grp = layer
                        .group_id
                        .as_deref()
                        .and_then(|gid| {
                            groups_snap
                                .iter()
                                .find(|(id, _)| id == gid)
                                .map(|(_, n)| n.as_str())
                        })
                        .unwrap_or("None");
                    egui::ComboBox::from_label("Group")
                        .selected_text(cur_grp)
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(layer.group_id.is_none(), "None")
                                .clicked()
                            {
                                layer.group_id = None;
                                trigger_full_sync = true;
                            }
                            for (gid, gname) in &groups_snap {
                                if ui
                                    .selectable_label(
                                        layer.group_id.as_deref() == Some(gid.as_str()),
                                        gname,
                                    )
                                    .clicked()
                                {
                                    layer.group_id = Some(gid.clone());
                                    trigger_full_sync = true;
                                }
                            }
                        });
                }

                ui.separator();
                ui.label(RichText::new("Transform & Crop").strong().size(12.5));
                let mut t_mod = false;
                egui::Grid::new("crop_transform_grid")
                    .num_columns(4)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("X");
                        t_mod |= ui
                            .add(egui::DragValue::new(&mut layer.x).fixed_decimals(0))
                            .changed();
                        ui.label("Y");
                        t_mod |= ui
                            .add(egui::DragValue::new(&mut layer.y).fixed_decimals(0))
                            .changed();
                        ui.end_row();

                        ui.label("Width");
                        t_mod |= ui
                            .add(
                                egui::DragValue::new(&mut layer.width)
                                    .range(32.0..=7680.0)
                                    .fixed_decimals(0),
                            )
                            .changed();
                        ui.label("Height");
                        t_mod |= ui
                            .add(
                                egui::DragValue::new(&mut layer.height)
                                    .range(32.0..=7680.0)
                                    .fixed_decimals(0),
                            )
                            .changed();
                        ui.end_row();

                        ui.label("Crop Left");
                        t_mod |= ui
                            .add(
                                egui::DragValue::new(&mut layer.crop_left)
                                    .range(0.0..=3000.0)
                                    .fixed_decimals(0),
                            )
                            .changed();
                        ui.label("Crop Right");
                        t_mod |= ui
                            .add(
                                egui::DragValue::new(&mut layer.crop_right)
                                    .range(0.0..=3000.0)
                                    .fixed_decimals(0),
                            )
                            .changed();
                        ui.end_row();

                        ui.label("Crop Top");
                        t_mod |= ui
                            .add(
                                egui::DragValue::new(&mut layer.crop_top)
                                    .range(0.0..=3000.0)
                                    .fixed_decimals(0),
                            )
                            .changed();
                        ui.label("Crop Bottom");
                        t_mod |= ui
                            .add(
                                egui::DragValue::new(&mut layer.crop_bottom)
                                    .range(0.0..=3000.0)
                                    .fixed_decimals(0),
                            )
                            .changed();
                        ui.end_row();
                    });

                if t_mod {
                    trigger_transform_only = Some(layer.clone());
                }
            },
        );

        if let Some(lid) = browse_for_layer {
            self.spawn_native_image_picker(Some(lid));
        }
        if let Some(lid) = browse_media_for_layer {
            self.spawn_native_media_picker(Some(lid));
        }
        if let Some(lid) = browse_slideshow_for_layer {
            self.spawn_native_slideshow_picker(lid);
        }
        if trigger_regen_asset {
            self.regenerate_generated_layer_asset(&edit_id);
            self.mark_scene_dirty();
        } else if trigger_full_sync {
            self.mark_scene_dirty();
        } else if let Some(l) = trigger_transform_only {
            self.pending_auto_frame_layers.remove(&l.id);
            self.push_single_layer_transform(&l);
            self.save_profile();
        }
        if !open {
            self.edit_source_layer_id = None;
        }
    }

    fn ui_modal_source_filters(&mut self, ctx: &egui::Context) {
        let Some(layer_id) = self.edit_source_filters_layer_id.clone() else {
            return;
        };
        let layer_name = self
            .active_scene()
            .layers
            .iter()
            .find(|l| l.id == layer_id)
            .map(|l| layer_display_name(&l.name).to_string())
            .unwrap_or_else(|| "Source".into());

        let mut open = true;
        let mut changed = false;
        let mut browse_lut: Option<(String, String)> = None;

        let mut sel_flt_id = self.selected_visual_filter_id.clone();

        show_studio_modal(
            ctx,
            "obs_source_filters_modal",
            format!("Filters for '{layer_name}'"),
            Some(ObsIcon::Filters),
            572.0,
            &mut open,
            |ui, _inner_w| {
                let Some(layer) = self
                    .active_scene_mut()
                    .layers
                    .iter_mut()
                    .find(|l| l.id == layer_id)
                else {
                    return;
                };

                ui.horizontal_top(|ui| {
                    // Left column: Effect Filters stack + [+] [Trash]
                    ui.vertical(|ui| {
                        ui.set_width(185.0);
                        ui.label(RichText::new("Effect Filters").strong().size(12.0));
                        egui::Frame::new()
                            .fill(BG_STAGE)
                            .stroke(Stroke::new(1.0_f32, BORDER_DOCK))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(Margin::same(4))
                            .show(ui, |ui| {
                                ui.set_min_height(210.0);
                                if layer.filters.is_empty() {
                                    ui.label(
                                        RichText::new("No filters").color(TEXT_MUTED).size(11.5),
                                    );
                                }
                                let mut toggle_en = None;
                                for (i, flt) in layer.filters.iter().enumerate() {
                                    let is_sel = sel_flt_id.as_deref() == Some(flt.id.as_str());
                                    ui.horizontal(|ui| {
                                        let eye_icon = if flt.enabled {
                                            ObsIcon::EyeOpen
                                        } else {
                                            ObsIcon::EyeClosed
                                        };
                                        if icon_button(
                                            ui,
                                            eye_icon,
                                            22.0,
                                            if flt.enabled {
                                                TEXT_PRIMARY
                                            } else {
                                                TEXT_MUTED
                                            },
                                            BG_ROW_HOVER,
                                            if flt.enabled { "Disable" } else { "Enable" },
                                        )
                                        .clicked()
                                        {
                                            toggle_en = Some(i);
                                        }
                                        if ui.selectable_label(is_sel, &flt.name).clicked() {
                                            sel_flt_id = Some(flt.id.clone());
                                        }
                                    });
                                }
                                if let Some(i) = toggle_en {
                                    layer.filters[i].enabled = !layer.filters[i].enabled;
                                    changed = true;
                                }
                            });

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let add_flt_id = Id::new("obs_add_vfilter_popup");
                            let add_btn = icon_button(
                                ui,
                                ObsIcon::Plus,
                                26.0,
                                TEXT_PRIMARY,
                                BG_ROW_HOVER,
                                "Add filter",
                            );
                            if add_btn.clicked() {
                                ui.memory_mut(|m| m.toggle_popup(add_flt_id));
                            }
                            let mut add_kind = None;
                            egui::popup_above_or_below_widget(
                                ui,
                                add_flt_id,
                                &add_btn,
                                egui::AboveOrBelow::Above,
                                egui::PopupCloseBehavior::CloseOnClickOutside,
                                |ui| {
                                    ui.set_min_width(160.0);
                                    for kind in VisualFilterKind::ALL {
                                        if ui.button(kind.label()).clicked() {
                                            add_kind = Some(kind);
                                            ui.close_menu();
                                        }
                                    }
                                },
                            );
                            if let Some(kind) = add_kind {
                                let nf = VisualFilterConfig::new(next_unique_id("vflt"), kind);
                                sel_flt_id = Some(nf.id.clone());
                                layer.filters.push(nf);
                                changed = true;
                            }

                            let sel_pos = sel_flt_id
                                .as_deref()
                                .and_then(|sid| layer.filters.iter().position(|f| f.id == sid));
                            if icon_button(
                                ui,
                                ObsIcon::Trash,
                                26.0,
                                if sel_pos.is_some() {
                                    ICON_IDLE
                                } else {
                                    TEXT_MUTED
                                },
                                BG_ROW_HOVER,
                                "Remove filter",
                            )
                            .clicked()
                                && let Some(p) = sel_pos
                            {
                                layer.filters.remove(p);
                                sel_flt_id = layer.filters.first().map(|f| f.id.clone());
                                changed = true;
                            }
                        });
                    });

                    ui.separator();

                    // Right column: live MediaSDK parameters for selected filter
                    ui.vertical(|ui| {
                        ui.set_min_width(330.0);
                        let sel_flt = sel_flt_id
                            .as_deref()
                            .and_then(|sid| layer.filters.iter_mut().find(|f| f.id == sid));
                        let Some(flt) = sel_flt else {
                            ui.label(
                                RichText::new("Select or add a filter")
                                    .color(TEXT_MUTED)
                                    .size(12.0),
                            );
                            return;
                        };
                        ui.label(RichText::new(&flt.name).strong().size(13.0));
                        ui.separator();

                        match flt.kind {
                            VisualFilterKind::ChromaKey => {
                                ui.horizontal(|ui| {
                                    ui.label("Key Color");
                                    changed |= ui
                                        .color_edit_button_srgba_unmultiplied(&mut flt.color)
                                        .changed();
                                    for (lbl, rgb) in [
                                        ("Green", [0, 255, 0, 255]),
                                        ("Blue", [0, 0, 255, 255]),
                                        ("Magenta", [255, 0, 255, 255]),
                                    ] {
                                        if ui.small_button(lbl).clicked() {
                                            flt.color = rgb;
                                            changed = true;
                                        }
                                    }
                                });
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.similarity, 0.0..=100.0)
                                            .text("Similarity"),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.smoothness, 0.0..=100.0)
                                            .text("Smoothness"),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.spill, 0.0..=100.0)
                                            .text("Spill Reduction"),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.opacity, 0.0..=100.0)
                                            .text("Opacity"),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.contrast, -100.0..=100.0)
                                            .text("Contrast"),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.brightness, -100.0..=100.0)
                                            .text("Brightness"),
                                    )
                                    .changed();
                            }
                            VisualFilterKind::ColorCorrection => {
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.gamma, -100.0..=100.0)
                                            .text("Gamma"),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.contrast, -100.0..=100.0)
                                            .text("Contrast"),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.brightness, -100.0..=100.0)
                                            .text("Brightness"),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.saturation, -100.0..=100.0)
                                            .text("Saturation"),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.hue_shift, -180.0..=180.0)
                                            .text("Hue Shift"),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.opacity, 0.0..=100.0)
                                            .text("Opacity"),
                                    )
                                    .changed();
                            }
                            VisualFilterKind::Sharpen => {
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.sharpness, 0.0..=1.0)
                                            .text("Sharpness"),
                                    )
                                    .changed();
                            }
                            VisualFilterKind::RoundedCorners => {
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.radius, 0.0..=240.0)
                                            .suffix(" px")
                                            .text("Radius"),
                                    )
                                    .changed();
                            }
                            VisualFilterKind::Border => {
                                ui.horizontal(|ui| {
                                    ui.label("Color");
                                    changed |= ui
                                        .color_edit_button_srgba_unmultiplied(&mut flt.color)
                                        .changed();
                                });
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.border_width, 0.0..=48.0)
                                            .suffix(" px")
                                            .text("Width"),
                                    )
                                    .changed();
                            }
                            VisualFilterKind::ApplyLut => {
                                ui.label("LUT File (.cube / .png)");
                                ui.horizontal(|ui| {
                                    changed |= ui.text_edit_singleline(&mut flt.lut_path).changed();
                                    if ui.button("Browse").clicked() {
                                        browse_lut = Some((layer_id.clone(), flt.id.clone()));
                                    }
                                });
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut flt.lut_amount, 0.0..=1.0)
                                            .text("Amount"),
                                    )
                                    .changed();
                            }
                        }
                    });
                });
            },
        );

        self.selected_visual_filter_id = sel_flt_id;
        if let Some((lid, fid)) = browse_lut {
            self.spawn_native_lut_picker(lid, fid);
        }
        if changed {
            self.mark_scene_dirty();
        }
        if !open {
            self.edit_source_filters_layer_id = None;
        }
    }

    fn ui_modal_add_audio(&mut self, ctx: &egui::Context) {
        if !self.show_add_audio_modal {
            return;
        }
        let mut open = self.show_add_audio_modal;
        let mut close_now = false;
        let mut trigger_refresh = false;
        let mut add_selected: Option<AudioCandidate> = None;

        let (audio_modal_title, audio_modal_icon) = if self.add_audio_kind_locked {
            match self.add_audio_kind {
                AudioChannelKind::Mic => ("Create Audio Input Capture", ObsIcon::Mic),
                AudioChannelKind::Speaker => ("Create Audio Output Capture", ObsIcon::SpeakerOn),
                AudioChannelKind::App => ("Create Application Audio Capture", ObsIcon::AppAudio),
            }
        } else {
            ("Add Audio", ObsIcon::SpeakerOn)
        };

        show_studio_modal(
            ctx,
            "obs_add_audio_modal",
            audio_modal_title,
            Some(audio_modal_icon),
            428.0,
            &mut open,
            |ui, inner_w| {
                if !self.add_audio_kind_locked {
                    // Full-width recessed 3-way segmented switcher when opened from Audio Mixer '+'
                    egui::Frame::new()
                        .fill(BG_STAGE)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(3))
                        .show(ui, |ui| {
                            ui.set_width((inner_w - 8.0).max(240.0));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                let seg_w = ((inner_w - 14.0) / 3.0).floor().max(80.0);
                                for (kind, icon, lbl) in [
                                    (AudioChannelKind::Mic, ObsIcon::Mic, "Microphone"),
                                    (
                                        AudioChannelKind::Speaker,
                                        ObsIcon::SpeakerOn,
                                        "Desktop Audio",
                                    ),
                                    (AudioChannelKind::App, ObsIcon::AppAudio, "App Audio"),
                                ] {
                                    if segmented_icon_tab(
                                        ui,
                                        icon,
                                        lbl,
                                        self.add_audio_kind == kind,
                                        seg_w,
                                        28.0,
                                    )
                                    .clicked()
                                    {
                                        self.add_audio_kind = kind;
                                        self.add_audio_idx = 0;
                                        self.add_audio_name = kind.label().to_string();
                                    }
                                }
                            });
                        });
                    ui.add_space(12.0);
                }

                ui.label(RichText::new("Name").color(TEXT_SECONDARY).size(11.5));
                ui.add_space(2.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.add_audio_name)
                        .desired_width(inner_w)
                        .margin(Margin::symmetric(10, 6)),
                );

                let list: &[AudioCandidate] = match self.add_audio_kind {
                    AudioChannelKind::Mic => &self.catalog.mics,
                    AudioChannelKind::Speaker => &self.catalog.speakers,
                    AudioChannelKind::App => &self.catalog.app_audios,
                };

                ui.add_space(10.0);
                let dev_field_lbl = if self.add_audio_kind == AudioChannelKind::App {
                    "Application"
                } else {
                    "Device"
                };
                ui.label(
                    RichText::new(dev_field_lbl)
                        .color(TEXT_SECONDARY)
                        .size(11.5),
                );
                ui.add_space(2.0);

                let combo_w = (inner_w - 34.0).max(180.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if list.is_empty() {
                        let empty_msg = if self.add_audio_kind == AudioChannelKind::App
                            && !self.catalog.app_audio_supported
                        {
                            "Not supported"
                        } else if self.add_audio_kind == AudioChannelKind::App {
                            "No apps found"
                        } else {
                            "No devices found"
                        };
                        egui::Frame::new()
                            .fill(BG_STAGE)
                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(Margin::symmetric(10, 5))
                            .show(ui, |ui| {
                                ui.set_min_size(Vec2::new((combo_w - 22.0).max(120.0), 18.0));
                                ui.label(RichText::new(empty_msg).color(TEXT_MUTED).size(12.0));
                            });
                    } else {
                        if self.add_audio_idx >= list.len() {
                            self.add_audio_idx = 0;
                        }
                        egui::ComboBox::from_id_salt("add_audio_dev_combo")
                            .selected_text(&list[self.add_audio_idx].label)
                            .width(combo_w)
                            .height(260.0)
                            .show_ui(ui, |ui| {
                                for (i, d) in list.iter().enumerate() {
                                    ui.selectable_value(&mut self.add_audio_idx, i, &d.label);
                                }
                            });
                    }

                    let (ref_rect, ref_resp) =
                        ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    let ref_fill = if ref_resp.hovered() {
                        Color32::from_rgb(38, 46, 64)
                    } else {
                        BG_SURFACE
                    };
                    ui.painter().rect(
                        ref_rect,
                        CornerRadius::same(5),
                        ref_fill,
                        Stroke::new(1.0_f32, BORDER_CONTROL),
                        StrokeKind::Inside,
                    );
                    paint_icon(
                        ui.painter(),
                        ref_rect.shrink(4.5),
                        ObsIcon::Refresh,
                        if ref_resp.hovered() {
                            Color32::WHITE
                        } else {
                            ICON_IDLE
                        },
                    );
                    if ref_resp.on_hover_text("Refresh").clicked() {
                        trigger_refresh = true;
                    }
                });

                modal_footer_sep(ui, inner_w);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let can_add = !list.is_empty();
                    if modal_primary_button(ui, "Add", can_add).clicked() && can_add {
                        add_selected = Some(list[self.add_audio_idx].clone());
                    }
                    if modal_secondary_button(ui, "Cancel").clicked() {
                        close_now = true;
                    }
                });
            },
        );

        if trigger_refresh {
            self.refresh_sources();
        }
        if let Some(cand) = add_selected {
            let target = (cand.kind == AudioChannelKind::App)
                .then(|| app_target_from_audio_payload(&cand.payload, &cand.id, &cand.label));
            self.profile.audio_channels.push(ObsAudioChannel {
                id: next_unique_id("aud"),
                name: if self.add_audio_name.trim().is_empty() {
                    cand.label.clone()
                } else {
                    self.add_audio_name.trim().into()
                },
                kind: cand.kind,
                device_id: cand.id,
                device_payload: cand.payload,
                target,
                ans_option: 0,
                agc_option: 1,
                ..ObsAudioChannel::default()
            });
            self.mark_scene_dirty();
            close_now = true;
        }
        if close_now {
            open = false;
        }
        self.show_add_audio_modal = open;
    }

    fn ui_modal_edit_audio(&mut self, ctx: &egui::Context) {
        let Some(edit_aid) = self.edit_audio_channel_id.clone() else {
            return;
        };
        let ch_name = self
            .profile
            .audio_channels
            .iter()
            .find(|c| c.id == edit_aid)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Audio".into());
        let mut open = true;
        let mut close_ok = false;
        let mut full_resync = false;
        let mut fast_update = None;
        let catalog_snap = self.catalog.clone();

        // Clean OBS Audio Device Properties layout (Ref Image 4)
        show_studio_modal(
            ctx,
            "obs_edit_audio_modal",
            format!("Properties for '{ch_name}'"),
            Some(ObsIcon::Gear),
            480.0,
            &mut open,
            |ui, inner_w| {
                let Some(ch) = self
                    .profile
                    .audio_channels
                    .iter_mut()
                    .find(|c| c.id == edit_aid)
                else {
                    return;
                };

                let list: &[AudioCandidate] = match ch.kind {
                    AudioChannelKind::Mic => &catalog_snap.mics,
                    AudioChannelKind::Speaker => &catalog_snap.speakers,
                    AudioChannelKind::App => &catalog_snap.app_audios,
                };
                let cur_dev_lbl = if ch.device_id == DEFAULT_AUDIO_DEVICE_ID {
                    let resolved = resolve_audio_channel_device_label(ch, &catalog_snap);
                    if resolved != "Default" && !resolved.is_empty() {
                        format!("Default ({resolved})")
                    } else {
                        "Default".to_string()
                    }
                } else {
                    resolve_audio_channel_device_label(ch, &catalog_snap)
                };
                let cur_app_exe = ch
                    .effective_app_target()
                    .map(|t| t.exe_name)
                    .unwrap_or_default();

                let field_lbl = if ch.kind == AudioChannelKind::App {
                    "Application"
                } else {
                    "Device"
                };
                let lbl_w = 78.0_f32;
                let ctrl_w = (inner_w - lbl_w - 8.0).max(200.0);
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [lbl_w, 24.0],
                        egui::Label::new(RichText::new(field_lbl).color(TEXT_SECONDARY).size(12.0)),
                    );
                    egui::ComboBox::from_id_salt("edit_audio_dev_combo")
                        .selected_text(&cur_dev_lbl)
                        .width(ctrl_w)
                        .height(320.0)
                        .show_ui(ui, |ui| {
                            for d in list {
                                let is_selected = if ch.kind == AudioChannelKind::App {
                                    ch.device_id == d.id
                                        || (!cur_app_exe.is_empty()
                                            && app_target_from_audio_payload(
                                                &d.payload, &d.id, &d.label,
                                            )
                                            .exe_name
                                            .eq_ignore_ascii_case(&cur_app_exe))
                                } else {
                                    ch.device_id == d.id
                                };
                                if ui.selectable_label(is_selected, &d.label).clicked() {
                                    ch.device_id = d.id.clone();
                                    ch.device_payload = d.payload.clone();
                                    ch.target = (ch.kind == AudioChannelKind::App).then(|| {
                                        app_target_from_audio_payload(&d.payload, &d.id, &d.label)
                                    });
                                    full_resync = true;
                                }
                            }
                        });
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [lbl_w, 24.0],
                        egui::Label::new(RichText::new("Name").color(TEXT_SECONDARY).size(12.0)),
                    );
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut ch.name)
                                .desired_width(ctrl_w)
                                .margin(Margin::symmetric(8, 5)),
                        )
                        .changed()
                    {
                        fast_update = Some(ch.clone());
                    }
                });

                modal_footer_sep(ui, inner_w);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if modal_primary_button(ui, "OK", true).clicked() {
                        close_ok = true;
                    }
                });
            },
        );

        if full_resync {
            self.mark_scene_dirty();
        } else if let Some(ch) = fast_update {
            self.push_single_audio_channel(&ch);
            self.save_profile();
        }
        if !open || close_ok {
            self.edit_audio_channel_id = None;
        }
    }

    fn ui_modal_audio_filters(&mut self, ctx: &egui::Context) {
        let Some(aid) = self.edit_audio_filters_channel_id.clone() else {
            return;
        };
        let ch_name = self
            .profile
            .audio_channels
            .iter()
            .find(|c| c.id == aid)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Audio".into());
        let mut open = true;
        let mut fast_update = None;

        show_studio_modal(
            ctx,
            "obs_audio_filters_modal",
            format!("Filters for '{ch_name}'"),
            Some(ObsIcon::Filters),
            396.0,
            &mut open,
            |ui, _inner_w| {
                let Some(ch) = self.profile.audio_channels.iter_mut().find(|c| c.id == aid) else {
                    return;
                };
                let mut f_mod = false;

                let ans_label = match ch.ans_option {
                    1 => "Low",
                    2 => "Medium",
                    3 => "High",
                    5 => "Auto",
                    _ => "Off",
                };
                egui::ComboBox::from_label("Noise Suppression")
                    .selected_text(ans_label)
                    .show_ui(ui, |ui| {
                        for (val, txt) in [
                            (0, "Off"),
                            (5, "Auto"),
                            (1, "Low"),
                            (2, "Medium"),
                            (3, "High"),
                        ] {
                            f_mod |= ui.selectable_value(&mut ch.ans_option, val, txt).changed();
                        }
                    });

                let agc_label = match ch.agc_option {
                    2 => "On",
                    1 => "Off",
                    _ => "Auto",
                };
                egui::ComboBox::from_label("Auto Gain Control")
                    .selected_text(agc_label)
                    .show_ui(ui, |ui| {
                        for (val, txt) in [(0, "Auto"), (1, "Off"), (2, "On")] {
                            f_mod |= ui.selectable_value(&mut ch.agc_option, val, txt).changed();
                        }
                    });

                let aec_label = match ch.aec_option {
                    1 => "On",
                    2 => "Auto",
                    _ => "Off",
                };
                egui::ComboBox::from_label("Echo Cancellation")
                    .selected_text(aec_label)
                    .show_ui(ui, |ui| {
                        for (val, txt) in [(0, "Off"), (1, "On"), (2, "Auto")] {
                            f_mod |= ui.selectable_value(&mut ch.aec_option, val, txt).changed();
                        }
                    });

                ui.add_space(4.0);
                f_mod |= ui.checkbox(&mut ch.mono, "Downmix to Mono").changed();

                if f_mod {
                    fast_update = Some(ch.clone());
                }
            },
        );

        if let Some(ch) = fast_update {
            self.push_single_audio_channel(&ch);
            // Re-sync audio pipeline when DSP filters change so pure WASAPI <-> Lyrax toggles cleanly
            if ch.kind == AudioChannelKind::Mic {
                self.mark_scene_dirty();
            }
            self.save_profile();
        }
        if !open {
            self.edit_audio_filters_channel_id = None;
        }
    }

    fn ui_modal_advanced_audio_properties(&mut self, ctx: &egui::Context) {
        if !self.show_advanced_audio_modal {
            return;
        }
        let mut open = self.show_advanced_audio_modal;
        let mut updated_indices: Vec<usize> = Vec::new();

        show_studio_modal(
            ctx,
            "obs_advanced_audio_modal",
            "Advanced Audio Properties",
            Some(ObsIcon::Gear),
            780.0,
            &mut open,
            |ui, _inner_w| {
                if self.profile.audio_channels.is_empty() {
                    ui.label(RichText::new("No audio channels").color(TEXT_MUTED));
                    return;
                }
                egui::ScrollArea::horizontal()
                    .id_salt("obs_adv_audio_scroll")
                    .show(ui, |ui| {
                        egui::Grid::new("obs_adv_audio_table")
                            .num_columns(7)
                            .striped(true)
                            .spacing([12.0, 6.0])
                            .show(ui, |ui| {
                                for h in [
                                    "Name",
                                    "Status",
                                    "Volume",
                                    "Mono",
                                    "Balance",
                                    "Sync Offset",
                                    "Audio Monitoring",
                                ] {
                                    ui.label(RichText::new(h).strong().size(12.0));
                                }
                                ui.end_row();

                                for (idx, ch) in self.profile.audio_channels.iter_mut().enumerate()
                                {
                                    let mut ch_mod = false;
                                    ui.label(
                                        RichText::new(&ch.name).color(TEXT_PRIMARY).size(12.0),
                                    );
                                    let status = if ch.hidden {
                                        "Hidden"
                                    } else if ch.muted {
                                        "Muted"
                                    } else {
                                        "Active"
                                    };
                                    ui.label(
                                        RichText::new(status)
                                            .color(if ch.muted || ch.hidden {
                                                TEXT_MUTED
                                            } else {
                                                STATE_EMERALD
                                            })
                                            .size(11.5),
                                    );
                                    let mut pct = (ch.volume * 100.0).round();
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add(
                                                egui::DragValue::new(&mut pct)
                                                    .range(0.0..=200.0)
                                                    .suffix("%"),
                                            )
                                            .changed()
                                        {
                                            ch.volume = (pct / 100.0).clamp(0.0, 2.0);
                                            ch_mod = true;
                                        }
                                        ui.label(
                                            RichText::new(linear_gain_to_db_label(
                                                ch.volume, ch.muted,
                                            ))
                                            .color(TEXT_MUTED)
                                            .size(10.5),
                                        );
                                    });
                                    ch_mod |= ui.checkbox(&mut ch.mono, "").changed();
                                    ch_mod |= ui
                                        .add(
                                            egui::Slider::new(&mut ch.balance, -1.0..=1.0)
                                                .fixed_decimals(2)
                                                .show_value(true),
                                        )
                                        .changed();
                                    ch_mod |= ui
                                        .add(
                                            egui::DragValue::new(&mut ch.sync_offset_ms)
                                                .range(0..=2000)
                                                .suffix(" ms"),
                                        )
                                        .changed();

                                    let mon_lbl = match ch.monitor_type {
                                        2 => "Monitor Only (mute output)",
                                        3 => "Monitor and Output",
                                        _ => "Monitor Off",
                                    };
                                    egui::ComboBox::from_id_salt(("adv_mon_combo", &ch.id))
                                        .selected_text(mon_lbl)
                                        .width(168.0)
                                        .show_ui(ui, |ui| {
                                            for (val, txt) in [
                                                (1, "Monitor Off"),
                                                (2, "Monitor Only (mute output)"),
                                                (3, "Monitor and Output"),
                                            ] {
                                                ch_mod |= ui
                                                    .selectable_value(
                                                        &mut ch.monitor_type,
                                                        val,
                                                        txt,
                                                    )
                                                    .changed();
                                            }
                                        });
                                    ui.end_row();
                                    if ch_mod {
                                        updated_indices.push(idx);
                                    }
                                }
                            });
                    });
            },
        );

        if !updated_indices.is_empty() {
            for idx in updated_indices {
                if let Some(ch) = self.profile.audio_channels.get(idx).cloned() {
                    self.push_single_audio_channel(&ch);
                }
            }
            self.save_profile();
        }
        self.show_advanced_audio_modal = open;
    }

    fn ui_modal_manage_broadcast(&mut self, ctx: &egui::Context) {
        if !self.show_manage_broadcast_modal {
            return;
        }
        let mut open = self.show_manage_broadcast_modal;
        let mut close_now = false;
        let mut trigger_tag_refresh = false;
        let mut open_boost_now = false;
        let mut open_account_now = false;
        let mut picked_tag: Option<(String, String)> = None;

        show_studio_modal(
            ctx,
            "obs_manage_broadcast_modal",
            "Manage Broadcast",
            None,
            440.0,
            &mut open,
            |ui, inner_w| {
                ui.label(
                    RichText::new("Stream Title")
                        .color(TEXT_SECONDARY)
                        .size(11.5),
                );
                ui.add_space(2.0);
                if ui
                    .add_enabled(
                        !self.is_live,
                        egui::TextEdit::singleline(&mut self.profile.room_title)
                            .hint_text("Stream title...")
                            .desired_width(inner_w)
                            .margin(Margin::symmetric(10, 6)),
                    )
                    .changed()
                {
                    self.save_profile();
                }

                ui.add_space(10.0);
                if ui
                    .add_enabled(
                        !self.is_live,
                        egui::Checkbox::new(&mut self.profile.is_game_topic, "Gaming Category"),
                    )
                    .changed()
                {
                    self.save_profile();
                }

                ui.add_space(8.0);
                ui.label(RichText::new("Game").color(TEXT_SECONDARY).size(11.5));
                ui.add_space(2.0);

                let combo_w = (inner_w - 34.0).max(180.0);
                let popup_id = Id::new("manage_bc_game_dropdown_popup");
                let selected_label = if self.profile.game_tag_name.is_empty() {
                    "Select game...".to_string()
                } else {
                    self.profile.game_tag_name.clone()
                };
                let has_game = !self.profile.game_tag_name.is_empty();
                let is_open = ui.memory(|m| m.is_popup_open(popup_id));

                let mut dropdown_resp_opt = None;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let sense = if self.is_live {
                        Sense::hover()
                    } else {
                        Sense::click()
                    };
                    let (dd_rect, dd_resp) =
                        ui.allocate_exact_size(Vec2::new(combo_w, 28.0), sense);
                    let dd_fill = if is_open {
                        Color32::from_rgb(32, 40, 56)
                    } else if dd_resp.hovered() && !self.is_live {
                        Color32::from_rgb(35, 43, 60)
                    } else {
                        BG_SURFACE
                    };
                    let dd_stroke = if is_open {
                        OBS_BLUE_ACCENT
                    } else {
                        BORDER_CONTROL
                    };
                    ui.painter().rect(
                        dd_rect,
                        CornerRadius::same(5),
                        dd_fill,
                        Stroke::new(1.0_f32, dd_stroke),
                        StrokeKind::Inside,
                    );
                    let text_col = if self.is_live {
                        TEXT_MUTED
                    } else if has_game {
                        TEXT_PRIMARY
                    } else {
                        TEXT_MUTED
                    };
                    let galley = ui.painter().layout(
                        selected_label.clone(),
                        FontId::proportional(12.0),
                        text_col,
                        (combo_w - 32.0).max(60.0),
                    );
                    ui.painter()
                        .with_clip_rect(dd_rect.shrink2(Vec2::new(10.0, 2.0)))
                        .galley(
                            Pos2::new(
                                dd_rect.min.x + 10.0,
                                dd_rect.center().y - galley.size().y * 0.5,
                            ),
                            galley,
                            text_col,
                        );
                    let chev_rect = Rect::from_center_size(
                        Pos2::new(dd_rect.max.x - 14.0, dd_rect.center().y),
                        Vec2::splat(15.0),
                    );
                    paint_icon(
                        ui.painter(),
                        chev_rect,
                        ObsIcon::Down,
                        if self.is_live { TEXT_MUTED } else { ICON_IDLE },
                    );
                    if dd_resp.clicked() && !self.is_live {
                        ui.memory_mut(|m| m.toggle_popup(popup_id));
                        self.game_tag_search.clear();
                    }
                    dropdown_resp_opt = Some(dd_resp);

                    let refreshing = self.game_tags_inflight.load(Ordering::SeqCst);
                    let (ref_rect, ref_resp) = ui.allocate_exact_size(
                        Vec2::splat(28.0),
                        if refreshing {
                            Sense::hover()
                        } else {
                            Sense::click()
                        },
                    );
                    let ref_fill = if ref_resp.hovered() && !refreshing {
                        Color32::from_rgb(38, 46, 64)
                    } else {
                        BG_SURFACE
                    };
                    ui.painter().rect(
                        ref_rect,
                        CornerRadius::same(5),
                        ref_fill,
                        Stroke::new(1.0_f32, BORDER_CONTROL),
                        StrokeKind::Inside,
                    );
                    paint_icon(
                        ui.painter(),
                        ref_rect.shrink(4.5),
                        ObsIcon::Refresh,
                        if refreshing {
                            TEXT_MUTED
                        } else if ref_resp.hovered() {
                            Color32::WHITE
                        } else {
                            ICON_IDLE
                        },
                    );
                    if ref_resp.on_hover_text("Refresh games").clicked() && !refreshing {
                        trigger_tag_refresh = true;
                    }
                });

                if let Some(dd_resp) = dropdown_resp_opt {
                    let filtered =
                        filter_game_tags(&self.profile.cached_game_tags, &self.game_tag_search);
                    egui::popup_below_widget(
                        ui,
                        popup_id,
                        &dd_resp,
                        egui::PopupCloseBehavior::CloseOnClickOutside,
                        |ui| {
                            ui.set_width((combo_w - 8.0).max(200.0));
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.add(
                                egui::TextEdit::singleline(&mut self.game_tag_search)
                                    .hint_text("Search game...")
                                    .desired_width(f32::INFINITY)
                                    .margin(Margin::symmetric(8, 5)),
                            );
                            ui.separator();
                            egui::ScrollArea::vertical()
                                .id_salt("manage_bc_games_scroll")
                                .max_height(190.0)
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    if has_game
                                        && ui
                                            .add_sized(
                                                [ui.available_width(), 24.0],
                                                egui::Button::new(
                                                    RichText::new("None")
                                                        .color(TEXT_MUTED)
                                                        .size(12.0),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE),
                                            )
                                            .clicked()
                                    {
                                        picked_tag = Some((String::new(), String::new()));
                                        self.game_tag_search.clear();
                                        ui.memory_mut(|m| m.close_popup());
                                    }
                                    if filtered.is_empty() {
                                        ui.label(
                                            RichText::new(
                                                if self.game_tags_inflight.load(Ordering::SeqCst) {
                                                    "Loading..."
                                                } else {
                                                    "No games"
                                                },
                                            )
                                            .color(TEXT_MUTED)
                                            .size(11.5),
                                        );
                                    } else {
                                        for tag in filtered.into_iter().take(100) {
                                            let selected = self.profile.game_tag_id == tag.id;
                                            let row_btn = egui::Button::new(
                                                RichText::new(&tag.name)
                                                    .color(if selected {
                                                        Color32::WHITE
                                                    } else {
                                                        TEXT_PRIMARY
                                                    })
                                                    .size(12.0),
                                            )
                                            .fill(if selected {
                                                OBS_BLUE_SELECTED
                                            } else {
                                                Color32::TRANSPARENT
                                            })
                                            .stroke(Stroke::NONE)
                                            .corner_radius(CornerRadius::same(4));
                                            if ui
                                                .add_sized([ui.available_width(), 24.0], row_btn)
                                                .clicked()
                                            {
                                                picked_tag =
                                                    Some((tag.id.clone(), tag.name.clone()));
                                                self.game_tag_search.clear();
                                                ui.memory_mut(|m| m.close_popup());
                                            }
                                        }
                                    }
                                });
                        },
                    );
                }

                modal_footer_sep(ui, inner_w);
                ui.horizontal(|ui| {
                    let boost_cnt = self.boost_cards.len();
                    let boost_lbl = if boost_cnt > 0 {
                        format!("Boost Cards ({boost_cnt})")
                    } else {
                        "Boost Cards".to_string()
                    };
                    if ui
                        .add(egui::Button::new(boost_lbl).min_size(Vec2::new(0.0, 28.0)))
                        .clicked()
                    {
                        open_boost_now = true;
                    }
                    let acct_lbl = if self.logged_in {
                        format_account_handle(&self.nickname, &self.uid)
                    } else {
                        "Sign In".to_string()
                    };
                    if ui
                        .add(egui::Button::new(acct_lbl).min_size(Vec2::new(0.0, 28.0)))
                        .clicked()
                    {
                        open_account_now = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if modal_primary_button(ui, "Done", true).clicked() {
                            close_now = true;
                        }
                    });
                });
            },
        );

        if trigger_tag_refresh {
            self.fetch_game_tags();
        }
        if let Some((tid, tname)) = picked_tag {
            self.profile.game_tag_id = tid;
            self.profile.game_tag_name = tname;
            self.save_profile();
        }
        if open_boost_now {
            self.show_boost_cards_modal = true;
            if self.logged_in && !self.boost_cards_fetched_session {
                self.fetch_boost_cards(false);
            }
        }
        if open_account_now {
            self.show_account_modal = true;
        }
        if close_now {
            open = false;
        }
        self.show_manage_broadcast_modal = open;
    }

    fn ui_modal_boost_cards(&mut self, ctx: &egui::Context) {
        if !self.show_boost_cards_modal {
            return;
        }
        let mut open = self.show_boost_cards_modal;
        let mut trigger_refresh = false;
        let mut pending_use: Option<(String, String)> = None;

        let loading = self.boost_cards_inflight.load(Ordering::SeqCst);
        let consume_busy = self.boost_consume_inflight.load(Ordering::SeqCst);
        let active_boost = self.has_active_boost();
        let now = now_unix_secs();
        show_studio_modal(
            ctx,
            "obs_boost_cards_modal",
            "Boost Cards",
            None,
            416.0,
            &mut open,
            |ui, _inner_w| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Cards").color(TEXT_SECONDARY).size(12.0));
                    paint_count_pill(ui, self.boost_cards.len());
                    if active_boost {
                        let pill_label = if self.boosted_users > 0 {
                            format!("+{} boosted", self.boosted_users)
                        } else {
                            let rem = (self.active_boost_end_time - now).max(0);
                            if rem > 0 {
                                format!("Active ({})", format_boost_duration(rem))
                            } else {
                                "Active".to_string()
                            }
                        };
                        paint_status_pill(
                            ui,
                            STATE_EMERALD,
                            Color32::from_rgb(17, 34, 28),
                            Color32::from_rgb(26, 58, 46),
                            STATE_EMERALD,
                            &pill_label,
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let can_refresh =
                            self.logged_in && self.bridge.is_some() && !loading && !consume_busy;
                        if dock_button(ui, can_refresh, "Refresh").clicked() {
                            trigger_refresh = true;
                        }
                        if loading {
                            ui.spinner();
                        }
                    });
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                if !self.logged_in {
                    egui::Frame::new()
                        .fill(BG_STAGE)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(Margin::symmetric(12, 18))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("Sign in first").color(TEXT_MUTED).size(12.5),
                                );
                            });
                        });
                } else if self.boost_cards.is_empty() {
                    let msg = if loading {
                        "Loading..."
                    } else {
                        "No boost cards"
                    };
                    egui::Frame::new()
                        .fill(BG_STAGE)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(Margin::symmetric(12, 18))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new(msg).color(TEXT_MUTED).size(12.5));
                            });
                        });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("obs_boost_cards_scroll")
                        .max_height(280.0)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            for card in &self.boost_cards {
                                let expired = card.expire_time > 0 && card.expire_time <= now;
                                let dur = format_boost_duration(card.effective_duration_sec);
                                let exp = format_boost_expiry(card.expire_time, now);
                                let meta = match (dur.is_empty(), exp.is_empty()) {
                                    (false, false) => format!("{dur}  ·  {exp}"),
                                    (false, true) => dur,
                                    (true, false) => exp,
                                    (true, true) => String::new(),
                                };
                                let blocker = boost_use_blocker(
                                    self.logged_in,
                                    self.is_live,
                                    active_boost,
                                    expired,
                                );
                                let can_use =
                                    blocker.is_none() && !consume_busy && self.bridge.is_some();

                                egui::Frame::new()
                                    .fill(BG_STAGE)
                                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                    .corner_radius(CornerRadius::same(5))
                                    .inner_margin(Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        let row_w = ui.available_width();
                                        let btn_w = 56.0_f32;
                                        let left_w = (row_w - btn_w - 10.0).max(120.0);
                                        ui.horizontal(|ui| {
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(left_w, 0.0),
                                                Layout::top_down(Align::LEFT),
                                                |ui| {
                                                    ui.set_max_width(left_w);
                                                    ui.spacing_mut().item_spacing.y = 2.0;
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&card.name)
                                                                .color(if expired {
                                                                    TEXT_MUTED
                                                                } else {
                                                                    TEXT_PRIMARY
                                                                })
                                                                .strong()
                                                                .size(12.5),
                                                        )
                                                        .truncate(),
                                                    );
                                                    if !meta.is_empty() {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(meta)
                                                                    .color(TEXT_MUTED)
                                                                    .size(11.0),
                                                            )
                                                            .truncate(),
                                                        );
                                                    }
                                                },
                                            );
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    let btn = if can_use {
                                                        egui::Button::new(
                                                            RichText::new("Use")
                                                                .color(Color32::WHITE)
                                                                .strong()
                                                                .size(12.0),
                                                        )
                                                        .fill(ACCENT_CRIMSON)
                                                        .stroke(Stroke::NONE)
                                                        .min_size(Vec2::new(btn_w, DOCK_BUTTON_H))
                                                    } else {
                                                        egui::Button::new(
                                                            RichText::new("Use")
                                                                .color(TEXT_MUTED)
                                                                .size(12.0),
                                                        )
                                                        .min_size(Vec2::new(btn_w, DOCK_BUTTON_H))
                                                    };
                                                    let resp = ui.add_enabled(can_use, btn);
                                                    if can_use {
                                                        if resp.clicked() {
                                                            pending_use = Some((
                                                                card.id.clone(),
                                                                card.task_id.clone(),
                                                            ));
                                                        }
                                                    } else {
                                                        let tip =
                                                            blocker.unwrap_or(if consume_busy {
                                                                "Please wait"
                                                            } else {
                                                                "Starting"
                                                            });
                                                        resp.on_disabled_hover_text(tip);
                                                    }
                                                },
                                            );
                                        });
                                    });
                            }
                        });
                }
            },
        );

        if trigger_refresh {
            self.fetch_boost_cards(true);
        }
        if let Some((card_id, task_id)) = pending_use {
            self.pending_confirm = Some(ConfirmAction::ConsumeBoostCard { card_id, task_id });
        }
        self.show_boost_cards_modal = open;
    }

    fn ui_modal_confirm(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending_confirm.clone() else {
            return;
        };
        let (question, confirm_lbl) = match &action {
            ConfirmAction::EndLive => ("End the live stream?".to_string(), "End Live"),
            ConfirmAction::RemoveScene(idx) => {
                let Some(scene) = self.profile.scenes.get(*idx) else {
                    self.pending_confirm = None;
                    return;
                };
                (format!("Remove {}?", scene.name), "Remove")
            }
            ConfirmAction::ConsumeBoostCard { .. } => ("Use boost card?".to_string(), "Confirm"),
        };
        let mut decided = None;
        egui::Window::new("Confirm")
            .id(Id::new("obs_confirm_modal"))
            .order(egui::Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(RichText::new(question).color(TEXT_PRIMARY).size(13.0));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let confirm = egui::Button::new(
                        RichText::new(confirm_lbl).color(Color32::WHITE).strong(),
                    )
                    .fill(ACCENT_CRIMSON)
                    .min_size(Vec2::new(88.0, 28.0));
                    if ui.add(confirm).clicked() {
                        decided = Some(true);
                    }
                    if ui
                        .add(egui::Button::new("Cancel").min_size(Vec2::new(72.0, 28.0)))
                        .clicked()
                    {
                        decided = Some(false);
                    }
                });
            });
        match decided {
            Some(true) => {
                self.pending_confirm = None;
                match action {
                    ConfirmAction::EndLive => {
                        if self.is_live {
                            self.stop_live_broadcast();
                        }
                    }
                    ConfirmAction::RemoveScene(idx) => self.remove_scene(idx),
                    ConfirmAction::ConsumeBoostCard { card_id, task_id } => {
                        self.consume_boost_card(card_id, task_id);
                    }
                }
            }
            Some(false) => self.pending_confirm = None,
            None => {}
        }
    }

    fn ui_modal_obs_settings(&mut self, ctx: &egui::Context) {
        if !self.show_settings_modal {
            return;
        }
        let mut open = self.show_settings_modal;
        let mut changed_canvas = false;
        let mut run_speedtest_calc = false;
        let mut browse_record_dir = false;
        let mut open_adv_audio = false;
        let mut check_engine_now = false;
        let mut install_engine_rel: Option<EngineReleaseInfo> = None;
        let mut cancel_engine_dl = false;

        show_studio_modal(
            ctx,
            "obs_settings_modal",
            "Settings",
            Some(ObsIcon::Gear),
            584.0,
            &mut open,
            |ui, _inner_w| {
                ui.horizontal_top(|ui| {
                    // OBS-style left sidebar navigation
                    ui.vertical(|ui| {
                        ui.set_width(120.0);
                        for (tab, lbl) in [
                            (SettingsTab::Stream, "Stream"),
                            (SettingsTab::Output, "Output"),
                            (SettingsTab::Audio, "Audio"),
                            (SettingsTab::Video, "Video"),
                            (SettingsTab::AutoAdapt, "Adaptive"),
                            (SettingsTab::Hotkeys, "Hotkeys"),
                        ] {
                            let sel = self.settings_tab == tab;
                            let btn = egui::Button::new(
                                RichText::new(lbl)
                                    .color(if sel { Color32::WHITE } else { TEXT_SECONDARY })
                                    .size(12.0),
                            )
                            .fill(if sel {
                                OBS_BLUE_SELECTED
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::NONE)
                            .min_size(Vec2::new(116.0, 26.0));
                            if ui.add(btn).clicked() {
                                self.settings_tab = tab;
                            }
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_min_width(400.0);
                        match self.settings_tab {
                            SettingsTab::Stream => {
                                ui.label(RichText::new("Title").color(TEXT_SECONDARY).size(12.0));
                                if ui
                                    .add_enabled(
                                        !self.is_live,
                                        egui::TextEdit::singleline(&mut self.profile.room_title)
                                            .hint_text("Stream title...")
                                            .desired_width(f32::INFINITY),
                                    )
                                    .changed()
                                {
                                    self.save_profile();
                                }
                                ui.add_space(6.0);
                                if ui
                                    .checkbox(&mut self.profile.is_game_topic, "Gaming Category")
                                    .changed()
                                {
                                    self.save_profile();
                                }
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Game Tag").color(TEXT_SECONDARY).size(12.0),
                                    );
                                    if ui
                                        .add_enabled(
                                            !self.is_live,
                                            egui::TextEdit::singleline(
                                                &mut self.profile.game_tag_id,
                                            )
                                            .hint_text("Optional")
                                            .desired_width(160.0),
                                        )
                                        .changed()
                                    {
                                        self.profile.game_tag_name = self
                                            .profile
                                            .cached_game_tags
                                            .iter()
                                            .find(|t| t.id == self.profile.game_tag_id.trim())
                                            .map_or_else(String::new, |t| t.name.clone());
                                        self.save_profile();
                                    }
                                    if !self.profile.game_tag_name.is_empty() {
                                        ui.label(
                                            RichText::new(&self.profile.game_tag_name)
                                                .color(TEXT_MUTED)
                                                .size(11.5),
                                        );
                                    }
                                });

                                ui.add_space(12.0);
                                ui.separator();
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("TikTok LIVE Engine")
                                        .color(TEXT_PRIMARY)
                                        .strong()
                                        .size(12.5),
                                );
                                let ver_lbl = match (
                                    self.engine_version.as_deref(),
                                    self.engine_standalone,
                                ) {
                                    (Some(v), true) => format!("v{v}  ·  Standalone"),
                                    (Some(v), false) => format!("v{v}  ·  Linked"),
                                    (None, _) => "Not installed".to_string(),
                                };
                                ui.label(RichText::new(ver_lbl).color(TEXT_SECONDARY).size(11.5));

                                if let Some(prog) = &self.engine_download_progress {
                                    let frac = if prog.total_bytes > 0 {
                                        (prog.downloaded_bytes as f32 / prog.total_bytes as f32)
                                            .clamp(0.0, 1.0)
                                    } else {
                                        0.0
                                    };
                                    ui.add_space(4.0);
                                    ui.add(
                                        egui::ProgressBar::new(frac)
                                            .desired_width(ui.available_width())
                                            .text(format!("{:.0}%", frac * 100.0)),
                                    );
                                }
                                if !self.engine_status_text.is_empty() {
                                    ui.label(
                                        RichText::new(&self.engine_status_text)
                                            .color(TEXT_MUTED)
                                            .size(11.0),
                                    );
                                }
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if self.engine_download_inflight {
                                        if ui.button("Cancel").clicked() {
                                            cancel_engine_dl = true;
                                        }
                                    } else {
                                        let can_check =
                                            !self.engine_check_inflight && !self.is_live;
                                        if ui
                                            .add_enabled(
                                                can_check,
                                                egui::Button::new("Check Update"),
                                            )
                                            .clicked()
                                        {
                                            check_engine_now = true;
                                        }
                                        if let Some(info) = &self.engine_update_info
                                            && (info.update_available || !self.engine_standalone)
                                        {
                                            let lbl = if info.update_available {
                                                format!("Update to v{}", info.latest.version)
                                            } else {
                                                format!(
                                                    "Install Standalone v{}",
                                                    info.latest.version
                                                )
                                            };
                                            if ui
                                                .add_enabled(
                                                    !self.is_live,
                                                    egui::Button::new(
                                                        RichText::new(lbl)
                                                            .color(Color32::WHITE)
                                                            .strong(),
                                                    )
                                                    .fill(OBS_BLUE_SELECTED),
                                                )
                                                .clicked()
                                            {
                                                install_engine_rel = Some(info.latest.clone());
                                            }
                                        }
                                    }
                                });
                            }
                            SettingsTab::Output => {
                                ui.label(RichText::new("Streaming").strong().size(12.5));
                                if !self.catalog.encoders.is_empty() {
                                    egui::ComboBox::from_label("Video Encoder")
                                        .selected_text(self.profile.video_codec_name.to_uppercase())
                                        .width(240.0)
                                        .show_ui(ui, |ui| {
                                            for enc in &self.catalog.encoders {
                                                if ui
                                                    .selectable_value(
                                                        &mut self.profile.video_codec_name,
                                                        enc.codec.clone(),
                                                        &enc.label,
                                                    )
                                                    .changed()
                                                {
                                                    self.save_profile();
                                                }
                                            }
                                        });
                                }

                                ui.horizontal(|ui| {
                                    ui.label("Video Bitrate");
                                    if ui
                                        .add_enabled(
                                            !self.is_live,
                                            egui::Slider::new(
                                                &mut self.profile.bitrate_kbps,
                                                800..=12_000,
                                            )
                                            .suffix(" kbps"),
                                        )
                                        .changed()
                                    {
                                        self.save_profile();
                                    }
                                });

                                egui::ComboBox::from_label("Audio Bitrate")
                                    .selected_text(format!(
                                        "{} kbps",
                                        self.profile.audio_bitrate_kbps
                                    ))
                                    .show_ui(ui, |ui| {
                                        for abr in [128, 160, 192, 256] {
                                            if ui
                                                .selectable_value(
                                                    &mut self.profile.audio_bitrate_kbps,
                                                    abr,
                                                    format!("{abr} kbps"),
                                                )
                                                .changed()
                                            {
                                                self.save_profile();
                                            }
                                        }
                                    });

                                ui.separator();
                                ui.label(RichText::new("Recording").strong().size(12.5));
                                ui.horizontal(|ui| {
                                    ui.label("Path");
                                    if ui
                                        .add(
                                            egui::TextEdit::singleline(
                                                &mut self.profile.record_output_dir,
                                            )
                                            .hint_text("Default Videos\\TikTok LIVE Studio Lite")
                                            .desired_width(240.0),
                                        )
                                        .changed()
                                    {
                                        self.save_profile();
                                    }
                                    if ui.button("Browse").clicked() {
                                        browse_record_dir = true;
                                    }
                                });
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_label("Format")
                                        .selected_text(self.profile.record_format.to_uppercase())
                                        .width(90.0)
                                        .show_ui(ui, |ui| {
                                            for fmt in ["mp4", "mkv", "flv"] {
                                                if ui
                                                    .selectable_value(
                                                        &mut self.profile.record_format,
                                                        fmt.to_string(),
                                                        fmt.to_uppercase(),
                                                    )
                                                    .changed()
                                                {
                                                    self.save_profile();
                                                }
                                            }
                                        });
                                    ui.label("Bitrate");
                                    if ui
                                        .add(
                                            egui::DragValue::new(
                                                &mut self.profile.record_bitrate_kbps,
                                            )
                                            .range(0..=30_000)
                                            .speed(250)
                                            .suffix(" kbps"),
                                        )
                                        .on_hover_text("0 = Match stream (min 8000 kbps)")
                                        .changed()
                                    {
                                        self.save_profile();
                                    }
                                });

                                ui.separator();
                                ui.label(RichText::new("Bandwidth Preset").strong().size(12.5));
                                ui.horizontal(|ui| {
                                    ui.label("Upload Speed");
                                    ui.add(
                                        egui::DragValue::new(&mut self.profile.probe_upload_mbps)
                                            .range(0.5..=200.0)
                                            .speed(0.5)
                                            .suffix(" Mbps"),
                                    );
                                    if ui
                                        .add_enabled(
                                            !self.is_live,
                                            egui::Button::new("Apply Preset"),
                                        )
                                        .clicked()
                                    {
                                        run_speedtest_calc = true;
                                    }
                                });
                            }
                            SettingsTab::Audio => {
                                ui.label(RichText::new("Audio Mixer").strong().size(12.5));
                                ui.horizontal(|ui| {
                                    let is_vert =
                                        self.profile.mixer_layout == AudioMixerLayout::Vertical;
                                    let mut v = is_vert;
                                    if ui.checkbox(&mut v, "Vertical Mixer Layout").changed() {
                                        self.profile.mixer_layout = if v {
                                            AudioMixerLayout::Vertical
                                        } else {
                                            AudioMixerLayout::Horizontal
                                        };
                                        self.save_profile();
                                    }
                                });
                                ui.add_space(6.0);
                                if ui.button("Open Advanced Audio Properties").clicked() {
                                    open_adv_audio = true;
                                }
                            }
                            SettingsTab::Video => {
                                ui.label(
                                    RichText::new("Resolution").color(TEXT_SECONDARY).size(12.0),
                                );
                                ui.horizontal(|ui| {
                                    for (w, h, lbl) in
                                        [(1920, 1080, "1920 x 1080"), (1280, 720, "1280 x 720")]
                                    {
                                        if ui
                                            .add_enabled(
                                                !self.is_live,
                                                egui::SelectableLabel::new(
                                                    self.profile.width == w
                                                        && self.profile.height == h,
                                                    lbl,
                                                ),
                                            )
                                            .clicked()
                                        {
                                            self.profile.width = w;
                                            self.profile.height = h;
                                            self.profile.is_portrait = false;
                                            changed_canvas = true;
                                        }
                                    }
                                });
                                ui.horizontal(|ui| {
                                    for (w, h, lbl) in
                                        [(1080, 1920, "1080 x 1920"), (720, 1280, "720 x 1280")]
                                    {
                                        if ui
                                            .add_enabled(
                                                !self.is_live,
                                                egui::SelectableLabel::new(
                                                    self.profile.width == w
                                                        && self.profile.height == h,
                                                    lbl,
                                                ),
                                            )
                                            .clicked()
                                        {
                                            self.profile.width = w;
                                            self.profile.height = h;
                                            self.profile.is_portrait = true;
                                            changed_canvas = true;
                                        }
                                    }
                                });

                                ui.add_space(6.0);
                                egui::ComboBox::from_label("Frame Rate")
                                    .selected_text(format!("{} FPS", self.profile.fps))
                                    .show_ui(ui, |ui| {
                                        for f in [60, 50, 30] {
                                            if ui
                                                .selectable_value(
                                                    &mut self.profile.fps,
                                                    f,
                                                    format!("{f} FPS"),
                                                )
                                                .changed()
                                            {
                                                changed_canvas = true;
                                            }
                                        }
                                    });
                                ui.add_space(6.0);
                                if ui
                                    .checkbox(
                                        &mut self.profile.eco_mode,
                                        "Eco mode (pause preview while live, cap offline preview)",
                                    )
                                    .changed()
                                {
                                    self.save_profile();
                                }
                            }
                            SettingsTab::AutoAdapt => {
                                if ui
                                    .checkbox(
                                        &mut self.profile.auto_adapt_enabled,
                                        "Adaptive Bitrate & Resolution",
                                    )
                                    .changed()
                                {
                                    self.save_profile();
                                }
                            }
                            SettingsTab::Hotkeys => {
                                let mut reset_defaults = false;
                                let mut clear_action = None;
                                egui::ScrollArea::vertical()
                                    .id_salt("obs_hotkeys_scroll")
                                    .max_height(265.0)
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        for action in HotkeyAction::ALL {
                                            let is_capturing =
                                                self.capturing_hotkey == Some(action);
                                            let cur_binding = self.profile.hotkeys.get(action);
                                            let key_text = if is_capturing {
                                                "Press key...".to_string()
                                            } else if let Some(b) = cur_binding {
                                                b.display_label()
                                            } else {
                                                "Unbound".to_string()
                                            };

                                            ui.horizontal(|ui| {
                                                ui.add_sized(
                                                    [195.0, 24.0],
                                                    egui::Label::new(
                                                        RichText::new(action.label())
                                                            .color(TEXT_PRIMARY)
                                                            .size(12.0),
                                                    )
                                                    .truncate(),
                                                );
                                                let bind_btn = egui::Button::new(
                                                    RichText::new(&key_text)
                                                        .color(if is_capturing {
                                                            Color32::WHITE
                                                        } else if cur_binding.is_some() {
                                                            TEXT_PRIMARY
                                                        } else {
                                                            TEXT_MUTED
                                                        })
                                                        .size(11.5),
                                                )
                                                .fill(if is_capturing {
                                                    OBS_BLUE_SELECTED
                                                } else {
                                                    BG_STAGE
                                                })
                                                .stroke(Stroke::new(
                                                    1.0_f32,
                                                    if is_capturing {
                                                        OBS_BLUE_ACCENT
                                                    } else {
                                                        BORDER_CONTROL
                                                    },
                                                ))
                                                .corner_radius(CornerRadius::same(4));
                                                if ui
                                                    .add_sized([132.0, 24.0], bind_btn)
                                                    .on_hover_text("Click to bind key")
                                                    .clicked()
                                                {
                                                    self.capturing_hotkey = if is_capturing {
                                                        None
                                                    } else {
                                                        Some(action)
                                                    };
                                                }
                                                let has_bind = cur_binding.is_some();
                                                if icon_button(
                                                    ui,
                                                    ObsIcon::Close,
                                                    24.0,
                                                    if has_bind {
                                                        ICON_IDLE
                                                    } else {
                                                        Color32::from_rgb(66, 74, 90)
                                                    },
                                                    BG_ROW_HOVER,
                                                    "Clear",
                                                )
                                                .clicked()
                                                    && has_bind
                                                {
                                                    clear_action = Some(action);
                                                }
                                            });
                                        }
                                    });

                                ui.add_space(6.0);
                                ui.separator();
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(
                                            "Arrows: Nudge  |  1-9: Scenes  |  Esc: Cancel",
                                        )
                                        .color(TEXT_MUTED)
                                        .size(10.5),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.button("Reset Defaults").clicked() {
                                            reset_defaults = true;
                                        }
                                    });
                                });

                                if let Some(act) = clear_action {
                                    self.profile.hotkeys.set(act, None);
                                    if self.capturing_hotkey == Some(act) {
                                        self.capturing_hotkey = None;
                                    }
                                    self.save_profile();
                                }
                                if reset_defaults {
                                    self.profile.hotkeys = HotkeyMap::default();
                                    self.capturing_hotkey = None;
                                    self.save_profile();
                                }
                            }
                        }
                    });
                });
            },
        );

        if browse_record_dir {
            self.spawn_native_record_folder_picker();
        }
        if open_adv_audio {
            self.show_advanced_audio_modal = true;
        }
        if run_speedtest_calc {
            self.apply_speedtest_recommendation();
        }
        if cancel_engine_dl {
            self.engine_download_cancel.store(true, Ordering::SeqCst);
        }
        if check_engine_now {
            self.check_engine_updates(false);
        }
        if let Some(rel) = install_engine_rel {
            self.start_engine_cdn_install(rel, ctx);
        }
        if changed_canvas {
            self.mark_scene_dirty();
        }
        if !open {
            self.capturing_hotkey = None;
        }
        self.show_settings_modal = open;
    }
}

impl eframe::App for StudioLiteApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.win32_icons_applied
            && let Some(icons) = &self.win32_window_icons
        {
            self.win32_icons_applied = icons.apply_to_window_titled(APP_WINDOW_TITLE);
        }
        if let Some(shot_path) = self.auto_screenshot_path.clone() {
            let captured = ctx.input(|i| {
                i.events.iter().find_map(|ev| {
                    if let egui::Event::Screenshot { image, .. } = ev {
                        Some(Arc::clone(image))
                    } else {
                        None
                    }
                })
            });
            if let Some(image) = captured {
                if let Some(parent) = shot_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let raw: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Some(rgba) =
                    image::RgbaImage::from_raw(image.width() as u32, image.height() as u32, raw)
                {
                    let _ = rgba.save(&shot_path);
                }
                self.auto_screenshot_path = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }

        self.drain_worker_messages(ctx);
        self.poll_qr_if_needed();

        let (minimized, focused) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.minimized.unwrap_or(false), vp.focused.unwrap_or(true))
        });
        let has_visible_layers = self.active_scene().layers.iter().any(|l| l.visible);
        let cadence = compute_runtime_cadence(RuntimePowerInput {
            minimized,
            focused,
            preview_enabled: self.profile.preview_enabled,
            has_visible_layers,
            has_audio_channels: !self.profile.audio_channels.is_empty(),
            is_live: self.is_live,
            is_recording: self.is_recording,
            eco_mode: self.profile.eco_mode,
            busy_or_polling: self.qr_token.is_some()
                || self.busy_label.is_some()
                || self.live_chat_sending
                || self.boost_cards_inflight.load(Ordering::SeqCst)
                || self.boost_consume_inflight.load(Ordering::SeqCst)
                || self.engine_check_inflight
                || self.engine_download_inflight,
        });
        self.preview_paused_by_eco = cadence.preview_paused_by_eco;

        if cadence.drop_preview_buffers {
            self.preview_texture = None;
            self.program_preview_texture = None;
            self.active_transition = None;
            if !self.preview_buffers_trimmed {
                if let Ok(mut guard) = self.local_image_cache.lock() {
                    guard.trim_memory();
                }
                trim_process_working_set();
                self.preview_buffers_trimmed = true;
            }
        } else {
            self.preview_buffers_trimmed = false;
        }

        self.tick_live_preview_and_audio_meters(cadence);
        self.handle_shortcuts(ctx);

        if let Some(ms) = cadence.repaint_interval_ms {
            ctx.request_repaint_after(Duration::from_millis(ms));
        }

        self.ui_bottom_status_bar(ctx);
        self.ui_obs_docks(ctx);
        self.ui_live_feed_dock(ctx);
        self.ui_central_obs_stage(ctx);
        self.ui_modals(ctx);
        paint_keyboard_focus_ring(ctx);
        self.history_tick(ctx);
        if Instant::now() < self.history_hold_until {
            ctx.request_repaint_after(Duration::from_millis(650));
        }

        if self.auto_screenshot_path.is_some() && !self.auto_screenshot_requested {
            ctx.request_repaint_after(Duration::from_millis(80));
            let elapsed = self.startup_instant.elapsed();
            let boost_ready = !self.show_boost_cards_modal
                || !self.logged_in
                || self.boost_cards_fetched_session
                || (!self.boost_cards_inflight.load(Ordering::SeqCst)
                    && elapsed >= Duration::from_secs(12));
            let avatars_ready =
                self.avatar_pending.is_empty() || elapsed >= Duration::from_secs(12);
            let ready = self.scene_synced_once
                && self.preview_frames_after_sync >= 2
                && boost_ready
                && avatars_ready
                && elapsed >= Duration::from_secs(6);
            if ready || elapsed >= Duration::from_secs(45) {
                self.auto_screenshot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                ctx.request_repaint();
            }
        } else if self.auto_screenshot_path.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_profile();
        if let Some(flag) = self.live_stop_flag.take() {
            flag.store(true, Ordering::SeqCst);
        }
        if let Some(client) = self.bridge.take() {
            client.shutdown();
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    enable_per_monitor_dpi_awareness();
    let project_root = resolve_project_root();
    if std::env::args().any(|a| a == "--self-check") {
        attach_parent_console_if_needed();
        if let Err(err) = run_headless_self_check(&project_root) {
            eprintln!("SELF_CHECK_FAILED: {err}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let brand_icon = load_official_tiktok_icon(&project_root);
    let auto_shot = std::env::var("TTL_AUTO_SCREENSHOT_PATH")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);
    let auto_open_modal = if auto_shot.is_some() {
        std::env::var("TTL_AUTO_OPEN_MODAL")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    } else {
        None
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1220.0, 760.0])
        .with_min_inner_size([940.0, 600.0])
        .with_title(APP_WINDOW_TITLE);
    if let Some(icon) = &brand_icon {
        viewport = viewport.with_icon(Arc::new(egui::IconData {
            rgba: icon.rgba.clone(),
            width: icon.width,
            height: icon.height,
        }));
    }
    if auto_shot.is_some() {
        viewport = viewport.with_active(false);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        APP_WINDOW_TITLE,
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(StudioLiteApp::new(
                cc,
                project_root,
                brand_icon,
                auto_shot,
                auto_open_modal,
            )))
        }),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_handle_prefixes_at_sign_without_duplicating() {
        assert_eq!(format_account_handle("creator_id", "100"), "@creator_id");
        assert_eq!(format_account_handle("@creator_id", "100"), "@creator_id");
        assert_eq!(format_account_handle("", "998877"), "@998877");
        assert_eq!(format_account_handle("", ""), "Account");
    }

    #[test]
    fn shortcut_map_covers_canvas_keys_and_respects_modifiers() {
        use egui::{Key, Modifiers};
        let none = Modifiers::NONE;
        let shift = Modifiers::SHIFT;
        let ctrl = Modifiers::CTRL;
        assert_eq!(map_shortcut(Key::Delete, none), Some(Shortcut::Remove));
        assert_eq!(
            map_shortcut(Key::ArrowLeft, none),
            Some(Shortcut::Nudge {
                dx: -1,
                dy: 0,
                fast: false
            })
        );
        assert_eq!(
            map_shortcut(Key::ArrowDown, shift),
            Some(Shortcut::Nudge {
                dx: 0,
                dy: 1,
                fast: true
            })
        );
        assert_eq!(map_shortcut(Key::D, ctrl), Some(Shortcut::Duplicate));
        assert_eq!(map_shortcut(Key::Z, ctrl), Some(Shortcut::Undo));
        assert_eq!(map_shortcut(Key::Y, ctrl), Some(Shortcut::Redo));
        assert_eq!(
            map_shortcut(Key::Z, Modifiers::CTRL | Modifiers::SHIFT),
            Some(Shortcut::Redo)
        );
        assert_eq!(map_shortcut(Key::F2, none), Some(Shortcut::RenameScene));
        assert_eq!(
            map_shortcut(Key::Num1, none),
            Some(Shortcut::SwitchScene(0))
        );
        assert_eq!(
            map_shortcut(Key::Num9, none),
            Some(Shortcut::SwitchScene(8))
        );
        assert_eq!(map_shortcut(Key::F, none), Some(Shortcut::Fill));
        assert_eq!(map_shortcut(Key::H, none), Some(Shortcut::ToggleVisible));
        assert_eq!(map_shortcut(Key::L, none), Some(Shortcut::ToggleLock));
        assert_eq!(map_shortcut(Key::Escape, none), Some(Shortcut::Escape));
        assert_eq!(map_shortcut(Key::F, shift), None);
        assert_eq!(map_shortcut(Key::F, ctrl), None);
        assert_eq!(map_shortcut(Key::H, shift), None);
        assert_eq!(map_shortcut(Key::D, none), None);
        assert_eq!(map_shortcut(Key::H, ctrl), None);
        assert_eq!(map_shortcut(Key::Delete, Modifiers::ALT), None);
    }
}
