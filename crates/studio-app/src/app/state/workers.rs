use super::*;

pub(in crate::app) struct ActiveCanvasDrag {
    pub(in crate::app) layer_id: String,
    pub(in crate::app) handle: DragHandle,
    pub(in crate::app) last_bridge_push: Instant,
    pub(in crate::app) raw_layer: ObsLayer,
}

#[derive(Debug, Clone, Default)]
pub(in crate::app) struct ActiveBoostHandle {
    pub(in crate::app) task_id: String,
    pub(in crate::app) end_time: i64,
}

pub(in crate::app) fn optimize_bridge_response_pids(resp: &Value) {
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

pub(in crate::app) struct PreviewJob {
    pub(in crate::app) preview_gen: u64,
    pub(in crate::app) program_gen: u64,
    pub(in crate::app) canvas_w: i32,
    pub(in crate::app) canvas_h: i32,
    pub(in crate::app) target_phys_size: Option<(u32, u32)>,
    pub(in crate::app) userdata_dir: PathBuf,
    pub(in crate::app) studio_mode: bool,
    pub(in crate::app) layers: Vec<ObsLayer>,
    pub(in crate::app) prog_layers: Option<Vec<ObsLayer>>,
    pub(in crate::app) has_camera_or_media: bool,
    pub(in crate::app) has_mediasdk_capture_layer: bool,
    pub(in crate::app) allow_mediasdk_snapshot: bool,
    pub(in crate::app) fast_scale: bool,
    pub(in crate::app) is_dragging: bool,
    pub(in crate::app) client_opt: Option<Arc<BridgeClient>>,
}

pub(in crate::app) struct ActiveTransitionAnim {
    pub(in crate::app) kind: SceneTransitionKind,
    pub(in crate::app) duration_ms: u32,
    pub(in crate::app) direction: i32,
    pub(in crate::app) color: [u8; 4],
    pub(in crate::app) target_program: bool,
    pub(in crate::app) from_texture: Option<TextureHandle>,
    pub(in crate::app) created_at: Instant,
    pub(in crate::app) started_at: Option<Instant>,
}

pub(in crate::app) fn spawn_preview_worker(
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

pub(in crate::app) fn spawn_audio_peaks_worker(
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

pub(in crate::app) fn spawn_avatar_worker(
    tx: mpsc::Sender<WorkerMsg>,
    egui_ctx: egui::Context,
) -> mpsc::SyncSender<(Arc<BridgeClient>, String, Vec<String>)> {
    let (req_tx, req_rx) = mpsc::sync_channel::<(Arc<BridgeClient>, String, Vec<String>)>(96);
    let shared_rx = Arc::new(std::sync::Mutex::new(req_rx));
    for idx in 0..3 {
        let worker_rx = Arc::clone(&shared_rx);
        let worker_tx = tx.clone();
        let worker_ctx = egui_ctx.clone();
        let _ = thread::Builder::new()
            .name(format!("ttl-avatar-worker-{idx}"))
            .spawn(move || {
                set_current_thread_below_normal();
                loop {
                    let next_item = match worker_rx.lock() {
                        Ok(guard) => guard.recv().ok(),
                        Err(_) => None,
                    };
                    let Some((client, url, fallback_urls)) = next_item else {
                        break;
                    };
                    let image = client
                        .call(
                            "im.fetchAvatar",
                            json!({ "url": url, "fallbackUrls": fallback_urls }),
                            Duration::from_millis(12_000),
                        )
                        .ok()
                        .filter(|res| res["ok"].as_bool().unwrap_or(false))
                        .and_then(|res| res["pngBase64"].as_str().map(str::to_string))
                        .and_then(|b64| decode_base64_bytes(&b64))
                        .and_then(|bytes| decode_avatar_bytes_to_color_image(&bytes));
                    let _ = worker_tx.send(WorkerMsg::AvatarLoaded { url, image });
                    worker_ctx.request_repaint();
                }
            });
    }
    req_tx
}
