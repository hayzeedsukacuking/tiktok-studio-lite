use super::*;

struct BrowserSourceInput<'a> {
    id: String,
    name: &'a str,
    raw_url: &'a str,
    width: u32,
    height: u32,
    fps: u32,
    muted: bool,
    custom_css: &'a str,
    canvas_w: f32,
    canvas_h: f32,
}

fn build_browser_source_layer(input: BrowserSourceInput<'_>) -> Option<ObsLayer> {
    let url = input.raw_url.trim().to_string();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return None;
    }
    let bw = input.width.clamp(160, 1920) as f32;
    let bh = input.height.clamp(90, 1920) as f32;
    let bfps = input.fps.clamp(5, 30);
    let fit_w = bw.min(input.canvas_w);
    let fit_h = bh.min(input.canvas_h);
    Some(ObsLayer {
        id: input.id,
        name: if input.name.trim().is_empty() {
            "Browser".into()
        } else {
            input.name.trim().into()
        },
        kind: LayerKind::Browser,
        source_key: url.clone(),
        // Never persist an absolute frame path for Browser layers;
        // preview resolves `_latest.png` from `layer.id` + `userdata_dir()`.
        image_path: String::new(),
        payload: json!({
            "url": url,
            "muted": input.muted,
            "customCss": input.custom_css.trim(),
            "autoFitBounds": true,
        }),
        width: fit_w,
        height: fit_h,
        x: ((input.canvas_w - fit_w) * 0.5).round(),
        y: ((input.canvas_h - fit_h) * 0.5).round(),
        source_width: bw,
        source_height: bh,
        camera_fps: bfps as i32,
        show_cursor: false,
        force_winrt: false,
        ..ObsLayer::default()
    })
}

struct AlertBoxLayerInput<'a> {
    id: String,
    name: &'a str,
    show_follow: bool,
    show_gift: bool,
    show_share: bool,
    duration_sec: f32,
    light_card: bool,
    canvas_w: f32,
    canvas_h: f32,
}

fn build_alert_box_layer(input: AlertBoxLayerInput<'_>) -> ObsLayer {
    let w = (ALERT_BOX_DEFAULT_W as f32 * 0.85)
        .round()
        .min(input.canvas_w);
    let h = (ALERT_BOX_DEFAULT_H as f32 * 0.85)
        .round()
        .min(input.canvas_h);
    ObsLayer {
        id: input.id,
        name: if input.name.trim().is_empty() {
            "Alert Box".into()
        } else {
            input.name.trim().into()
        },
        kind: LayerKind::AlertBox,
        width: w,
        height: h,
        x: ((input.canvas_w - w) * 0.5).round(),
        y: (input.canvas_h * 0.08).round(),
        source_width: ALERT_BOX_DEFAULT_W as f32,
        source_height: ALERT_BOX_DEFAULT_H as f32,
        show_cursor: false,
        force_winrt: false,
        alert_show_follow: input.show_follow,
        alert_show_gift: input.show_gift,
        alert_show_share: input.show_share,
        alert_duration_sec: input.duration_sec.clamp(2.0, 15.0),
        alert_light_card: input.light_card,
        alert_preview_always: false,
        ..ObsLayer::default()
    }
}

impl StudioLiteApp {
    pub(super) fn ui_modals(&mut self, ctx: &egui::Context) {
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
        self.ui_modal_unsupported_runtime(ctx);
    }

