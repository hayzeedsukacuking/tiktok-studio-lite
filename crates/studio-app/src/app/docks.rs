use super::*;

pub(crate) fn configure_studio_theme(ctx: &egui::Context) {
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
pub(super) fn show_studio_modal(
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

pub(super) fn modal_footer_sep(ui: &mut egui::Ui, width: f32) {
    ui.add_space(6.0);
    let y = ui.cursor().min.y;
    let x0 = ui.cursor().min.x;
    ui.painter().line_segment(
        [Pos2::new(x0, y), Pos2::new(x0 + width, y)],
        Stroke::new(1.0_f32, BORDER_SUBTLE),
    );
    ui.add_space(10.0);
}

pub(super) fn modal_primary_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
) -> egui::Response {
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

pub(super) fn modal_secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add_sized(
        [76.0, 28.0],
        egui::Button::new(RichText::new(label).color(TEXT_PRIMARY).size(12.0))
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0_f32, BORDER_CONTROL))
            .corner_radius(CornerRadius::same(5)),
    )
}

pub(super) struct LiveFeedCardPalette {
    ribbon_top: Color32,
    ribbon_bot: Color32,
    ribbon_tail: Color32,
    frame_outer: Color32,
    frame_corner_dark: Color32,
    #[allow(dead_code)]
    ornament: Color32,
    avatar_bg: Color32,
    avatar_fg: Color32,
    role_tag: Option<&'static str>,
}

