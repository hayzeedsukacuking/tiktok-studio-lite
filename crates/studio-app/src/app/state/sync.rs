use super::*;

impl StudioLiteApp {
    pub(in crate::app) fn populate_defaults_if_first_run(&mut self) {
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

    pub(in crate::app) fn trigger_scene_sync(&mut self) {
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

    pub(in crate::app) fn push_single_layer_transform(&self, layer: &ObsLayer) {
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

    pub(in crate::app) fn push_single_audio_channel(&self, ch: &ObsAudioChannel) {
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

    pub(in crate::app) fn tick_live_preview_and_audio_meters(&mut self, cadence: RuntimeCadence) {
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

    pub(in crate::app) fn refresh_sources(&mut self) {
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

    pub(in crate::app) fn refresh_sources_silent(&mut self) {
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

    pub(in crate::app) fn spawn_native_media_picker(&self, for_edit_layer_id: Option<String>) {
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

    pub(in crate::app) fn spawn_native_slideshow_picker(&self, layer_id: String) {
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

    pub(in crate::app) fn spawn_native_lut_picker(&self, layer_id: String, filter_id: String) {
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

    pub(in crate::app) fn spawn_native_record_folder_picker(&self) {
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

    pub(in crate::app) fn spawn_native_image_picker(&self, for_edit_layer_id: Option<String>) {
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

    pub(in crate::app) fn spawn_native_sound_picker(&self, kind: LiveFeedKind) {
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

    pub(in crate::app) fn spawn_native_alert_bg_picker(&self) {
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

    pub(in crate::app) fn apply_orientation(&mut self, portrait: bool) {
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

    pub(in crate::app) fn apply_speedtest_recommendation(&mut self) {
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