    pub(super) fn ui_modal_engine_bootstrap(&mut self, ctx: &egui::Context) {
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
                    } else if let Some(info) = &self.engine_update_info
                        && info.supported
                    {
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

    pub(super) fn ui_modal_unsupported_runtime(&mut self, ctx: &egui::Context) {
        if !self.show_unsupported_runtime_modal {
            return;
        }
        let Some(detail) = self.runtime_version_unsupported.clone() else {
            self.show_unsupported_runtime_modal = false;
            return;
        };
        let detected = read_staged_package_json_version(&self.project_root)
            .or_else(|| self.engine_version.clone())
            .unwrap_or_else(|| "unknown".into());
        let supported = SUPPORTED_RUNTIME_VERSIONS.join(", ");
        let mut open = self.show_unsupported_runtime_modal;
        let mut close_clicked = false;
        show_studio_modal(
            ctx,
            "obs_unsupported_runtime_modal",
            "Unsupported TikTok LIVE Runtime",
            Some(ObsIcon::Gear),
            440.0,
            &mut open,
            |ui, inner_w| {
                ui.label(
                    RichText::new(detail)
                        .color(Color32::from_rgb(248, 113, 113))
                        .size(12.5),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Detected version: {detected}"))
                        .color(TEXT_PRIMARY)
                        .size(12.0),
                );
                ui.label(
                    RichText::new(format!("Supported version(s): {supported}"))
                        .color(TEXT_SECONDARY)
                        .size(12.0),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Streaming is disabled until a supported TikTok LIVE Studio runtime is staged, to prevent MediaSDK/webcast protocol mismatches.",
                    )
                    .color(TEXT_MUTED)
                    .size(11.5),
                );
                modal_footer_sep(ui, inner_w);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if modal_primary_button(ui, "OK", true).clicked() {
                        close_clicked = true;
                    }
                });
            },
        );
        self.show_unsupported_runtime_modal = open && !close_clicked;
    }

    pub(super) fn ui_modal_add_source(&mut self, ctx: &egui::Context) {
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
                    LayerKind::Browser => {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("URL (SociaBuzz, Saweria, StreamElements, etc.)")
                                .color(TEXT_SECONDARY)
                                .size(11.5),
                        );
                        ui.add_space(2.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.add_source_browser_url)
                                .hint_text("https://sociabuzz.com/... or https://saweria.co/...")
                                .desired_width(inner_w)
                                .margin(Margin::symmetric(10, 6)),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Width").color(TEXT_SECONDARY).size(11.5));
                            ui.add(
                                egui::DragValue::new(&mut self.add_source_browser_w)
                                    .range(160..=1920)
                                    .suffix(" px"),
                            );
                            ui.add_space(6.0);
                            ui.label(RichText::new("Height").color(TEXT_SECONDARY).size(11.5));
                            ui.add(
                                egui::DragValue::new(&mut self.add_source_browser_h)
                                    .range(90..=1920)
                                    .suffix(" px"),
                            );
                            ui.add_space(6.0);
                            ui.label(RichText::new("FPS").color(TEXT_SECONDARY).size(11.5));
                            ui.add(
                                egui::DragValue::new(&mut self.add_source_browser_fps)
                                    .range(5..=30),
                            );
                        });
                        ui.add_space(6.0);
                        ui.checkbox(&mut self.add_source_browser_muted, "Mute browser audio");
                        let trimmed = self.add_source_browser_url.trim();
                        trimmed.starts_with("http://") || trimmed.starts_with("https://")
                    }
                    LayerKind::AlertBox => {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("On-screen Alert Box (matches Live Feed card design)")
                                .color(TEXT_SECONDARY)
                                .size(11.5),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut self.add_source_alert_follow, "Follow");
                            ui.checkbox(&mut self.add_source_alert_gift, "Gift");
                            ui.checkbox(&mut self.add_source_alert_share, "Share");
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Display duration")
                                    .color(TEXT_SECONDARY)
                                    .size(11.5),
                            );
                            ui.add(
                                egui::DragValue::new(&mut self.add_source_alert_duration)
                                    .range(2.0..=15.0)
                                    .speed(0.5)
                                    .suffix(" s"),
                            );
                        });
                        ui.add_space(4.0);
                        ui.checkbox(&mut self.add_source_alert_light, "Light card style");
                        self.add_source_alert_follow
                            || self.add_source_alert_gift
                            || self.add_source_alert_share
                    }
                    LayerKind::MobileCast => {
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Connection Mode")
                                .color(TEXT_SECONDARY)
                                .size(11.5),
                        );
                        ui.add_space(4.0);
                        let modes: [(u8, &str); 4] = [
                            (1, "iOS Wireless (AirPlay)"),
                            (3, "iOS Wired (USB)"),
                            (0, "Android Wireless"),
                            (2, "Android Wired (USB)"),
                        ];
                        let cur_label = modes
                            .iter()
                            .find(|(p, _)| *p == self.add_source_mobile_proto)
                            .map_or("iOS Wireless (AirPlay)", |(_, l)| *l);
                        egui::ComboBox::from_id_salt("add_mobile_cast_proto_combo")
                            .selected_text(cur_label)
                            .width(inner_w)
                            .show_ui(ui, |ui| {
                                for (proto_id, lbl) in modes {
                                    ui.selectable_value(
                                        &mut self.add_source_mobile_proto,
                                        proto_id,
                                        lbl,
                                    );
                                }
                            });
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Cast Receiver Name")
                                .color(TEXT_SECONDARY)
                                .size(11.5),
                        );
                        ui.add_space(2.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.add_source_mobile_name)
                                .desired_width(inner_w)
                                .margin(Margin::symmetric(10, 6)),
                        );
                        true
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
                LayerKind::Browser => {
                    let id = next_unique_id("browser");
                    if let Some(layer) = build_browser_source_layer(BrowserSourceInput {
                        id: id.clone(),
                        name: &self.add_source_name,
                        raw_url: &self.add_source_browser_url,
                        width: self.add_source_browser_w,
                        height: self.add_source_browser_h,
                        fps: self.add_source_browser_fps,
                        muted: self.add_source_browser_muted,
                        custom_css: &self.add_source_browser_css,
                        canvas_w: cw,
                        canvas_h: ch,
                    }) {
                        self.active_scene_mut().layers.push(layer);
                        self.selected_layer_id = Some(id);
                        self.mark_scene_dirty();
                        should_close = true;
                    }
                }
                LayerKind::AlertBox => {
                    let id = next_unique_id("alert");
                    let layer = build_alert_box_layer(AlertBoxLayerInput {
                        id: id.clone(),
                        name: &self.add_source_name,
                        show_follow: self.add_source_alert_follow,
                        show_gift: self.add_source_alert_gift,
                        show_share: self.add_source_alert_share,
                        duration_sec: self.add_source_alert_duration,
                        light_card: self.add_source_alert_light,
                        canvas_w: cw,
                        canvas_h: ch,
                    });
                    self.active_scene_mut().layers.push(layer);
                    self.regenerate_generated_layer_asset(&id);
                    self.selected_layer_id = Some(id);
                    // Show a 5s sample alert immediately so the user can position & resize it on canvas
                    let test_kind = if self.add_source_alert_follow {
                        LiveFeedKind::Follow
                    } else if self.add_source_alert_gift {
                        LiveFeedKind::Gift
                    } else {
                        LiveFeedKind::Share
                    };
                    self.trigger_test_alert(test_kind);
                    self.mark_scene_dirty();
                    should_close = true;
                }
                LayerKind::MobileCast => {
                    let proto = self.add_source_mobile_proto;
                    let cast_name = if self.add_source_mobile_name.trim().is_empty() {
                        "TikTok LIVE Studio Lite".to_string()
                    } else {
                        self.add_source_mobile_name.trim().to_string()
                    };
                    let layer = ObsLayer {
                        id: next_unique_id("layer"),
                        name: if self.add_source_name.trim().is_empty() {
                            "Mobile Cast".into()
                        } else {
                            self.add_source_name.trim().into()
                        },
                        kind: LayerKind::MobileCast,
                        source_key: format!("mobile_cast:{proto}:{cast_name}"),
                        payload: json!({
                            "protocol": proto,
                            "castName": cast_name,
                        }),
                        width: (ch * 9.0 / 16.0).min(cw).round(),
                        height: ch,
                        x: ((cw - (ch * 9.0 / 16.0).min(cw)) * 0.5).round(),
                        y: 0.0,
                        source_width: 720.0,
                        source_height: 1280.0,
                        camera_fps: 60,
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

    pub(super) fn ui_modal_edit_source(&mut self, ctx: &egui::Context) {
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
        let mut refresh_browser_for_layer: Option<String> = None;
        let mut test_alert_kind_props: Option<LiveFeedKind> = None;
        let mut pick_alert_sound_props: Option<LiveFeedKind> = None;
        let mut pick_alert_bg_img_props = false;
        let mut clear_alert_bg_img_props = false;
        let mut alert_feed_modified = false;
        let mut clicked_done_props = false;
        let mut alert_feed_settings = self.profile.live_feed_settings.clone();
        let mut browser_url_draft = self
            .edit_browser_url_draft
            .take()
            .filter(|(lid, _)| lid == &edit_id)
            .map(|(_, draft)| draft);
        let is_alert_layer = self
            .active_scene()
            .layers
            .iter()
            .any(|l| l.id == edit_id && l.kind == LayerKind::AlertBox);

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
            if is_alert_layer {
                "Alert Box Properties"
            } else {
                "Source Properties"
            },
            Some(if is_alert_layer {
                ObsIcon::AlertBox
            } else {
                ObsIcon::Gear
            }),
            if is_alert_layer { 840.0 } else { 440.0 },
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
                    LayerKind::Browser => {
                        let committed_url = layer
                            .payload
                            .get("url")
                            .and_then(Value::as_str)
                            .unwrap_or(layer.source_key.as_str())
                            .to_string();
                        let draft_url =
                            browser_url_draft.get_or_insert_with(|| committed_url.clone());
                        let mut cur_muted = layer
                            .payload
                            .get("muted")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        let mut cur_auto_fit = browser_auto_fit_enabled(layer);
                        let mut cur_css = layer
                            .payload
                            .get("customCss")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let mut cur_w = (layer.source_width.round() as u32).clamp(160, 1920);
                        let mut cur_h = (layer.source_height.round() as u32).clamp(90, 1920);
                        let prev_w = cur_w;
                        let prev_h = cur_h;
                        let mut other_changed = false;
                        let mut auto_fit_toggled = false;
                        let mut reset_border_clicked = false;

                        ui.label(RichText::new("URL").color(TEXT_SECONDARY).size(12.0));
                        let url_resp = ui.add(
                            egui::TextEdit::singleline(draft_url)
                                .desired_width(inner_w)
                                .margin(Margin::symmetric(8, 5)),
                        );
                        let url_commit_requested = url_resp.lost_focus()
                            || (url_resp.has_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Width");
                            if ui
                                .add(
                                    egui::DragValue::new(&mut cur_w)
                                        .range(160..=1920)
                                        .suffix(" px"),
                                )
                                .changed()
                            {
                                other_changed = true;
                            }
                            ui.label("Height");
                            if ui
                                .add(
                                    egui::DragValue::new(&mut cur_h)
                                        .range(90..=1920)
                                        .suffix(" px"),
                                )
                                .changed()
                            {
                                other_changed = true;
                            }
                            ui.label("FPS");
                            if ui
                                .add(egui::DragValue::new(&mut layer.camera_fps).range(5..=30))
                                .changed()
                            {
                                other_changed = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut cur_muted, "Mute browser audio").changed() {
                                other_changed = true;
                            }
                            if ui
                                .checkbox(&mut cur_auto_fit, "Auto-fit border to content")
                                .changed()
                            {
                                auto_fit_toggled = true;
                            }
                        });
                        ui.label(
                            RichText::new("Custom CSS (optional)")
                                .color(TEXT_SECONDARY)
                                .size(11.5),
                        );
                        if ui
                            .add(
                                egui::TextEdit::multiline(&mut cur_css)
                                    .desired_rows(2)
                                    .desired_width(inner_w),
                            )
                            .changed()
                        {
                            other_changed = true;
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button("Refresh Cache").clicked() {
                                refresh_browser_for_layer = Some(layer.id.clone());
                            }
                            if ui.button("Reset Border").clicked() {
                                reset_border_clicked = true;
                            }
                        });
                        let trimmed_draft = draft_url.trim().to_string();
                        let url_changed = url_commit_requested && trimmed_draft != committed_url;
                        let dims_changed = cur_w != prev_w || cur_h != prev_h;
                        if reset_border_clicked {
                            cur_auto_fit = true;
                            reset_layer_crop_preserving_visual_position(layer);
                            if let Some(obj) = layer.payload.as_object_mut() {
                                obj.insert("autoFitBounds".into(), json!(true));
                            }
                            trigger_transform_only = Some(layer.clone());
                        } else if auto_fit_toggled && !url_changed && !other_changed {
                            if let Some(obj) = layer.payload.as_object_mut() {
                                obj.insert("autoFitBounds".into(), json!(cur_auto_fit));
                            }
                            if cur_auto_fit {
                                reset_layer_crop_preserving_visual_position(layer);
                            }
                            trigger_transform_only = Some(layer.clone());
                        }
                        if url_changed || other_changed {
                            let effective_url = if url_changed {
                                trimmed_draft
                            } else {
                                committed_url
                            };
                            if (url_changed || dims_changed) && cur_auto_fit {
                                reset_layer_crop_preserving_visual_position(layer);
                            }
                            layer.source_key = effective_url.clone();
                            layer.source_width = cur_w as f32;
                            layer.source_height = cur_h as f32;
                            layer.payload = json!({
                                "url": effective_url,
                                "muted": cur_muted,
                                "customCss": cur_css,
                                "autoFitBounds": cur_auto_fit,
                            });
                            trigger_full_sync = true;
                        }
                    }
                    LayerKind::AlertBox => {
                        let col_w = ((inner_w - 20.0) * 0.5).max(340.0);
                        ui.horizontal_top(|ui| {
                            // LEFT COLUMN: Events & Display + Alert Audio (Follow / Gift / Share)
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                ui.spacing_mut().item_spacing.y = 6.0;
                                ui.label(RichText::new("Events & Display").strong().size(12.0));
                                ui.horizontal(|ui| {
                                    if ui
                                        .checkbox(&mut layer.alert_show_follow, "Follow")
                                        .changed()
                                    {
                                        trigger_regen_asset = true;
                                    }
                                    if ui.checkbox(&mut layer.alert_show_gift, "Gift").changed() {
                                        trigger_regen_asset = true;
                                    }
                                    if ui.checkbox(&mut layer.alert_show_share, "Share").changed() {
                                        trigger_regen_asset = true;
                                    }
                                    ui.add_space(6.0);
                                    ui.label("Duration");
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut layer.alert_duration_sec)
                                                .range(2.0..=15.0)
                                                .speed(0.5)
                                                .suffix(" s"),
                                        )
                                        .changed()
                                    {
                                        trigger_regen_asset = true;
                                    }
                                });
                                ui.horizontal(|ui| {
                                    if ui
                                        .checkbox(&mut layer.alert_light_card, "Light card")
                                        .changed()
                                    {
                                        trigger_regen_asset = true;
                                    }
                                    if ui
                                        .checkbox(
                                            &mut layer.alert_preview_always,
                                            "Keep preview visible (for positioning)",
                                        )
                                        .changed()
                                    {
                                        trigger_regen_asset = true;
                                    }
                                });

                                ui.separator();
                                if ui
                                    .checkbox(
                                        &mut alert_feed_settings.sound_enabled,
                                        RichText::new("Alert Audio (Follow / Gift / Share)")
                                            .strong()
                                            .size(12.0),
                                    )
                                    .changed()
                                {
                                    alert_feed_modified = true;
                                }
                                for (kind, title, default_desc) in [
                                    (LiveFeedKind::Follow, "Follow", "TikTok OG (ding.wav)"),
                                    (LiveFeedKind::Gift, "Gift", "TikTok OG (coins.wav)"),
                                    (LiveFeedKind::Share, "Share", "Studio Share Chime"),
                                ] {
                                    egui::Frame::new()
                                        .fill(BG_STAGE)
                                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(Margin::symmetric(8, 5))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                let en_ref = match kind {
                                                    LiveFeedKind::Follow => {
                                                        &mut alert_feed_settings.sound_follow
                                                    }
                                                    LiveFeedKind::Gift => {
                                                        &mut alert_feed_settings.sound_gift
                                                    }
                                                    _ => &mut alert_feed_settings.sound_share,
                                                };
                                                if ui
                                                    .checkbox(en_ref, RichText::new(title).strong())
                                                    .changed()
                                                {
                                                    alert_feed_modified = true;
                                                }
                                                let cur_custom = alert_feed_settings
                                                    .custom_sound_for(kind)
                                                    .to_string();
                                                let file_lbl = if cur_custom.is_empty() {
                                                    default_desc.to_string()
                                                } else {
                                                    Path::new(&cur_custom)
                                                        .file_name()
                                                        .and_then(|n| n.to_str())
                                                        .unwrap_or(cur_custom.as_str())
                                                        .to_string()
                                                };
                                                ui.label(
                                                    RichText::new(file_lbl)
                                                        .color(TEXT_MUTED)
                                                        .size(10.5),
                                                );
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        if !cur_custom.is_empty()
                                                            && ui.small_button("Reset").clicked()
                                                        {
                                                            match kind {
                                                                LiveFeedKind::Follow => {
                                                                    alert_feed_settings
                                                                        .custom_sound_follow
                                                                        .clear();
                                                                }
                                                                LiveFeedKind::Gift => {
                                                                    alert_feed_settings
                                                                        .custom_sound_gift
                                                                        .clear();
                                                                }
                                                                _ => {
                                                                    alert_feed_settings
                                                                        .custom_sound_share
                                                                        .clear();
                                                                }
                                                            }
                                                            alert_feed_modified = true;
                                                        }
                                                        if ui.small_button("Import...").clicked() {
                                                            pick_alert_sound_props = Some(kind);
                                                        }
                                                        if ui.small_button("Test").clicked() {
                                                            test_alert_kind_props = Some(kind);
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                }
                            });

                            ui.separator();

                            // RIGHT COLUMN: Alert Background (Image/Color) + Custom Code (CSS) + Test buttons
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                ui.spacing_mut().item_spacing.y = 6.0;
                                ui.label(
                                    RichText::new("Alert Background (PNG / JPG / WEBP / GIF or Color)")
                                        .strong()
                                        .size(12.0),
                                );
                                ui.horizontal(|ui| {
                                    let cur_bg = alert_feed_settings
                                        .alert_bg_image_path
                                        .trim()
                                        .to_string();
                                    let bg_lbl = if cur_bg.is_empty() {
                                        "Image: None (use theme)".to_string()
                                    } else {
                                        let base = Path::new(&cur_bg)
                                            .file_name()
                                            .and_then(|n| n.to_str())
                                            .unwrap_or(cur_bg.as_str());
                                        format!("Image: {base}")
                                    };
                                    ui.label(
                                        RichText::new(bg_lbl).color(TEXT_SECONDARY).size(11.0),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if !cur_bg.is_empty()
                                            && ui.small_button("Clear").clicked()
                                        {
                                            alert_feed_settings.alert_bg_image_path.clear();
                                            clear_alert_bg_img_props = true;
                                            alert_feed_modified = true;
                                            trigger_regen_asset = true;
                                        }
                                        if ui.small_button("Import Image...").clicked() {
                                            pick_alert_bg_img_props = true;
                                        }
                                    });
                                });
                                ui.horizontal(|ui| {
                                    if ui
                                        .checkbox(
                                            &mut alert_feed_settings.alert_use_custom_bg_color,
                                            "Custom background / tint color",
                                        )
                                        .changed()
                                    {
                                        alert_feed_modified = true;
                                        trigger_regen_asset = true;
                                    }
                                    if alert_feed_settings.alert_use_custom_bg_color
                                        && ui
                                            .color_edit_button_srgba_unmultiplied(
                                                &mut alert_feed_settings.alert_bg_rgba,
                                            )
                                            .changed()
                                    {
                                        alert_feed_modified = true;
                                        trigger_regen_asset = true;
                                    }
                                });

                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Custom Code (Fast Native CSS)")
                                            .strong()
                                            .size(12.0),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if !alert_feed_settings
                                            .alert_custom_css
                                            .trim()
                                            .is_empty()
                                            && ui.small_button("Reset Default").clicked()
                                        {
                                            alert_feed_settings.alert_custom_css.clear();
                                            alert_feed_modified = true;
                                            trigger_regen_asset = true;
                                        }
                                    });
                                });
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new("Presets:").color(TEXT_MUTED).size(10.5),
                                    );
                                    for preset in FeedCssPreset::ALL {
                                        if ui.small_button(preset.label()).clicked() {
                                            alert_feed_settings.alert_custom_css =
                                                preset.css_source().to_string();
                                            alert_feed_modified = true;
                                            trigger_regen_asset = true;
                                        }
                                    }
                                });
                                if ui
                                    .add(
                                        egui::TextEdit::multiline(
                                            &mut alert_feed_settings.alert_custom_css,
                                        )
                                        .code_editor()
                                        .desired_rows(5)
                                        .desired_width(col_w)
                                        .hint_text(
                                            ":root {\n  --card-bg: rgba(18, 22, 30, 0.92);\n  --card-radius: 8px;\n  --follow-color: #00f2ea;\n  --gift-color: #facc15;\n  --share-color: #38bdf8;\n}",
                                        ),
                                    )
                                    .changed()
                                {
                                    alert_feed_modified = true;
                                    trigger_regen_asset = true;
                                }
                                ui.horizontal(|ui| {
                                    if ui.button("Test Follow").clicked() {
                                        test_alert_kind_props = Some(LiveFeedKind::Follow);
                                    }
                                    if ui.button("Test Gift").clicked() {
                                        test_alert_kind_props = Some(LiveFeedKind::Gift);
                                    }
                                    if ui.button("Test Share").clicked() {
                                        test_alert_kind_props = Some(LiveFeedKind::Share);
                                    }
                                });
                            });
                        });
                    }
                    LayerKind::MobileCast => {
                        let mut cur_proto = layer
                            .payload
                            .get("protocol")
                            .and_then(Value::as_u64)
                            .unwrap_or(1) as u8;
                        let mut cur_name = layer
                            .payload
                            .get("castName")
                            .and_then(Value::as_str)
                            .unwrap_or("TikTok LIVE Studio Lite")
                            .to_string();
                        let modes: [(u8, &str); 4] = [
                            (1, "iOS Wireless (AirPlay)"),
                            (3, "iOS Wired (USB)"),
                            (0, "Android Wireless"),
                            (2, "Android Wired (USB)"),
                        ];
                        let cur_lbl = modes
                            .iter()
                            .find(|(p, _)| *p == cur_proto)
                            .map_or("iOS Wireless (AirPlay)", |(_, l)| *l);
                        ui.label(
                            RichText::new("Connection Mode")
                                .color(TEXT_SECONDARY)
                                .size(12.0),
                        );
                        let mut changed = false;
                        egui::ComboBox::from_id_salt("edit_mobile_proto_combo")
                            .selected_text(cur_lbl)
                            .width(360.0)
                            .show_ui(ui, |ui| {
                                for (pid, lbl) in modes {
                                    if ui.selectable_value(&mut cur_proto, pid, lbl).changed() {
                                        changed = true;
                                    }
                                }
                            });
                        ui.label(
                            RichText::new("Cast Receiver Name")
                                .color(TEXT_SECONDARY)
                                .size(12.0),
                        );
                        if ui.text_edit_singleline(&mut cur_name).changed() {
                            changed = true;
                        }
                        if changed {
                            layer.source_key = format!("mobile_cast:{cur_proto}:{cur_name}");
                            layer.payload = json!({
                                "protocol": cur_proto,
                                "castName": cur_name,
                            });
                            trigger_full_sync = true;
                        }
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
                let mut crop_mod = false;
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
                        crop_mod |= ui
                            .add(
                                egui::DragValue::new(&mut layer.crop_left)
                                    .range(0.0..=3000.0)
                                    .fixed_decimals(0),
                            )
                            .changed();
                        ui.label("Crop Right");
                        crop_mod |= ui
                            .add(
                                egui::DragValue::new(&mut layer.crop_right)
                                    .range(0.0..=3000.0)
                                    .fixed_decimals(0),
                            )
                            .changed();
                        ui.end_row();

                        ui.label("Crop Top");
                        crop_mod |= ui
                            .add(
                                egui::DragValue::new(&mut layer.crop_top)
                                    .range(0.0..=3000.0)
                                    .fixed_decimals(0),
                            )
                            .changed();
                        ui.label("Crop Bottom");
                        crop_mod |= ui
                            .add(
                                egui::DragValue::new(&mut layer.crop_bottom)
                                    .range(0.0..=3000.0)
                                    .fixed_decimals(0),
                            )
                            .changed();
                        ui.end_row();
                    });

                if crop_mod && layer.kind == LayerKind::Browser {
                    if let Some(obj) = layer.payload.as_object_mut() {
                        obj.insert("autoFitBounds".into(), json!(false));
                    }
                    t_mod = true;
                } else if crop_mod {
                    t_mod = true;
                }

                if t_mod {
                    trigger_transform_only = Some(layer.clone());
                }

                ui.add_space(6.0);
                ui.separator();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let done_btn = egui::Button::new(
                        RichText::new("Done")
                            .color(Color32::WHITE)
                            .strong()
                            .size(12.0),
                    )
                    .fill(OBS_BLUE_SELECTED)
                    .stroke(Stroke::new(1.0_f32, OBS_BLUE_ACCENT))
                    .corner_radius(CornerRadius::same(4))
                    .min_size(Vec2::new(84.0, 28.0));
                    if ui.add(done_btn).clicked() {
                        clicked_done_props = true;
                    }
                });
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
        if let Some(lid) = refresh_browser_for_layer
            && let Some(client) = self.bridge.clone()
        {
            let tx = self.tx.clone();
            thread::spawn(move || {
                let res = client.call(
                    "mediasdk.refreshBrowserSource",
                    json!({ "clientId": lid }),
                    Duration::from_secs(10),
                );
                if let Err(err) = res {
                    let _ = tx.send(WorkerMsg::Error(format!("Browser refresh failed: {err}")));
                }
            });
        }
        if clear_alert_bg_img_props {
            self.alert_bg_cached_image = None;
        }
        if alert_feed_modified {
            self.profile.live_feed_settings = alert_feed_settings;
            self.alert_last_rendered_key.clear();
            self.save_profile();
        }
        if let Some(kind) = pick_alert_sound_props {
            self.spawn_native_sound_picker(kind);
        }
        if pick_alert_bg_img_props {
            self.spawn_native_alert_bg_picker();
        }
        if let Some(kind) = test_alert_kind_props {
            self.trigger_test_alert(kind);
            play_live_alert_sound(kind, &self.project_root, &self.profile.live_feed_settings);
        }
        if trigger_regen_asset {
            self.alert_last_rendered_key.remove(&edit_id);
            self.regenerate_generated_layer_asset(&edit_id);
            self.mark_scene_dirty();
        } else if trigger_full_sync {
            self.mark_scene_dirty();
        } else if let Some(l) = trigger_transform_only {
            self.pending_auto_frame_layers.remove(&l.id);
            self.push_single_layer_transform(&l);
            self.save_profile();
        }
        if clicked_done_props {
            if let Some(draft) = browser_url_draft.take() {
                let trimmed = draft.trim().to_string();
                if let Some(layer) = self
                    .active_scene_mut()
                    .layers
                    .iter_mut()
                    .find(|l| l.id == edit_id && l.kind == LayerKind::Browser)
                {
                    let committed = layer
                        .payload
                        .get("url")
                        .and_then(Value::as_str)
                        .unwrap_or(layer.source_key.as_str());
                    if trimmed != committed {
                        layer.source_key = trimmed.clone();
                        if let Some(obj) = layer.payload.as_object_mut() {
                            obj.insert("url".into(), json!(trimmed));
                        } else {
                            layer.payload = json!({ "url": trimmed });
                        }
                        self.mark_scene_dirty();
                    }
                }
            }
            self.save_profile();
            open = false;
        }
        if !open {
            self.edit_source_layer_id = None;
            self.edit_browser_url_draft = None;
        } else {
            self.edit_browser_url_draft = browser_url_draft.map(|draft| (edit_id, draft));
        }
    }

    pub(super) fn ui_modal_source_filters(&mut self, ctx: &egui::Context) {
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

    pub(super) fn ui_modal_add_audio(&mut self, ctx: &egui::Context) {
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

    pub(super) fn ui_modal_edit_audio(&mut self, ctx: &egui::Context) {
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

    pub(super) fn ui_modal_audio_filters(&mut self, ctx: &egui::Context) {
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

    pub(super) fn ui_modal_advanced_audio_properties(&mut self, ctx: &egui::Context) {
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

    pub(super) fn ui_modal_manage_broadcast(&mut self, ctx: &egui::Context) {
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

    pub(super) fn ui_modal_boost_cards(&mut self, ctx: &egui::Context) {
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

    pub(super) fn ui_modal_confirm(&mut self, ctx: &egui::Context) {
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

    pub(super) fn ui_modal_obs_settings(&mut self, ctx: &egui::Context) {
        if !self.show_settings_modal {
            return;
        }
        let mut open = self.show_settings_modal;
        let mut clicked_done_settings = false;
        let mut changed_canvas = false;
        let mut run_speedtest_calc = false;
        let mut browse_record_dir = false;
        let mut open_adv_audio = false;
        let mut check_engine_now = false;
        let mut install_engine_rel: Option<EngineReleaseInfo> = None;
        let mut cancel_engine_dl = false;
        let mut install_mobile_cast_now = false;
        let mut cancel_mobile_cast_dl = false;
        let mut remove_mobile_cast_now = false;
        let mut run_usb_driver_once = false;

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
                            (SettingsTab::About, "About / Legal"),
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
                                            && info.supported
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

                                ui.add_space(12.0);
                                ui.separator();
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("Optional: Mobile Casting (iOS & Android)")
                                        .color(TEXT_PRIMARY)
                                        .strong()
                                        .size(12.5),
                                );
                                ui.label(
                                    RichText::new(if self.mobile_cast_installed {
                                        "Installed · Wired USB & Wireless AirPlay/Cast"
                                    } else {
                                        "Not installed (~6.5 MB optional pack)"
                                    })
                                    .color(if self.mobile_cast_installed {
                                        Color32::from_rgb(34, 197, 132)
                                    } else {
                                        TEXT_SECONDARY
                                    })
                                    .size(11.5),
                                );
                                if let Some(prog) = &self.mobile_cast_progress {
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
                                if !self.mobile_cast_status.is_empty() {
                                    ui.label(
                                        RichText::new(&self.mobile_cast_status)
                                            .color(TEXT_MUTED)
                                            .size(11.0),
                                    );
                                }
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if self.mobile_cast_inflight {
                                        if ui.button("Cancel").clicked() {
                                            cancel_mobile_cast_dl = true;
                                        }
                                    } else if self.mobile_cast_installed {
                                        if ui
                                            .add_enabled(
                                                !self.is_live,
                                                egui::Button::new("Install USB Driver (1x)"),
                                            )
                                            .on_hover_text(
                                                "Run USB driver setup once (asks admin permission once so future launches do not prompt)",
                                            )
                                            .clicked()
                                        {
                                            run_usb_driver_once = true;
                                        }
                                        if ui
                                            .add_enabled(!self.is_live, egui::Button::new("Remove"))
                                            .clicked()
                                        {
                                            remove_mobile_cast_now = true;
                                        }
                                    } else if ui
                                        .add_enabled(
                                            !self.is_live
                                                && !self.engine_download_inflight
                                                && self.engine_standalone,
                                            egui::Button::new(
                                                RichText::new("Download (~6.5 MB)")
                                                    .color(Color32::WHITE)
                                                    .strong(),
                                            )
                                            .fill(OBS_BLUE_SELECTED),
                                        )
                                        .clicked()
                                    {
                                        install_mobile_cast_now = true;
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
                            SettingsTab::About => {
                                const NOTICE_TEXT: &str = include_str!("../../../../NOTICE");
                                const REPO_URL: &str =
                                    "https://github.com/hayzeedsukacuking/tiktok-studio-lite";
                                ui.label(
                                    RichText::new("TikTok LIVE Studio Lite")
                                        .strong()
                                        .color(TEXT_PRIMARY)
                                        .size(14.0),
                                );
                                ui.label(
                                    RichText::new(
                                        "License: GNU General Public License v3.0 (GPL-3.0-only)",
                                    )
                                    .color(TEXT_SECONDARY)
                                    .size(11.5),
                                );
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Repository:")
                                            .color(TEXT_SECONDARY)
                                            .size(11.5),
                                    );
                                    ui.hyperlink(REPO_URL);
                                });
                                ui.add_space(6.0);
                                egui::Frame::new()
                                    .fill(BG_STAGE)
                                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::same(10))
                                    .show(ui, |ui| {
                                        egui::ScrollArea::vertical()
                                            .id_salt("settings_about_notice_scroll")
                                            .max_height(280.0)
                                            .show(ui, |ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(NOTICE_TEXT)
                                                            .monospace()
                                                            .color(TEXT_SECONDARY)
                                                            .size(10.5),
                                                    )
                                                    .wrap(),
                                                );
                                            });
                                    });
                            }
                        }
                    });
                });
                ui.add_space(6.0);
                ui.separator();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let done_btn = egui::Button::new(
                        RichText::new("Done")
                            .color(Color32::WHITE)
                            .strong()
                            .size(12.0),
                    )
                    .fill(OBS_BLUE_SELECTED)
                    .stroke(Stroke::new(1.0_f32, OBS_BLUE_ACCENT))
                    .corner_radius(CornerRadius::same(4))
                    .min_size(Vec2::new(84.0, 28.0));
                    if ui.add(done_btn).clicked() {
                        clicked_done_settings = true;
                    }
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
        if cancel_mobile_cast_dl {
            self.mobile_cast_cancel.store(true, Ordering::SeqCst);
        }
        if install_mobile_cast_now {
            self.start_mobile_cast_download(ctx);
        }
        if run_usb_driver_once {
            self.mobile_cast_status = "Opening USB driver setup (1x)...".into();
            let root = self.project_root.clone();
            let tx = self.tx.clone();
            thread::spawn(move || {
                if let Err(err) = run_mobile_cast_usb_driver_once(&root) {
                    let _ = tx.send(WorkerMsg::Error(err));
                }
            });
        }
        if remove_mobile_cast_now {
            match uninstall_mobile_casting(&self.project_root) {
                Ok(()) => {
                    self.mobile_cast_installed = false;
                    self.mobile_cast_status = "Mobile Casting removed".into();
                }
                Err(e) => {
                    self.mobile_cast_status = e;
                }
            }
        }
        if changed_canvas {
            self.mark_scene_dirty();
        }
        if clicked_done_settings {
            self.save_profile();
            open = false;
        }
        if !open {
            self.capturing_hotkey = None;
        }
        self.show_settings_modal = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_source_layer_builder_validates_url_clamps_bounds_and_keeps_image_path_empty() {
        assert!(
            build_browser_source_layer(BrowserSourceInput {
                id: "b1".into(),
                name: "",
                raw_url: "javascript:alert(1)",
                width: 800,
                height: 600,
                fps: 30,
                muted: false,
                custom_css: "",
                canvas_w: 1920.0,
                canvas_h: 1080.0,
            })
            .is_none()
        );
        assert!(
            build_browser_source_layer(BrowserSourceInput {
                id: "b2".into(),
                name: "",
                raw_url: "file:///C:/Windows/win.ini",
                width: 800,
                height: 600,
                fps: 30,
                muted: false,
                custom_css: "",
                canvas_w: 1920.0,
                canvas_h: 1080.0,
            })
            .is_none()
        );

        let portrait = build_browser_source_layer(BrowserSourceInput {
            id: "browser_99".into(),
            name: "  ",
            raw_url: "  https://sociabuzz.com/pro/tribe/alert1  ",
            width: 5000,
            height: 5000,
            fps: 120,
            muted: true,
            custom_css: " body { margin: 0; } ",
            canvas_w: 1080.0,
            canvas_h: 1920.0,
        })
        .expect("https browser layer");
        assert_eq!(portrait.name, "Browser");
        assert_eq!(
            portrait.source_key,
            "https://sociabuzz.com/pro/tribe/alert1"
        );
        assert!(portrait.image_path.is_empty());
        assert_eq!(portrait.source_width, 1920.0);
        assert_eq!(portrait.source_height, 1920.0);
        assert_eq!(portrait.width, 1080.0);
        assert_eq!(portrait.height, 1920.0);
        assert_eq!(portrait.camera_fps, 30);
        assert_eq!(portrait.payload["muted"], Value::Bool(true));
        assert_eq!(portrait.payload["customCss"], "body { margin: 0; }");
        assert_eq!(portrait.payload["autoFitBounds"], Value::Bool(true));
    }

    #[test]
    fn alert_box_layer_builder_clamps_duration_and_centers_horizontally() {
        let layer = build_alert_box_layer(AlertBoxLayerInput {
            id: "alert_1".into(),
            name: " ",
            show_follow: true,
            show_gift: true,
            show_share: false,
            duration_sec: 99.0,
            light_card: true,
            canvas_w: 1920.0,
            canvas_h: 1080.0,
        });
        assert_eq!(layer.name, "Alert Box");
        assert_eq!(layer.kind, LayerKind::AlertBox);
        assert_eq!(layer.alert_duration_sec, 15.0);
        assert!(layer.alert_show_follow);
        assert!(layer.alert_show_gift);
        assert!(!layer.alert_show_share);
        assert!(layer.alert_light_card);
        assert!(!layer.alert_preview_always);
        assert_eq!(layer.x, ((1920.0 - layer.width) * 0.5).round());
    }
}