pub(super) fn live_feed_card_palette(item: &crate::obs_model::LiveFeedItem) -> LiveFeedCardPalette {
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

pub(super) fn paint_faceted_gold_diamond(painter: &egui::Painter, center: Pos2, r: f32) {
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

pub(super) fn paint_faceted_gem_diamond(painter: &egui::Painter, center: Pos2, r: f32) {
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

pub(super) fn paint_faceted_gem_heart(painter: &egui::Painter, center: Pos2, r: f32) {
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

pub(super) fn paint_tactical_avatar_frame(
    painter: &egui::Painter,
    av_rect: Rect,
    _pin_top_y: f32,
    pal: &LiveFeedCardPalette,
    monogram: &str,
    avatar_tex: Option<&TextureHandle>,
) {
    // Snap avatar box to integer coordinates so borders & monogram glyphs never shimmer on scroll
    let av_rect = Rect::from_min_size(
        Pos2::new(av_rect.min.x.round(), av_rect.min.y.round()),
        Vec2::new(av_rect.width().round(), av_rect.height().round()),
    );

    // 4 clean L-shaped corner brackets framing the avatar square
    let b = av_rect.expand(3.0);
    let arm = 6.0_f32;
    let bs = Stroke::new(2.0_f32, pal.frame_outer);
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

    // Metallic gold outer bezel + real TikTok profile photo (or clean centered monogram fallback)
    let inner_clip = av_rect.shrink(2.0);
    painter.rect_filled(av_rect, CornerRadius::ZERO, pal.avatar_bg);
    if let Some(tex) = avatar_tex {
        painter.image(
            tex.id(),
            inner_clip,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        let av_painter = painter.with_clip_rect(inner_clip);
        av_painter.text(
            Pos2::new(av_rect.center().x.round(), av_rect.center().y.round()),
            egui::Align2::CENTER_CENTER,
            monogram,
            FontId::proportional(13.0),
            pal.avatar_fg,
        );
    }
    painter.rect_stroke(
        av_rect,
        CornerRadius::ZERO,
        Stroke::new(2.0_f32, Color32::from_rgb(206, 166, 56)),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        inner_clip,
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, Color32::from_rgb(12, 15, 22)),
        StrokeKind::Inside,
    );
}

pub(super) fn paint_live_feed_row(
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
    // Prefer first ASCII alphanumeric char so emoji/symbol usernames never render tofu glyphs
    let monogram = item
        .username
        .chars()
        .find(|c| c.is_ascii_alphanumeric())
        .or_else(|| item.username.chars().find(|c| c.is_alphanumeric()))
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "U".to_string());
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
    let inner_rect = body_rect.shrink(5.0);
    painter.rect_stroke(
        inner_rect,
        CornerRadius::ZERO,
        Stroke::new(1.0_f32, inner_gold),
        StrokeKind::Inside,
    );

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

pub(super) fn paint_status_pill(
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

pub(super) fn paint_count_pill(ui: &mut egui::Ui, count: usize) {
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

pub(super) fn paint_telemetry_pill(ui: &mut egui::Ui, text: &str, text_col: Color32) {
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

pub(super) fn compact_toggle_pill(ui: &mut egui::Ui, active: bool, label: &str) -> egui::Response {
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

pub(super) fn text_input_focused(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused())
        .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
}

pub(super) fn dock_button(ui: &mut egui::Ui, enabled: bool, label: &str) -> egui::Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(label).size(12.0)).min_size(Vec2::new(0.0, DOCK_BUTTON_H)),
    )
}

/// Draws a ring around the widget that holds keyboard focus (Tab navigation).
pub(super) fn paint_keyboard_focus_ring(ctx: &egui::Context) {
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

pub(super) fn layer_menu_items(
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
    pub(super) fn ui_bottom_status_bar(&mut self, ctx: &egui::Context) {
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

    pub(super) fn ui_obs_docks(&mut self, ctx: &egui::Context) {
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

    pub(super) fn ui_dock_scenes(&mut self, ui: &mut egui::Ui, inner_rect: Rect) {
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

    pub(super) fn ui_dock_sources(&mut self, ui: &mut egui::Ui, inner_rect: Rect) {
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
                AddSourceChoice::Layer(LayerKind::MobileCast) => {
                    if !self.mobile_cast_installed {
                        self.settings_tab = SettingsTab::Stream;
                        self.show_settings_modal = true;
                    } else {
                        self.add_source_kind = LayerKind::MobileCast;
                        self.add_source_idx = 0;
                        self.add_source_name =
                            format!("Mobile Cast {}", self.active_scene().layers.len() + 1);
                        self.show_add_source_modal = true;
                    }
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

    pub(super) fn ui_dock_audio_mixer(&mut self, ui: &mut egui::Ui, inner_rect: Rect) {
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

                    // Dedicated Audio Mixer strip for any Mobile Cast (iOS / Android) source in the active scene
                    let active_scene_idx = self
                        .profile
                        .active_scene_idx
                        .min(self.profile.scenes.len().saturating_sub(1));
                    let mut updated_mobile_audio: Option<(String, f32, bool, u8)> = None;
                    if let Some(scene) = self.profile.scenes.get_mut(active_scene_idx) {
                        for layer in &mut scene.layers {
                            if layer.kind != LayerKind::MobileCast {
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
                            let mut vol = layer
                                .payload
                                .get("volume")
                                .and_then(Value::as_f64)
                                .unwrap_or(1.0) as f32;
                            let mut muted = layer
                                .payload
                                .get("muted")
                                .and_then(Value::as_bool)
                                .unwrap_or(false);
                            let mut mon = layer
                                .payload
                                .get("monitorType")
                                .and_then(Value::as_u64)
                                .unwrap_or(3) as u8;
                            let mut changed = false;

                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&layer.name)
                                                .color(TEXT_PRIMARY)
                                                .size(11.5),
                                        )
                                        .truncate(),
                                    );
                                    let mon_lbl = match mon {
                                        1 => "Stream",
                                        2 => "PC Only",
                                        _ => "Stream+PC",
                                    };
                                    if ui
                                        .small_button(mon_lbl)
                                        .on_hover_text(
                                            "Click to switch Mobile Cast audio monitoring",
                                        )
                                        .clicked()
                                    {
                                        mon = match mon {
                                            3 => 1,
                                            1 => 2,
                                            _ => 3,
                                        };
                                        changed = true;
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(linear_gain_to_db_label(vol, muted))
                                                .size(11.0)
                                                .color(TEXT_SECONDARY),
                                        );
                                    });
                                });
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let mute_icon = if muted {
                                        ObsIcon::SpeakerMuted
                                    } else {
                                        ObsIcon::SpeakerOn
                                    };
                                    let mute_col = if muted { STATE_RED } else { TEXT_PRIMARY };
                                    if icon_button(
                                        ui,
                                        mute_icon,
                                        24.0,
                                        mute_col,
                                        BG_ROW_HOVER,
                                        if muted { "Unmute" } else { "Mute" },
                                    )
                                    .clicked()
                                    {
                                        muted = !muted;
                                        changed = true;
                                    }
                                    if obs_horizontal_fader(ui, &mut vol, muted, false) {
                                        changed = true;
                                    }
                                });
                            });

                            if changed {
                                if let Some(obj) = layer.payload.as_object_mut() {
                                    obj.insert("volume".into(), json!(vol));
                                    obj.insert("muted".into(), json!(muted));
                                    obj.insert("monitorType".into(), json!(mon));
                                }
                                updated_mobile_audio = Some((layer.id.clone(), vol, muted, mon));
                            }
                        }
                    }
                    if let Some((lid, vol, muted, mon)) = updated_mobile_audio {
                        if let Some(client) = self.bridge.clone() {
                            thread::spawn(move || {
                                let _ = client.call(
                                    "mediasdk.setVisualAudio",
                                    json!({
                                        "clientId": lid,
                                        "volume": vol,
                                        "muted": muted,
                                        "monitorType": mon,
                                    }),
                                    Duration::from_secs(4),
                                );
                            });
                        }
                        self.save_profile();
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

    pub(super) fn ui_dock_scene_transitions(&mut self, ui: &mut egui::Ui, inner_rect: Rect) {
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

    pub(super) fn ui_dock_controls(&mut self, ui: &mut egui::Ui, inner_rect: Rect) {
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

    pub(super) fn ui_live_feed_dock(&mut self, ctx: &egui::Context) {
        if !self.profile.show_live_feed {
            return;
        }

        if self.live_feed_popped_out {
            const POPOUT_TITLE: &str = "Live Feed - TikTok LIVE Studio Lite";
            let mut builder = egui::ViewportBuilder::default()
                .with_title(POPOUT_TITLE)
                .with_inner_size([360.0, 620.0])
                .with_min_inner_size([280.0, 320.0]);
            if self.live_feed_always_on_top {
                builder = builder.with_always_on_top();
            }
            let vp_id = egui::ViewportId::from_hash_of("tiktok_live_feed_popout_v1");
            ctx.show_viewport_immediate(vp_id, builder, |vp_ctx, _class| {
                if vp_ctx.input(|i| i.viewport().close_requested()) {
                    // Closing the detached window cleanly re-docks Live Feed into the main window
                    self.live_feed_popped_out = false;
                    self.live_feed_settings_open = false;
                    self.live_feed_applied_transparency = None;
                    self.live_feed_popout_icon_applied = false;
                    return;
                }
                if !self.live_feed_popout_icon_applied
                    && let Some(icons) = &self.win32_window_icons
                {
                    self.live_feed_popout_icon_applied = icons.apply_to_window_titled(POPOUT_TITLE);
                }
                let desired_trans = (
                    self.profile.live_feed_settings.popout_transparent,
                    self.profile
                        .live_feed_settings
                        .popout_opacity_pct
                        .clamp(25, 100),
                    self.profile.live_feed_settings.popout_clear_bg,
                );
                if self.live_feed_applied_transparency != Some(desired_trans)
                    && apply_window_transparency_titled(
                        POPOUT_TITLE,
                        desired_trans.0,
                        desired_trans.1,
                        desired_trans.2,
                    )
                {
                    self.live_feed_applied_transparency = Some(desired_trans);
                }
                let panel_bg = if desired_trans.0 && desired_trans.2 {
                    Color32::from_rgb(
                        POPOUT_COLORKEY_RGB[0],
                        POPOUT_COLORKEY_RGB[1],
                        POPOUT_COLORKEY_RGB[2],
                    )
                } else {
                    BG_DOCK
                };
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(panel_bg)
                            .inner_margin(Margin::symmetric(10, 8)),
                    )
                    .show(vp_ctx, |ui| {
                        self.ui_live_feed_body(vp_ctx, ui, true);
                    });
            });
            return;
        }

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
                self.ui_live_feed_body(ctx, ui, false);
            });
    }

    pub(super) fn ui_live_feed_body(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        is_popout: bool,
    ) {
        let mut send_now = false;
        let mut clear_now = false;
        let mut settings_changed = false;
        let mut toggle_popout = false;
        let mut toggle_pin = false;
        let mut gear_btn_rect = Rect::NOTHING;
        let mut avatars_to_fetch: Vec<(String, Vec<String>)> = Vec::new();
        {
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
                let (dot_rect, dot_resp) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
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

                    // Pop Out (detach to separate OS window) / Dock (re-attach to main window)
                    if is_popout {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Dock").color(TEXT_PRIMARY).size(10.5),
                                )
                                .fill(BG_SURFACE)
                                .stroke(Stroke::new(1.0_f32, BORDER_CONTROL))
                                .corner_radius(CornerRadius::same(4)),
                            )
                            .on_hover_text("Dock Live Feed back into main window")
                            .clicked()
                        {
                            toggle_popout = true;
                        }
                        let pin_btn = egui::Button::new(
                            RichText::new("Pin")
                                .color(if self.live_feed_always_on_top {
                                    Color32::WHITE
                                } else {
                                    TEXT_SECONDARY
                                })
                                .size(10.5),
                        )
                        .fill(if self.live_feed_always_on_top {
                            OBS_BLUE_SELECTED
                        } else {
                            BG_SURFACE
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if self.live_feed_always_on_top {
                                OBS_BLUE_ACCENT
                            } else {
                                BORDER_CONTROL
                            },
                        ))
                        .corner_radius(CornerRadius::same(4));
                        if ui
                            .add(pin_btn)
                            .on_hover_text("Keep Live Feed floating above other windows")
                            .clicked()
                        {
                            toggle_pin = true;
                        }
                        let glass_on = self.profile.live_feed_settings.popout_transparent;
                        let glass_btn = egui::Button::new(
                            RichText::new("Glass")
                                .color(if glass_on {
                                    Color32::WHITE
                                } else {
                                    TEXT_SECONDARY
                                })
                                .size(10.5),
                        )
                        .fill(if glass_on {
                            OBS_BLUE_SELECTED
                        } else {
                            BG_SURFACE
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if glass_on {
                                OBS_BLUE_ACCENT
                            } else {
                                BORDER_CONTROL
                            },
                        ))
                        .corner_radius(CornerRadius::same(4));
                        if ui
                            .add(glass_btn)
                            .on_hover_text("Make pop-out Live Feed window transparent")
                            .clicked()
                        {
                            self.profile.live_feed_settings.popout_transparent = !glass_on;
                            if self.profile.live_feed_settings.popout_transparent
                                && self.profile.live_feed_settings.popout_opacity_pct >= 100
                                && !self.profile.live_feed_settings.popout_clear_bg
                            {
                                self.profile.live_feed_settings.popout_opacity_pct = 75;
                            }
                            settings_changed = true;
                        }
                    } else if icon_button(
                        ui,
                        ObsIcon::Window,
                        24.0,
                        ICON_IDLE,
                        BG_SURFACE,
                        "Pop out Live Feed into a separate window",
                    )
                    .clicked()
                    {
                        toggle_popout = true;
                    }

                    // Diamonds counter
                    let dia_txt = format_compact_count(self.live_feed.total_diamonds);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let (dr, dresp) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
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
                        let (hr, hresp) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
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
                        let (er, eresp) = ui.allocate_exact_size(Vec2::splat(15.5), Sense::hover());
                        paint_icon(ui.painter(), er, ObsIcon::EyeOpen, ICON_IDLE);
                        ui.label(RichText::new(view_txt).color(TEXT_PRIMARY).size(11.5))
                            .on_hover_text("Viewers");
                        eresp.on_hover_text("Viewers");
                    });
                });
            });

            if is_popout && self.profile.live_feed_settings.popout_transparent {
                ui.add_space(4.0);
                egui::Frame::new()
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER_CONTROL))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(RichText::new("Opacity").color(TEXT_SECONDARY).size(10.5));
                            let mut pct = self
                                .profile
                                .live_feed_settings
                                .popout_opacity_pct
                                .clamp(25, 100);
                            if ui
                                .add(
                                    egui::Slider::new(&mut pct, 25..=100)
                                        .suffix("%")
                                        .show_value(true),
                                )
                                .changed()
                            {
                                self.profile.live_feed_settings.popout_opacity_pct = pct;
                                settings_changed = true;
                            }
                            if ui
                                .checkbox(
                                    &mut self.profile.live_feed_settings.popout_clear_bg,
                                    RichText::new("Clear BG").size(10.5),
                                )
                                .on_hover_text(
                                    "Hide empty background so only Live Feed cards float over windows",
                                )
                                .changed()
                            {
                                settings_changed = true;
                            }
                        });
                    });
            }

            ui.add_space(6.0);

            // Scrollable live feed body (reserves bottom 40px for Host chat input bar)
            let feed_h = (ui.available_height() - 40.0).max(90.0);
            let feed_settings = self.profile.live_feed_settings.clone();
            let clear_feed_bg =
                is_popout && feed_settings.popout_transparent && feed_settings.popout_clear_bg;
            let feed_fill = if clear_feed_bg {
                Color32::from_rgb(
                    POPOUT_COLORKEY_RGB[0],
                    POPOUT_COLORKEY_RGB[1],
                    POPOUT_COLORKEY_RGB[2],
                )
            } else {
                BG_STAGE
            };
            let feed_stroke = if clear_feed_bg {
                Stroke::NONE
            } else {
                Stroke::new(1.0_f32, BORDER_SUBTLE)
            };
            egui::Frame::new()
                .fill(feed_fill)
                .stroke(feed_stroke)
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
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && can_send {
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
        }

        // Floating Gear Settings Popover anchored directly beneath the Gear button
        if self.live_feed_settings_open && gear_btn_rect != Rect::NOTHING {
            let pop_w = 244.0_f32;
            let pop_pos = Pos2::new(
                (gear_btn_rect.max.x - pop_w).max(8.0),
                gear_btn_rect.max.y + 6.0,
            );
            let mut close_pop = false;
            let mut pick_sound_kind: Option<LiveFeedKind> = None;
            let mut test_sound_kind: Option<LiveFeedKind> = None;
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
                            settings_changed |= ui
                                .checkbox(
                                    &mut self.profile.live_feed_settings.sound_enabled,
                                    RichText::new("Alert Sounds (Follow / Gift / Share)")
                                        .size(11.0)
                                        .strong(),
                                )
                                .changed();
                            if self.profile.live_feed_settings.sound_enabled {
                                for (kind, label) in [
                                    (LiveFeedKind::Follow, "Follow"),
                                    (LiveFeedKind::Gift, "Gift"),
                                    (LiveFeedKind::Share, "Share"),
                                ] {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        let enabled_ref = match kind {
                                            LiveFeedKind::Follow => {
                                                &mut self.profile.live_feed_settings.sound_follow
                                            }
                                            LiveFeedKind::Gift => {
                                                &mut self.profile.live_feed_settings.sound_gift
                                            }
                                            _ => &mut self.profile.live_feed_settings.sound_share,
                                        };
                                        settings_changed |=
                                            ui.checkbox(enabled_ref, label).changed();
                                        let has_custom = !self
                                            .profile
                                            .live_feed_settings
                                            .custom_sound_for(kind)
                                            .is_empty();
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if has_custom && ui.small_button("Reset").clicked()
                                                {
                                                    match kind {
                                                        LiveFeedKind::Follow => {
                                                            self.profile
                                                                .live_feed_settings
                                                                .custom_sound_follow
                                                                .clear();
                                                        }
                                                        LiveFeedKind::Gift => {
                                                            self.profile
                                                                .live_feed_settings
                                                                .custom_sound_gift
                                                                .clear();
                                                        }
                                                        _ => {
                                                            self.profile
                                                                .live_feed_settings
                                                                .custom_sound_share
                                                                .clear();
                                                        }
                                                    }
                                                    settings_changed = true;
                                                }
                                                if ui
                                                    .small_button(if has_custom {
                                                        "Custom"
                                                    } else {
                                                        "Import"
                                                    })
                                                    .on_hover_text("Import custom .wav/.mp3 sound")
                                                    .clicked()
                                                {
                                                    pick_sound_kind = Some(kind);
                                                }
                                                if ui
                                                    .small_button("Test")
                                                    .on_hover_text("Preview alert sound")
                                                    .clicked()
                                                {
                                                    test_sound_kind = Some(kind);
                                                }
                                            },
                                        );
                                    });
                                }
                            }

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
            if let Some(kind) = test_sound_kind {
                play_live_alert_sound(kind, &self.project_root, &self.profile.live_feed_settings);
                self.trigger_test_alert(kind);
            }
            if let Some(kind) = pick_sound_kind {
                self.spawn_native_sound_picker(kind);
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
        if toggle_pin {
            self.live_feed_always_on_top = !self.live_feed_always_on_top;
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                if self.live_feed_always_on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                },
            ));
        }
        if toggle_popout {
            self.live_feed_popped_out = !self.live_feed_popped_out;
            self.live_feed_settings_open = false;
            self.live_feed_applied_transparency = None;
            self.live_feed_popout_icon_applied = false;
        }
    }
}
