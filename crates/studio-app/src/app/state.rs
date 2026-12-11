use super::*;

// Broadcast Studio Color System
pub(super) const BG_STAGE: Color32 = Color32::from_rgb(11, 13, 17); // #0B0D11
pub(super) const BG_CANVAS: Color32 = Color32::from_rgb(7, 8, 11); // #07080B
pub(super) const BG_CHROME: Color32 = Color32::from_rgb(15, 18, 24); // #0F1218
pub(super) const BG_DOCK: Color32 = Color32::from_rgb(19, 23, 31); // #13171F
pub(super) const BG_SURFACE: Color32 = Color32::from_rgb(25, 30, 40); // #191E28
pub(super) const BG_INPUT: Color32 = Color32::from_rgb(15, 19, 26); // #0F131A
pub(super) const BG_ROW_HOVER: Color32 = Color32::from_rgb(28, 35, 48); // #1C2330
pub(super) const BG_ROW_SELECTED: Color32 = Color32::from_rgb(33, 41, 56); // #212938

pub(super) const BORDER_DOCK: Color32 = Color32::from_rgb(35, 41, 54); // #232936
pub(super) const BORDER_SUBTLE: Color32 = Color32::from_rgb(29, 35, 46); // #1D232E
pub(super) const BORDER_CONTROL: Color32 = Color32::from_rgb(44, 53, 70); // #2C3546
pub(super) const BORDER_SELECTED: Color32 = Color32::from_rgb(62, 76, 100); // #3E4C64

pub(super) const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 245, 249); // #F1F5F9
pub(super) const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 163, 184); // #94A3B8
pub(super) const TEXT_MUTED: Color32 = Color32::from_rgb(100, 116, 139); // #64748B

pub(super) const ACCENT_CRIMSON: Color32 = Color32::from_rgb(225, 29, 72); // #E11D48
pub(super) const STATE_EMERALD: Color32 = Color32::from_rgb(16, 185, 129); // #10B981
pub(super) const STATE_AMBER: Color32 = Color32::from_rgb(245, 158, 11); // #F59E0B
pub(super) const STATE_RED: Color32 = Color32::from_rgb(239, 68, 68); // #EF4444

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SettingsTab {
    Stream,
    Output,
    Video,
    Audio,
    AutoAdapt,
    Hotkeys,
    About,
}

pub(super) const UNDO_STEPS: usize = 50;
pub(super) const DOCK_BUTTON_H: f32 = 26.0;

pub(super) const TRANSFORM_BAR_BUTTONS: [(&str, &str); 7] = [
    ("Fit", "Fit to canvas"),
    ("Fill", "Fill canvas (F)"),
    ("Stretch", "Stretch to canvas"),
    ("Center", "Center on canvas"),
    ("Flip H", "Flip horizontal"),
    ("Flip V", "Flip vertical"),
    ("Reset", "Reset transform"),
];
pub(super) const TRANSFORM_BAR_ACTIONS: [LayerAction; 7] = [
    LayerAction::Fit,
    LayerAction::Fill,
    LayerAction::Stretch,
    LayerAction::Center,
    LayerAction::FlipH,
    LayerAction::FlipV,
    LayerAction::Reset,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LayerAction {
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
pub(super) enum ConfirmAction {
    EndLive,
    RemoveScene(usize),
    ConsumeBoostCard { card_id: String, task_id: String },
}

#[derive(Debug, Clone)]
pub(super) struct SceneSnapshot {
    pub(super) scenes: Vec<ObsScene>,
    pub(super) active_scene_idx: usize,
}

pub(super) enum WorkerMsg {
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
    BrowserContentBoundsReady(Vec<BrowserContentBounds>),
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
    AlertSoundPicked {
        kind: LiveFeedKind,
        path: String,
    },
    AlertBgImagePicked(String),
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
    MobileCastProgress(EngineDownloadProgress),
    MobileCastFinished(Result<usize, String>),
    Error(String),
}

pub(crate) fn resolve_project_root() -> PathBuf {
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

pub(super) fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

pub(super) fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

pub(super) fn next_unique_id(prefix: &str) -> String {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{}_{}", now_unix_ms(), n)
}

pub(super) fn userdata_dir(project_root: &Path) -> PathBuf {
    resolve_userdata_dir(project_root)
}

pub(super) fn profile_file_path(project_root: &Path) -> PathBuf {
    userdata_dir(project_root).join("obs_studio_profile.json")
}

pub(crate) const APP_WINDOW_TITLE: &str = "TikTok LIVE Studio Lite";

pub(super) fn load_saved_profile(project_root: &Path) -> (ObsProfile, bool) {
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
        // Legacy profiles may contain an absolute `image_path` on Browser layers.
        // Clear it on load so Browser Source preview paths are always derived at runtime.
        for scene in &mut prof.scenes {
            for layer in &mut scene.layers {
                if layer.kind == LayerKind::Browser {
                    layer.image_path.clear();
                }
            }
        }
        return (prof, true);
    }
    (ObsProfile::default(), false)
}

pub(super) fn save_profile_to_disk(project_root: &Path, profile: &ObsProfile) {
    let dir = userdata_dir(project_root);
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(txt) = serde_json::to_string_pretty(profile) {
        let _ = std::fs::write(profile_file_path(project_root), txt);
    }
}

pub(super) fn format_account_handle(nickname: &str, uid: &str) -> String {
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

pub(crate) fn run_headless_self_check(project_root: &Path) -> Result<(), String> {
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

pub(super) struct ActiveCanvasDrag {
    pub(super) layer_id: String,
    pub(super) handle: DragHandle,
    pub(super) last_bridge_push: Instant,
    pub(super) raw_layer: ObsLayer,
}

#[derive(Debug, Clone, Default)]
pub(super) struct ActiveBoostHandle {
    pub(super) task_id: String,
    pub(super) end_time: i64,
}

pub(super) fn optimize_bridge_response_pids(resp: &Value) {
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

pub(super) struct PreviewJob {
    pub(super) preview_gen: u64,
    pub(super) program_gen: u64,
    pub(super) canvas_w: i32,
    pub(super) canvas_h: i32,
    pub(super) target_phys_size: Option<(u32, u32)>,
    pub(super) userdata_dir: PathBuf,
    pub(super) studio_mode: bool,
    pub(super) layers: Vec<ObsLayer>,
    pub(super) prog_layers: Option<Vec<ObsLayer>>,
    pub(super) has_camera_or_media: bool,
    pub(super) has_mediasdk_capture_layer: bool,
    pub(super) allow_mediasdk_snapshot: bool,
    pub(super) fast_scale: bool,
    pub(super) is_dragging: bool,
    pub(super) client_opt: Option<Arc<BridgeClient>>,
}

pub(super) struct ActiveTransitionAnim {
    pub(super) kind: SceneTransitionKind,
    pub(super) duration_ms: u32,
    pub(super) direction: i32,
    pub(super) color: [u8; 4],
    pub(super) target_program: bool,
    pub(super) from_texture: Option<TextureHandle>,
    pub(super) created_at: Instant,
    pub(super) started_at: Option<Instant>,
}

pub(super) fn spawn_preview_worker(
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
            type BoundsCacheVal = ((i32, i32, i32, i32), (u32, u32, u32, u32, u32, u32));
            let mut last_browser_bounds: HashMap<String, BoundsCacheVal> = HashMap::new();
            while let Ok(job) = job_rx.recv() {
                let (req_w, req_h) = job
                    .target_phys_size
                    .map(|(w, h)| (w.clamp(160, 1920), h.clamp(90, 1920)))
                    .unwrap_or((1280, 720));

                let mut frame_img = None;
                let local_res = if job.has_camera_or_media
                    && !job.is_dragging
                    && !job.studio_mode
                    && job.client_opt.is_some()
                {
                    None
                } else if let Ok(mut guard) = cache.lock() {
                    compose_local_obs_preview(
                        job.canvas_w,
                        job.canvas_h,
                        &job.layers,
                        &mut guard,
                        job.target_phys_size,
                        job.fast_scale || job.is_dragging,
                        Some(job.userdata_dir.as_path()),
                    )
                } else {
                    None
                };

                // MediaSDK GPU-to-disk snapshot is only a fallback for camera/media/mobile-cast
                // or occluded windows where local GDI capture failed. During active mouse drag,
                // skip slow disk JPEG round-trips so moving/resizing sources stays fluid at 60 FPS.
                let snap_cooldown_ms = if job.has_camera_or_media { 16 } else { 33 };
                let snap_cooldown_ok = !job.is_dragging
                    && (job.allow_mediasdk_snapshot || job.has_camera_or_media)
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
                    let snap_w = req_w.min(960);
                    let snap_h = req_h.min(960);
                    if let Ok(snap) = client.call(
                        "mediasdk.capturePreviewFrame",
                        json!({ "maxWidth": snap_w, "maxHeight": snap_h, "jpegQuality": 65 }),
                        Duration::from_millis(1200),
                    ) && snap["ok"].as_bool().unwrap_or(false)
                        && let Some(p) = snap["path"].as_str()
                    {
                        frame_img =
                            load_image_file_to_color_image(Path::new(p), job.target_phys_size);
                    }
                }

                if frame_img.is_none()
                    && let Some(res) = local_res
                    && (job.is_dragging
                        || !res.needs_mediasdk_fallback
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
                            Some(job.userdata_dir.as_path()),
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
                if !job.is_dragging
                    && job
                        .layers
                        .iter()
                        .any(|l| l.visible && l.kind == LayerKind::Browser)
                    && let Ok(mut guard) = cache.lock()
                {
                    let mut changed_bounds = Vec::new();
                    for layer in &job.layers {
                        if !layer.visible
                            || layer.kind != LayerKind::Browser
                            || !browser_auto_fit_enabled(layer)
                        {
                            continue;
                        }
                        let path = browser_frame_latest_path(&job.userdata_dir, &layer.id);
                        let path_str = path.to_string_lossy();
                        if let Some(b) = guard.visible_content_bounds(path_str.as_ref()) {
                            let crop_key = (
                                layer.crop_left.round() as i32,
                                layer.crop_top.round() as i32,
                                layer.crop_right.round() as i32,
                                layer.crop_bottom.round() as i32,
                            );
                            if last_browser_bounds.get(&layer.id) != Some(&(crop_key, b)) {
                                last_browser_bounds.insert(layer.id.clone(), (crop_key, b));
                                changed_bounds.push(BrowserContentBounds {
                                    layer_id: layer.id.clone(),
                                    img_w: b.0,
                                    img_h: b.1,
                                    min_x: b.2,
                                    min_y: b.3,
                                    max_x: b.4,
                                    max_y: b.5,
                                });
                            }
                        }
                    }
                    if !changed_bounds.is_empty() {
                        let _ = tx.send(WorkerMsg::BrowserContentBoundsReady(changed_bounds));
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

pub(super) fn spawn_audio_peaks_worker(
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

pub(super) fn spawn_avatar_worker(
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

pub struct StudioLiteApp {
    pub(super) project_root: PathBuf,
    pub(super) tx: mpsc::Sender<WorkerMsg>,
    pub(super) rx: mpsc::Receiver<WorkerMsg>,
    pub(super) bridge: Option<Arc<BridgeClient>>,

    // Window & Taskbar Icon (loaded at runtime from local TikTok LIVE Studio installation)
    pub(super) win32_window_icons: Option<OwnedWin32WindowIcons>,
    pub(super) win32_icons_applied: bool,

    // Runtime & Account state
    pub(super) busy_label: Option<String>,
    pub(super) error_banner: Option<String>,
    pub(super) ttnet_ready: bool,
    pub(super) metasec_ready: bool,
    pub(super) mediasdk_ready: bool,
    pub(super) logged_in: bool,
    pub(super) uid: String,
    pub(super) nickname: String,
    pub(super) host_avatar_url: String,

    // Account Modal
    pub(super) show_account_modal: bool,
    pub(super) qr_texture: Option<TextureHandle>,
    pub(super) qr_token: Option<String>,
    pub(super) qr_client_secret: String,
    pub(super) qr_scan_status: String,
    pub(super) qr_poll_inflight: Arc<AtomicBool>,
    pub(super) last_qr_poll: Instant,

    // Scenes, Sources, Audio Mixer, Output Profile
    pub(super) profile: ObsProfile,
    pub(super) catalog: HardwareCatalog,
    pub(super) selected_layer_id: Option<String>,
    pub(super) active_drag: Option<ActiveCanvasDrag>,
    pub(super) show_canvas_grid: bool,

    // Live Preview & VU Meter Workers (2 persistent reusable threads, zero per-tick OS thread churn)
    pub(super) preview_texture: Option<TextureHandle>,
    pub(super) program_preview_texture: Option<TextureHandle>,
    pub(super) preview_scene_gen: u64,
    pub(super) program_scene_gen: u64,
    pub(super) preview_tex_slot: u8,
    pub(super) program_tex_slot: u8,
    pub(super) preview_inflight: Arc<AtomicBool>,
    pub(super) preview_worker_tx: mpsc::SyncSender<PreviewJob>,
    pub(super) last_preview_tick: Instant,
    pub(super) last_stage_phys_size: Option<(u32, u32)>,
    pub(super) local_image_cache: Arc<std::sync::Mutex<PreviewImageCache>>,
    pub(super) preview_buffers_trimmed: bool,
    pub(super) preview_paused_by_eco: bool,
    pub(super) audio_peaks: HashMap<String, [f32; 2]>,
    pub(super) peaks_inflight: Arc<AtomicBool>,
    pub(super) peaks_worker_tx: mpsc::SyncSender<Arc<BridgeClient>>,
    pub(super) last_peaks_tick: Instant,
    pub(super) sync_inflight: Arc<AtomicBool>,
    pub(super) scene_synced_once: bool,
    pub(super) preview_frames_after_sync: u32,
    pub(super) scene_dirty: bool,
    pub(super) last_scene_sync: Instant,
    pub(super) last_slideshow_tick: Instant,
    pub(super) auto_screenshot_path: Option<PathBuf>,
    pub(super) auto_screenshot_requested: bool,
    pub(super) startup_instant: Instant,

    // OBS Studio Mode, Canvas Zoom, & Transitions
    pub(super) studio_mode: bool,
    pub(super) program_scene_idx: usize,
    pub(super) active_transition: Option<ActiveTransitionAnim>,
    pub(super) canvas_zoom: CanvasZoomMode,
    pub(super) canvas_pan: Vec2,
    pub(super) last_canvas_scale: f32,

    // Local Recording (MediaSDK STREAM_RECORD_FFMPEG)
    pub(super) is_recording: bool,
    pub(super) record_started_at: Option<Instant>,
    pub(super) record_output_path: String,
    pub(super) active_record_stream_id: String,

    // Modals & Clipboards
    pub(super) show_manage_broadcast_modal: bool,
    pub(super) show_advanced_audio_modal: bool,
    pub(super) show_add_source_modal: bool,
    pub(super) add_source_kind: LayerKind,
    pub(super) add_source_idx: usize,
    pub(super) add_source_name: String,
    pub(super) add_source_image_path: String,
    pub(super) add_source_media_path: String,
    pub(super) add_source_color: [u8; 4],
    pub(super) add_source_text: String,
    pub(super) add_source_nested_scene_idx: usize,

    pub(super) edit_source_layer_id: Option<String>,
    pub(super) edit_source_filters_layer_id: Option<String>,
    pub(super) selected_visual_filter_id: Option<String>,
    pub(super) visual_filter_clipboard: Vec<VisualFilterConfig>,
    pub(super) show_add_audio_modal: bool,
    pub(super) add_audio_kind: AudioChannelKind,
    pub(super) add_audio_kind_locked: bool,
    pub(super) add_audio_idx: usize,
    pub(super) add_audio_name: String,
    pub(super) edit_audio_channel_id: Option<String>,
    pub(super) edit_audio_filters_channel_id: Option<String>,
    pub(super) audio_filter_clipboard: Option<AudioFilterClipboard>,
    pub(super) audio_rename_id: Option<String>,
    pub(super) audio_rename_buf: String,
    pub(super) audio_rename_needs_focus: bool,

    pub(super) scene_rename_idx: Option<usize>,
    pub(super) scene_rename_buf: String,
    pub(super) scene_rename_needs_focus: bool,

    pub(super) show_settings_modal: bool,
    pub(super) settings_tab: SettingsTab,
    pub(super) capturing_hotkey: Option<HotkeyAction>,
    pub(super) pending_confirm: Option<ConfirmAction>,
    pub(super) pending_auto_frame_layers: HashSet<String>,

    // Boost Cards
    pub(super) show_boost_cards_modal: bool,
    pub(super) boost_cards: Vec<BoostCard>,
    pub(super) boost_cards_inflight: Arc<AtomicBool>,
    pub(super) boost_cards_fetched_session: bool,
    pub(super) boost_consume_inflight: Arc<AtomicBool>,
    pub(super) active_boost_task_id: Option<String>,
    pub(super) active_boost_end_time: i64,
    pub(super) active_boost_shared: Arc<std::sync::Mutex<Option<ActiveBoostHandle>>>,
    pub(super) boosted_users: i64,

    // Game Category Picker
    pub(super) game_tags_inflight: Arc<AtomicBool>,
    pub(super) game_tags_fetched_session: bool,
    pub(super) game_tag_search: String,
    pub(super) pending_game_tag_match: Option<(String, String)>,

    // Undo / redo of scene, source and transform edits
    pub(super) history: UndoHistory<SceneSnapshot>,
    pub(super) history_baseline: SceneSnapshot,
    pub(super) history_hold_until: Instant,
    pub(super) snap_guides: SnapGuides,
    pub(super) source_row_drag: Option<String>,

    // Live Broadcast Telemetry
    pub(super) is_live: bool,
    pub(super) live_stop_flag: Option<Arc<AtomicBool>>,
    pub(super) active_room_id: String,
    pub(super) active_stream_id: String,
    pub(super) live_started_at: Option<Instant>,
    pub(super) telemetry_bitrate_kbps: f64,
    pub(super) telemetry_fps: f64,
    pub(super) telemetry_drops: i64,
    pub(super) telemetry_delay_ms: i64,
    pub(super) telemetry_cpu_pct: f64,
    pub(super) telemetry_gpu_pct: f64,
    pub(super) stream_sync_status: Option<String>,
    pub(super) health_ticks: u32,
    pub(super) health_prev_drops: Option<i64>,
    pub(super) health_drop_delta: i64,

    // Live Feed (Comments, Follows, Gifts, Shares, Likes, Joins, Subscribes)
    pub(super) live_feed: LiveFeedState,
    pub(super) live_feed_settings_open: bool,
    pub(super) live_feed_popped_out: bool,
    pub(super) live_feed_always_on_top: bool,
    pub(super) live_feed_applied_transparency: Option<(bool, u8, bool)>,
    pub(super) live_feed_popout_icon_applied: bool,
    pub(super) last_alert_sound_at: Option<Instant>,
    pub(super) live_chat_draft: String,
    pub(super) live_chat_sending: bool,
    pub(super) avatar_worker_tx: mpsc::SyncSender<(Arc<BridgeClient>, String, Vec<String>)>,
    pub(super) avatar_textures: HashMap<String, TextureHandle>,
    pub(super) avatar_raw_images: HashMap<String, image::RgbaImage>,
    pub(super) avatar_pending: HashSet<String>,
    pub(super) avatar_failed: HashMap<String, (Instant, u8)>,
    pub(super) alert_queue: VecDeque<LiveFeedItem>,
    pub(super) active_alert: Option<(LiveFeedItem, Instant)>,
    pub(super) alert_render_slot: u8,
    pub(super) alert_last_rendered_key: HashMap<String, String>,
    pub(super) alert_bg_cached_image: Option<(String, image::RgbaImage)>,
    // Standalone Engine Status & Direct TikTok CDN Updater
    pub(super) engine_version: Option<String>,
    pub(super) engine_standalone: bool,
    pub(super) engine_bootstrap_open: bool,
    pub(super) engine_check_inflight: bool,
    pub(super) engine_update_info: Option<EngineUpdateCheck>,
    pub(super) engine_status_text: String,
    pub(super) engine_download_inflight: bool,
    pub(super) engine_auto_bootstrap_attempted: bool,
    pub(super) engine_download_cancel: Arc<AtomicBool>,
    pub(super) engine_download_progress: Option<EngineDownloadProgress>,
    pub(super) runtime_version_unsupported: Option<String>,
    pub(super) show_unsupported_runtime_modal: bool,
    pub(super) mobile_cast_installed: bool,
    pub(super) mobile_cast_inflight: bool,
    pub(super) mobile_cast_cancel: Arc<AtomicBool>,
    pub(super) mobile_cast_progress: Option<EngineDownloadProgress>,
    pub(super) mobile_cast_status: String,
    pub(super) add_source_mobile_proto: u8,
    pub(super) add_source_mobile_name: String,
    pub(super) add_source_browser_url: String,
    pub(super) add_source_browser_w: u32,
    pub(super) add_source_browser_h: u32,
    pub(super) add_source_browser_fps: u32,
    pub(super) add_source_browser_muted: bool,
    pub(super) add_source_browser_css: String,
    pub(super) edit_browser_url_draft: Option<(String, String)>,
    pub(super) add_source_alert_follow: bool,
    pub(super) add_source_alert_gift: bool,
    pub(super) add_source_alert_share: bool,
    pub(super) add_source_alert_duration: f32,
    pub(super) add_source_alert_light: bool,
    pub(super) _win_timer_guard: WinMultimediaTimerGuard,
}

impl StudioLiteApp {
    pub(crate) fn new(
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
        let (default_browser_w, default_browser_h) =
            default_browser_source_dimensions(profile.width, profile.height);

        let mut app = Self {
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
            live_feed_popped_out: false,
            live_feed_always_on_top: false,
            live_feed_applied_transparency: None,
            live_feed_popout_icon_applied: false,
            last_alert_sound_at: None,
            live_chat_draft: String::new(),
            live_chat_sending: false,
            avatar_worker_tx,
            avatar_textures: HashMap::new(),
            avatar_raw_images: HashMap::new(),
            avatar_pending: HashSet::new(),
            avatar_failed: HashMap::new(),
            alert_queue: VecDeque::new(),
            active_alert: None,
            alert_render_slot: 0,
            alert_last_rendered_key: HashMap::new(),
            alert_bg_cached_image: None,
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
            runtime_version_unsupported: None,
            show_unsupported_runtime_modal: false,
            mobile_cast_installed: is_mobile_casting_installed(&project_root),
            mobile_cast_inflight: false,
            mobile_cast_cancel: Arc::new(AtomicBool::new(false)),
            mobile_cast_progress: None,
            mobile_cast_status: String::new(),
            add_source_mobile_proto: 1, // iOS Wireless (AirPlay)
            add_source_mobile_name: "TikTok LIVE Studio Lite".into(),
            add_source_browser_url: String::new(),
            add_source_browser_w: default_browser_w,
            add_source_browser_h: default_browser_h,
            add_source_browser_fps: 20,
            add_source_browser_muted: false,
            add_source_browser_css: String::new(),
            edit_browser_url_draft: None,
            add_source_alert_follow: true,
            add_source_alert_gift: true,
            add_source_alert_share: true,
            add_source_alert_duration: 5.0,
            add_source_alert_light: false,
            _win_timer_guard: win_timer_guard,
        };

        if app.engine_standalone {
            let shortcut_root = project_root.clone();
            thread::spawn(move || {
                ensure_windows_start_menu_shortcut(&shortcut_root);
            });
        }
        suppress_mobile_cast_auto_uac(&project_root);
        app.check_staged_runtime_version_guard(None);
        Self::spawn_bridge_boot(project_root, tx);
        app
    }

    /// Reads `.runtime/resources/app/package.json` (and optional `bridge.ready` version) and
    /// verifies it against `SUPPORTED_RUNTIME_VERSIONS`. Opens a clear dialog and blocks
    /// streaming when an unsupported runtime is detected.
    pub(super) fn check_staged_runtime_version_guard(
        &mut self,
        bridge_ready_ver: Option<&str>,
    ) -> bool {
        let pkg_path = self
            .project_root
            .join(".runtime")
            .join("resources")
            .join("app")
            .join("package.json");
        let staged_present = self.engine_standalone || pkg_path.is_file();
        if !staged_present && bridge_ready_ver.is_none() {
            self.runtime_version_unsupported = None;
            return true;
        }
        if staged_present {
            let staged_ver = read_staged_package_json_version(&self.project_root);
            if let Err(err) = validate_runtime_version(staged_ver.as_deref()) {
                self.runtime_version_unsupported = Some(err);
                self.show_unsupported_runtime_modal = true;
                return false;
            }
        }
        if let Some(br_ver) = bridge_ready_ver
            && let Err(err) = validate_runtime_version(Some(br_ver))
        {
            self.runtime_version_unsupported = Some(err);
            self.show_unsupported_runtime_modal = true;
            return false;
        }
        self.runtime_version_unsupported = None;
        true
    }

    pub(super) fn spawn_bridge_boot(project_root: PathBuf, tx: mpsc::Sender<WorkerMsg>) {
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

    pub(super) fn check_engine_updates(&mut self, auto_install: bool) {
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

    pub(super) fn start_engine_cdn_install(
        &mut self,
        release: EngineReleaseInfo,
        ctx: &egui::Context,
    ) {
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

    pub(super) fn start_mobile_cast_download(&mut self, ctx: &egui::Context) {
        if self.mobile_cast_inflight || self.engine_download_inflight {
            return;
        }
        self.mobile_cast_inflight = true;
        self.mobile_cast_cancel.store(false, Ordering::SeqCst);
        self.mobile_cast_progress = Some(EngineDownloadProgress {
            stage: "Preparing Mobile Casting pack (~6.5 MB)...".into(),
            downloaded_bytes: 0,
            total_bytes: 0,
            files_done: 0,
            files_total: 0,
        });
        self.mobile_cast_status = "Downloading Mobile Casting (iOS & Android)...".into();

        let root = self.project_root.clone();
        let tx = self.tx.clone();
        let cancel = Arc::clone(&self.mobile_cast_cancel);
        let egui_ctx = ctx.clone();
        thread::spawn(move || {
            let res = install_mobile_casting_from_cdn(&root, &cancel, |prog| {
                let _ = tx.send(WorkerMsg::MobileCastProgress(prog));
                egui_ctx.request_repaint();
            });
            let _ = tx.send(WorkerMsg::MobileCastFinished(res));
            egui_ctx.request_repaint();
        });
    }

    pub(super) fn save_profile(&self) {
        save_profile_to_disk(&self.project_root, &self.profile);
    }

    pub(super) fn active_scene(&self) -> &ObsScene {
        let idx = self
            .profile
            .active_scene_idx
            .min(self.profile.scenes.len().saturating_sub(1));
        &self.profile.scenes[idx]
    }

    pub(super) fn active_scene_mut(&mut self) -> &mut ObsScene {
        let len = self.profile.scenes.len();
        let idx = self.profile.active_scene_idx.min(len.saturating_sub(1));
        &mut self.profile.scenes[idx]
    }

    pub(super) fn mark_scene_dirty(&mut self) {
        self.scene_dirty = true;
        self.save_profile();
    }

    pub(super) fn open_add_source_modal_for(&mut self, kind: LayerKind) {
        self.add_source_kind = kind;
        self.open_add_source_modal();
    }

    pub(super) fn layer_from_candidate(&self, cand: SourceCandidate, name: &str) -> ObsLayer {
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

    pub(super) fn try_auto_select_game_tag(&mut self, layer: &ObsLayer) {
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

    pub(super) fn fetch_game_tags(&mut self) {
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

    pub(super) fn has_active_boost(&self) -> bool {
        self.is_live
            && self
                .active_boost_task_id
                .as_deref()
                .is_some_and(|t| !t.is_empty())
            && now_unix_secs() < self.active_boost_end_time
    }

    pub(super) fn clear_active_boost(&mut self) {
        self.active_boost_task_id = None;
        self.active_boost_end_time = 0;
        self.boosted_users = 0;
        if let Ok(mut guard) = self.active_boost_shared.lock() {
            *guard = None;
        }
    }

    pub(super) fn fetch_boost_cards(&mut self, report_error: bool) {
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

    pub(super) fn consume_boost_card(&mut self, card_id: String, task_id: String) {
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

    pub(super) fn push_new_layer(&mut self, layer: ObsLayer) {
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
    pub(super) fn quick_add_source(&mut self, kind: LayerKind) {
        if kind == LayerKind::Monitor
            && let Some(mon) = self.catalog.monitors.first().cloned()
        {
            let layer = self.layer_from_candidate(mon, "");
            self.push_new_layer(layer);
            return;
        }
        self.open_add_source_modal_for(kind);
    }

    pub(super) fn snapshot(&self) -> SceneSnapshot {
        SceneSnapshot {
            scenes: self.profile.scenes.clone(),
            active_scene_idx: self.profile.active_scene_idx,
        }
    }

    pub(super) fn history_rebase(&mut self) {
        self.history_baseline = self.snapshot();
    }

    /// Turns a finished edit into one undo step. Runs once per frame but waits while the
    /// pointer is held, text is being typed, or a key nudge burst is still going.
    pub(super) fn history_tick(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down())
            || text_input_focused(ctx)
            || Instant::now() < self.history_hold_until
        {
            return;
        }
        self.history_flush();
    }

    pub(super) fn history_flush(&mut self) {
        if self.profile.scenes != self.history_baseline.scenes {
            let now = self.snapshot();
            let before = std::mem::replace(&mut self.history_baseline, now);
            self.history.record(before);
        } else {
            self.history_baseline.active_scene_idx = self.profile.active_scene_idx;
        }
    }

    pub(super) fn undo(&mut self) {
        self.history_flush();
        let current = self.snapshot();
        if let Some(prev) = self.history.undo(current) {
            self.restore_snapshot(prev);
        }
    }

    pub(super) fn redo(&mut self) {
        self.history_flush();
        let current = self.snapshot();
        if let Some(next) = self.history.redo(current) {
            self.restore_snapshot(next);
        }
    }

    pub(super) fn restore_snapshot(&mut self, snap: SceneSnapshot) {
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

    pub(super) fn userdata_dir(&self) -> PathBuf {
        userdata_dir(&self.project_root)
    }

    pub(super) fn generated_assets_dir(&self) -> PathBuf {
        self.userdata_dir().join("generated")
    }

    pub(super) fn program_scene_idx_safe(&self) -> usize {
        if self.studio_mode {
            self.program_scene_idx
                .min(self.profile.scenes.len().saturating_sub(1))
        } else {
            self.profile
                .active_scene_idx
                .min(self.profile.scenes.len().saturating_sub(1))
        }
    }

    pub(super) fn regenerate_generated_layer_asset(&mut self, layer_id: &str) -> bool {
        let gen_dir = self.generated_assets_dir();
        let image_cache = Arc::clone(&self.local_image_cache);
        let bg_path = self
            .profile
            .live_feed_settings
            .alert_bg_image_path
            .trim()
            .to_string();
        if !bg_path.is_empty()
            && self
                .alert_bg_cached_image
                .as_ref()
                .is_none_or(|(p, _)| p != &bg_path)
        {
            self.alert_bg_cached_image = std::fs::read(&bg_path)
                .ok()
                .and_then(|b| image::load_from_memory(&b).ok())
                .map(|img| (bg_path.clone(), img.to_rgba8()));
        } else if bg_path.is_empty() {
            self.alert_bg_cached_image = None;
        }
        let bg_img_clone = self
            .alert_bg_cached_image
            .as_ref()
            .map(|(_, im)| im.clone());
        let alert_css = self.profile.live_feed_settings.alert_custom_css.clone();
        let bg_override_rgba = self
            .profile
            .live_feed_settings
            .alert_use_custom_bg_color
            .then_some(self.profile.live_feed_settings.alert_bg_rgba);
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
            LayerKind::AlertBox => {
                let path = gen_dir.join(format!("alert_{}_0.png", layer.id));
                let show_sample = layer.alert_preview_always;
                let res = if show_sample {
                    let (sample_kind, alert_kind, body_text) = if layer.alert_show_follow {
                        (
                            LiveFeedKind::Follow,
                            AlertKind::Follow,
                            "New follower! Followed your channel",
                        )
                    } else if layer.alert_show_gift {
                        (
                            LiveFeedKind::Gift,
                            AlertKind::Gift,
                            "Sent Rose x5 (5 diamonds)",
                        )
                    } else {
                        (
                            LiveFeedKind::Share,
                            AlertKind::Share,
                            "Shared the LIVE stream!",
                        )
                    };
                    let sample = Self::sample_alert_item(sample_kind);
                    let compiled_theme = compile_feed_theme_css(&alert_css, layer.alert_light_card);
                    render_alert_box_png(
                        &path,
                        &AlertCardSpec {
                            kind: alert_kind,
                            username: &sample.username,
                            body_text,
                            count: sample.count,
                            diamonds: sample.diamonds,
                            light_card: layer.alert_light_card,
                            avatar: None,
                            theme: Some(&compiled_theme),
                            bg_override_rgba,
                            bg_image: bg_img_clone.as_ref(),
                        },
                    )
                } else {
                    render_transparent_alert_png(&path)
                };
                if let Ok((rw, rh)) = res {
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
            _ => {}
        }
        false
    }

    pub(super) fn sample_alert_item(kind: LiveFeedKind) -> LiveFeedItem {
        match kind {
            LiveFeedKind::Gift => LiveFeedItem {
                id: "900002".into(),
                kind: LiveFeedKind::Gift,
                user_id: String::new(),
                username: "ZallGaming".into(),
                display_id: "zallgaming".into(),
                text: "Sent Rose x5".into(),
                gift_id: "5655".into(),
                gift_name: "Rose".into(),
                group_id: String::new(),
                count: 5,
                diamonds: 5,
                repeat_end: true,
                avatar_url: String::new(),
                avatar_fallback_urls: Vec::new(),
                is_follower: true,
                badge_level: 12,
                fan_tier: String::new(),
            },
            LiveFeedKind::Share => LiveFeedItem {
                id: "900003".into(),
                kind: LiveFeedKind::Share,
                user_id: String::new(),
                username: "ZallGaming".into(),
                display_id: "zallgaming".into(),
                text: "Shared the LIVE stream!".into(),
                gift_id: String::new(),
                gift_name: String::new(),
                group_id: String::new(),
                count: 1,
                diamonds: 0,
                repeat_end: true,
                avatar_url: String::new(),
                avatar_fallback_urls: Vec::new(),
                is_follower: false,
                badge_level: 0,
                fan_tier: String::new(),
            },
            _ => LiveFeedItem {
                id: "900001".into(),
                kind: LiveFeedKind::Follow,
                user_id: String::new(),
                username: "ZallGaming".into(),
                display_id: "zallgaming".into(),
                text: "Followed your channel".into(),
                gift_id: String::new(),
                gift_name: String::new(),
                group_id: String::new(),
                count: 1,
                diamonds: 0,
                repeat_end: true,
                avatar_url: String::new(),
                avatar_fallback_urls: Vec::new(),
                is_follower: true,
                badge_level: 0,
                fan_tier: String::new(),
            },
        }
    }

    pub(super) fn enqueue_alert_item(&mut self, item: LiveFeedItem) {
        if self.alert_queue.len() >= 32 {
            self.alert_queue.pop_front();
        }
        self.alert_queue.push_back(item);
    }

    pub(super) fn trigger_test_alert(&mut self, kind: LiveFeedKind) {
        let mut item = Self::sample_alert_item(kind);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(1);
        item.id = stamp.to_string();
        self.active_alert = Some((item, Instant::now()));
        self.alert_last_rendered_key.clear();
    }

    pub(super) fn tick_alert_box_layers(&mut self) {
        let max_dur_secs = self
            .active_scene()
            .layers
            .iter()
            .filter(|l| l.kind == LayerKind::AlertBox)
            .map(|l| l.alert_duration_sec.clamp(2.0, 15.0))
            .fold(0.0_f32, f32::max);

        if max_dur_secs <= 0.0 {
            // No AlertBox layer in active scene; expire stale queue cheaply.
            if let Some((_, started)) = &self.active_alert
                && started.elapsed() >= Duration::from_secs(5)
            {
                self.active_alert = None;
            }
            return;
        }

        if let Some((_, started)) = &self.active_alert
            && started.elapsed() >= Duration::from_secs_f32(max_dur_secs)
        {
            self.active_alert = None;
        }
        if self.active_alert.is_none()
            && let Some(next) = self.alert_queue.pop_front()
        {
            self.active_alert = Some((next, Instant::now()));
        }

        let bg_path = self
            .profile
            .live_feed_settings
            .alert_bg_image_path
            .trim()
            .to_string();
        if !bg_path.is_empty()
            && self
                .alert_bg_cached_image
                .as_ref()
                .is_none_or(|(p, _)| p != &bg_path)
        {
            self.alert_bg_cached_image = std::fs::read(&bg_path)
                .ok()
                .and_then(|b| image::load_from_memory(&b).ok())
                .map(|img| (bg_path.clone(), img.to_rgba8()));
        } else if bg_path.is_empty() {
            self.alert_bg_cached_image = None;
        }
        let alert_css = self.profile.live_feed_settings.alert_custom_css.clone();
        let bg_override_rgba = self
            .profile
            .live_feed_settings
            .alert_use_custom_bg_color
            .then_some(self.profile.live_feed_settings.alert_bg_rgba);
        let style_sig = format!("{alert_css}|{bg_path}|{bg_override_rgba:?}");

        let gen_dir = self.generated_assets_dir();
        let active_item = self.active_alert.as_ref().map(|(it, _)| it.clone());
        let layer_metas: Vec<(String, bool, bool, bool, bool, bool)> = self
            .active_scene()
            .layers
            .iter()
            .filter(|l| l.kind == LayerKind::AlertBox)
            .map(|l| {
                (
                    l.id.clone(),
                    l.alert_show_follow,
                    l.alert_show_gift,
                    l.alert_show_share,
                    l.alert_light_card,
                    l.alert_preview_always,
                )
            })
            .collect();

        let mut updates: Vec<(String, String)> = Vec::new();
        for (layer_id, show_follow, show_gift, show_share, light_card, preview_always) in
            layer_metas
        {
            let matched = active_item.as_ref().filter(|it| match it.kind {
                LiveFeedKind::Follow => show_follow,
                LiveFeedKind::Gift => show_gift,
                LiveFeedKind::Share => show_share,
                _ => false,
            });
            // Keep Alert Box cleanly transparent when idle (both offline and LIVE) unless the user
            // clicks Test, receives a real Follow/Gift/Share, or pins "Keep preview visible".
            let show_idle_preview = preview_always;
            let preview_fallback = if matched.is_none() && show_idle_preview {
                let fallback_kind = if show_follow {
                    LiveFeedKind::Follow
                } else if show_gift {
                    LiveFeedKind::Gift
                } else {
                    LiveFeedKind::Share
                };
                Some(Self::sample_alert_item(fallback_kind))
            } else {
                None
            };
            let display_item = matched.or(preview_fallback.as_ref());

            let has_avatar = display_item
                .map(|it| {
                    !it.avatar_url.is_empty() && self.avatar_raw_images.contains_key(&it.avatar_url)
                })
                .unwrap_or(false);
            let render_key = match display_item {
                Some(it) => format!(
                    "show:{}:{:?}:{}:{}:{}:{}:{}:{style_sig}",
                    it.id, it.kind, it.count, it.diamonds, light_card, has_avatar, self.is_live
                ),
                None => format!("empty:{light_card}:{}", self.is_live),
            };
            if self.alert_last_rendered_key.get(&layer_id) == Some(&render_key) {
                continue;
            }

            self.alert_render_slot = 1 - self.alert_render_slot;
            let out_path =
                gen_dir.join(format!("alert_{}_{}.png", layer_id, self.alert_render_slot));
            let render_ok = match display_item {
                Some(it) => {
                    let (alert_kind, body_text) = match it.kind {
                        LiveFeedKind::Gift => {
                            let body = if it.diamonds > 0 {
                                format!(
                                    "Sent {} x{} ({} diamonds)",
                                    it.gift_name, it.count, it.diamonds
                                )
                            } else {
                                format!("Sent {} x{}", it.gift_name, it.count)
                            };
                            (AlertKind::Gift, body)
                        }
                        LiveFeedKind::Share => {
                            (AlertKind::Share, "Shared the LIVE stream!".to_string())
                        }
                        _ => (
                            AlertKind::Follow,
                            "New follower! Followed your channel".to_string(),
                        ),
                    };
                    let av_img = if it.avatar_url.is_empty() {
                        None
                    } else {
                        self.avatar_raw_images.get(&it.avatar_url)
                    };
                    let compiled_theme = compile_feed_theme_css(&alert_css, light_card);
                    render_alert_box_png(
                        &out_path,
                        &AlertCardSpec {
                            kind: alert_kind,
                            username: &it.username,
                            body_text: &body_text,
                            count: it.count,
                            diamonds: it.diamonds,
                            light_card,
                            avatar: av_img,
                            theme: Some(&compiled_theme),
                            bg_override_rgba,
                            bg_image: self.alert_bg_cached_image.as_ref().map(|(_, im)| im),
                        },
                    )
                    .is_ok()
                }
                None => render_transparent_alert_png(&out_path).is_ok(),
            };

            if render_ok {
                let p_str = out_path.to_string_lossy().into_owned();
                if let Ok(mut cache) = self.local_image_cache.lock() {
                    cache.invalidate_path(&p_str);
                }
                self.alert_last_rendered_key
                    .insert(layer_id.clone(), render_key);
                updates.push((layer_id, p_str));
            }
        }

        if updates.is_empty() {
            return;
        }
        for (layer_id, p_str) in &updates {
            if let Some(layer) = self
                .active_scene_mut()
                .layers
                .iter_mut()
                .find(|l| l.id == *layer_id)
            {
                layer.image_path = p_str.clone();
                layer.source_key = p_str.clone();
                layer.payload = json!({ "path": p_str });
            }
        }
        if let Some(client) = self.bridge.clone() {
            thread::spawn(move || {
                for (layer_id, p_str) in updates {
                    let _ = client.call(
                        "mediasdk.setImageFile",
                        json!({ "clientId": layer_id, "path": p_str }),
                        Duration::from_secs(3),
                    );
                }
            });
        }
    }

    pub(super) fn transition_bridge_json(&self) -> Value {
        let tr = &self.profile.transition;
        let rgb = ((tr.color[0] as u32) << 16) | ((tr.color[1] as u32) << 8) | (tr.color[2] as u32);
        json!({
            "kind": tr.kind.bridge_key(),
            "durationMs": tr.duration_ms,
            "direction": tr.direction,
            "color": rgb,
        })
    }

    pub(super) fn apply_scene_transition_to_bridge(&self) {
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

    pub(super) fn begin_scene_transition(&mut self, target_program: bool) {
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

    pub(super) fn execute_studio_transition(&mut self) {
        self.program_scene_idx = self
            .profile
            .active_scene_idx
            .min(self.profile.scenes.len().saturating_sub(1));
        self.begin_scene_transition(true);
        self.scene_dirty = true;
        self.trigger_scene_sync();
    }

    pub(super) fn switch_scene(&mut self, idx: usize) {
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

    pub(super) fn begin_scene_rename(&mut self, idx: usize) {
        if let Some(scene) = self.profile.scenes.get(idx) {
            self.scene_rename_buf = scene.name.clone();
            self.scene_rename_idx = Some(idx);
            self.scene_rename_needs_focus = true;
        }
    }

    pub(super) fn remove_scene(&mut self, idx: usize) {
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

    pub(super) fn nudge_selected(&mut self, dx: i32, dy: i32, fast: bool) {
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

    pub(super) fn apply_layer_action(&mut self, id: &str, action: LayerAction) {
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

    pub(super) fn any_modal_open(&self) -> bool {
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

    pub(super) fn close_top_modal(&mut self) -> bool {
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

    pub(super) fn open_add_source_modal(&mut self) {
        self.add_source_idx = 0;
        self.add_source_name = format!(
            "{} {}",
            self.add_source_kind.obs_name(),
            self.active_scene().layers.len() + 1
        );
        if self.add_source_kind == LayerKind::Browser {
            let (bw, bh) =
                default_browser_source_dimensions(self.profile.width, self.profile.height);
            self.add_source_browser_w = bw;
            self.add_source_browser_h = bh;
        }
        self.show_add_source_modal = true;
    }

    pub(super) fn populate_defaults_if_first_run(&mut self) {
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

    pub(super) fn trigger_scene_sync(&mut self) {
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

    pub(super) fn push_single_layer_transform(&self, layer: &ObsLayer) {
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

    pub(super) fn push_single_audio_channel(&self, ch: &ObsAudioChannel) {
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

    pub(super) fn tick_live_preview_and_audio_meters(&mut self, cadence: RuntimeCadence) {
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

        let is_dragging = self.active_drag.is_some();
        let effective_preview_ms = if is_dragging {
            Some(16)
        } else {
            cadence.preview_interval_ms
        };
        if let Some(preview_ms) = effective_preview_ms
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
            let has_camera_or_media = layers.iter().any(|l| {
                l.visible
                    && matches!(
                        l.kind,
                        LayerKind::Camera | LayerKind::Media | LayerKind::MobileCast
                    )
            });
            let has_mediasdk_capture_layer = layers.iter().any(|l| {
                l.visible
                    && matches!(
                        l.kind,
                        LayerKind::Monitor
                            | LayerKind::Window
                            | LayerKind::Game
                            | LayerKind::Camera
                            | LayerKind::MobileCast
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
                userdata_dir: self.userdata_dir(),
                studio_mode,
                layers,
                prog_layers,
                has_camera_or_media,
                has_mediasdk_capture_layer,
                allow_mediasdk_snapshot: cadence.allow_mediasdk_snapshot,
                fast_scale: cadence.fast_preview_scale || is_dragging,
                is_dragging,
                client_opt,
            };
            if self.preview_worker_tx.try_send(job).is_err() {
                self.preview_inflight.store(false, Ordering::SeqCst);
            }
        }
    }

    pub(super) fn refresh_sources(&mut self) {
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

    pub(super) fn refresh_sources_silent(&mut self) {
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

    pub(super) fn spawn_native_media_picker(&self, for_edit_layer_id: Option<String>) {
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

    pub(super) fn spawn_native_slideshow_picker(&self, layer_id: String) {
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

    pub(super) fn spawn_native_lut_picker(&self, layer_id: String, filter_id: String) {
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

    pub(super) fn spawn_native_record_folder_picker(&self) {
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

    pub(super) fn spawn_native_image_picker(&self, for_edit_layer_id: Option<String>) {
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

    pub(super) fn spawn_native_sound_picker(&self, kind: LiveFeedKind) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let ps_cmd = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Audio (*.wav;*.mp3;*.m4a;*.wma)|*.wav;*.mp3;*.m4a;*.wma'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
            let mut cmd = Command::new(studio_core::engine_updater::windows_powershell_exe());
            studio_core::hide_console_window(&mut cmd);
            if let Ok(out) = cmd
                .args(["-NoProfile", "-NonInteractive", "-Sta", "-Command", ps_cmd])
                .output()
            {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !picked.is_empty() {
                    let _ = tx.send(WorkerMsg::AlertSoundPicked { kind, path: picked });
                }
            }
        });
    }

    pub(super) fn spawn_native_alert_bg_picker(&self) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let ps_cmd = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'Images (*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif)|*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif|All files (*.*)|*.*'; if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }";
            let mut cmd = Command::new(studio_core::engine_updater::windows_powershell_exe());
            studio_core::hide_console_window(&mut cmd);
            if let Ok(out) = cmd
                .args(["-NoProfile", "-NonInteractive", "-Sta", "-Command", ps_cmd])
                .output()
            {
                let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !picked.is_empty() {
                    let _ = tx.send(WorkerMsg::AlertBgImagePicked(picked));
                }
            }
        });
    }

    pub(super) fn apply_orientation(&mut self, portrait: bool) {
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

    pub(super) fn apply_speedtest_recommendation(&mut self) {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_unique_id_generates_distinct_prefixed_identifiers() {
        let a = next_unique_id("browser");
        let b = next_unique_id("browser");
        assert!(a.starts_with("browser_"));
        assert!(b.starts_with("browser_"));
        assert_ne!(a, b);
    }

    #[test]
    fn load_saved_profile_handles_missing_file_bom_json_and_empty_scenes() {
        let base = std::env::temp_dir().join(format!(
            "ttl_state_profile_test_{}_{}",
            std::process::id(),
            now_unix_ms()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        // Missing file -> fresh default profile with migrated audio channels
        let (fresh, existed) = load_saved_profile(&base);
        assert!(!existed);
        assert!(fresh.audio_default_migrated);
        assert!(!fresh.scenes.is_empty());

        // UTF-8 BOM + empty scenes list -> recovers at least one scene cleanly
        let empty_scenes_prof = ObsProfile {
            width: 1080,
            height: 1920,
            is_portrait: true,
            scenes: Vec::new(),
            ..ObsProfile::default()
        };
        save_profile_to_disk(&base, &empty_scenes_prof);
        let prof_path = profile_file_path(&base);
        let saved_raw = std::fs::read_to_string(&prof_path).unwrap();
        std::fs::write(&prof_path, format!("\u{feff}{saved_raw}")).unwrap();
        let (loaded, existed2) = load_saved_profile(&base);
        assert!(existed2);
        assert_eq!(loaded.width, 1080);
        assert_eq!(loaded.height, 1920);
        assert!(loaded.is_portrait);
        assert_eq!(loaded.scenes.len(), 1);
        assert_eq!(loaded.scenes[0].id, "scene_1");

        // Legacy profile with persisted Browser `image_path` clears it on load
        let legacy_browser_prof = ObsProfile {
            scenes: vec![ObsScene {
                id: "s1".into(),
                name: "Main".into(),
                layers: vec![ObsLayer {
                    id: "browser_1".into(),
                    kind: LayerKind::Browser,
                    image_path: r"C:\old\browser_browser_1_latest.png".into(),
                    ..ObsLayer::default()
                }],
            }],
            ..ObsProfile::default()
        };
        save_profile_to_disk(&base, &legacy_browser_prof);
        let (loaded_legacy, existed3) = load_saved_profile(&base);
        assert!(existed3);
        assert!(loaded_legacy.scenes[0].layers[0].image_path.is_empty());

        let _ = std::fs::remove_dir_all(&base);
    }
}
