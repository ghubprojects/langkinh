use crate::ai::AiRequest;
use crate::capture::{crop_to_png_bytes, CapturedScreen};
use crate::ui::icons::{draw_icon, icon_button, Icon};
use crate::ui::theme::{semibold, Palette};
use crate::ui::{LangKinhApp, WindowMode};
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragMode {
    NewRect(egui::Pos2),
    Move {
        anchor: egui::Pos2,
        orig: egui::Rect,
    },
    Resize {
        handle: Handle,
        orig: egui::Rect,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SnipPhase {
    Idle,
    Dragging,
    Adjusting,
}

pub struct SnipState {
    pub screen: CapturedScreen,
    pub texture: egui::TextureHandle,
    phase: SnipPhase,
    selection: Option<egui::Rect>,
    drag_mode: Option<DragMode>,
}

impl SnipState {
    pub fn new(ctx: &egui::Context, screen: CapturedScreen) -> Self {
        let img = egui::ColorImage::from_rgba_unmultiplied(
            [screen.width as usize, screen.height as usize],
            &screen.rgba,
        );
        let texture = ctx.load_texture("snip_screen", img, egui::TextureOptions::NEAREST);
        Self {
            screen,
            texture,
            phase: SnipPhase::Idle,
            selection: None,
            drag_mode: None,
        }
    }
}

pub fn show_snip_overlay(app: &mut LangKinhApp, ctx: &egui::Context) {
    let cancel_pressed =
        ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.pointer.secondary_clicked());
    if cancel_pressed {
        app.enter_hidden(ctx, true);
        return;
    }

    let palette = Palette::dark();
    let enter_pressed = ctx.input(|i| i.key_pressed(egui::Key::Enter));
    let mut action_submit: Option<Vec<u8>> = None;
    let mut action_cancel = false;

    let frame = egui::Frame::NONE.inner_margin(0i8).outer_margin(0i8);
    egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
        let canvas_rect = ui.max_rect();

        let state = match &mut app.mode {
            WindowMode::SnipOverlay(s) => s,
            _ => return,
        };

        ui.painter().image(
            state.texture.id(),
            canvas_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );

        let resp = ui.interact(
            canvas_rect,
            ui.id().with("snip_canvas"),
            egui::Sense::click_and_drag(),
        );

        let pointer_pos = ctx.input(|i| i.pointer.interact_pos());

        if resp.drag_started_by(egui::PointerButton::Primary) {
            if let Some(pos) = pointer_pos {
                let mode = if state.phase == SnipPhase::Adjusting {
                    if let Some(sel) = state.selection {
                        if let Some(h) = hit_handle(sel, pos) {
                            DragMode::Resize {
                                handle: h,
                                orig: sel,
                            }
                        } else if sel.contains(pos) {
                            DragMode::Move {
                                anchor: pos,
                                orig: sel,
                            }
                        } else {
                            DragMode::NewRect(pos)
                        }
                    } else {
                        DragMode::NewRect(pos)
                    }
                } else {
                    DragMode::NewRect(pos)
                };
                state.drag_mode = Some(mode);
                state.phase = SnipPhase::Dragging;
            }
        }

        if resp.dragged_by(egui::PointerButton::Primary) {
            if let (Some(pos), Some(mode)) = (pointer_pos, state.drag_mode) {
                let updated = match mode {
                    DragMode::NewRect(start) => egui::Rect::from_two_pos(start, pos),
                    DragMode::Move { anchor, orig } => {
                        let delta = pos - anchor;
                        clamp_rect_move(orig.translate(delta), canvas_rect)
                    }
                    DragMode::Resize { handle, orig } => {
                        resize_rect(orig, handle, pos, canvas_rect)
                    }
                };
                state.selection = Some(updated.intersect(canvas_rect));
            }
        }

        if resp.drag_stopped_by(egui::PointerButton::Primary) {
            state.drag_mode = None;
            if let Some(sel) = state.selection {
                let (pw, ph) = rect_physical_size(sel, canvas_rect, &state.screen);
                if pw >= 16 && ph >= 16 {
                    state.phase = SnipPhase::Adjusting;
                } else {
                    state.selection = None;
                    state.phase = SnipPhase::Idle;
                }
            } else {
                state.phase = SnipPhase::Idle;
            }
        }

        let scrim = egui::Color32::from_rgba_unmultiplied(10, 12, 16, 150);
        let accent = palette.accent;
        let painter = ui.painter();

        if let Some(sel) = state.selection {
            let top =
                egui::Rect::from_min_max(canvas_rect.min, egui::pos2(canvas_rect.max.x, sel.min.y));
            let bottom =
                egui::Rect::from_min_max(egui::pos2(canvas_rect.min.x, sel.max.y), canvas_rect.max);
            let left = egui::Rect::from_min_max(
                egui::pos2(canvas_rect.min.x, sel.min.y),
                egui::pos2(sel.min.x, sel.max.y),
            );
            let right = egui::Rect::from_min_max(
                egui::pos2(sel.max.x, sel.min.y),
                egui::pos2(canvas_rect.max.x, sel.max.y),
            );
            for strip in [top, bottom, left, right] {
                if strip.width() > 0.0 && strip.height() > 0.0 {
                    painter.rect_filled(strip, 0.0, scrim);
                }
            }

            painter.rect_stroke(
                sel,
                0.0,
                egui::Stroke::new(1.5_f32, accent),
                egui::StrokeKind::Outside,
            );

            // Nhãn kích thước sắc nét
            let (pw, ph) = rect_physical_size(sel, canvas_rect, &state.screen);
            let size_text = format!("{} x {}", pw, ph);
            let badge_pos = egui::pos2(
                sel.min.x.max(canvas_rect.min.x + 6.0),
                if sel.min.y > canvas_rect.min.y + 28.0 {
                    sel.min.y - 24.0
                } else {
                    sel.min.y + 6.0
                },
            );
            let badge_rect = egui::Rect::from_min_size(badge_pos, egui::vec2(76.0, 20.0));
            painter.rect_filled(
                badge_rect,
                4.0,
                egui::Color32::from_rgba_unmultiplied(18, 20, 24, 230),
            );
            painter.text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                size_text,
                semibold(11.0),
                egui::Color32::WHITE,
            );

            if state.phase == SnipPhase::Adjusting {
                for (_, pt) in handle_points(sel) {
                    let hr = egui::Rect::from_center_size(pt, egui::vec2(6.0, 6.0));
                    painter.rect_filled(hr, 0.0, egui::Color32::WHITE);
                    painter.rect_stroke(
                        hr,
                        0.0,
                        egui::Stroke::new(1.0_f32, accent),
                        egui::StrokeKind::Outside,
                    );
                }

                // Thanh công cụ nổi nhỏ gọn dùng icon
                let toolbar_w = 136.0;
                let toolbar_h = 34.0;
                let tx = sel
                    .max
                    .x
                    .min(canvas_rect.max.x - 8.0)
                    .max(canvas_rect.min.x + toolbar_w + 8.0)
                    - toolbar_w;
                let ty = if sel.max.y + toolbar_h + 10.0 <= canvas_rect.max.y {
                    sel.max.y + 8.0
                } else {
                    (sel.min.y - toolbar_h - 8.0).max(canvas_rect.min.y + 8.0)
                };

                let mut submit_clicked = enter_pressed;
                let mut reset_clicked = false;

                egui::Area::new(ui.id().with("snip_toolbar"))
                    .fixed_pos(egui::pos2(tx, ty))
                    .order(egui::Order::Foreground)
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(palette.canvas)
                            .stroke(egui::Stroke::new(1.0_f32, palette.outer_border))
                            .corner_radius(egui::CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(6, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if snip_send_button(ui, &palette).clicked() {
                                        submit_clicked = true;
                                    }
                                    if icon_button(ui, Icon::Reset, false, "Chọn lại", &palette)
                                        .clicked()
                                    {
                                        reset_clicked = true;
                                    }
                                    if icon_button(ui, Icon::Close, false, "Hủy (Esc)", &palette)
                                        .clicked()
                                    {
                                        action_cancel = true;
                                    }
                                });
                            });
                    });

                if reset_clicked {
                    state.selection = None;
                    state.phase = SnipPhase::Idle;
                } else if submit_clicked {
                    if let Some(png) = crop_selection(sel, canvas_rect, &state.screen) {
                        action_submit = Some(png);
                    }
                }
            }
        } else {
            painter.rect_filled(canvas_rect, 0.0, scrim);

            let hint_rect = egui::Rect::from_center_size(
                egui::pos2(canvas_rect.center().x, canvas_rect.min.y + 30.0),
                egui::vec2(336.0, 28.0),
            );
            painter.rect_filled(
                hint_rect,
                4.0,
                egui::Color32::from_rgba_unmultiplied(20, 21, 24, 232),
            );
            painter.rect_stroke(
                hint_rect,
                4.0,
                egui::Stroke::new(1.0_f32, palette.outer_border),
                egui::StrokeKind::Inside,
            );
            painter.text(
                hint_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Kéo chọn vùng  |  Esc hoặc chuột phải để hủy",
                semibold(12.0),
                egui::Color32::WHITE,
            );
        }
    });

    if action_cancel {
        app.enter_hidden(ctx, true);
    } else if let Some(png_bytes) = action_submit {
        app.start_ai_request(ctx, AiRequest::Image { png_bytes });
    }
}

fn snip_send_button(ui: &mut egui::Ui, p: &Palette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(62.0, 26.0), egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let hover_fill = egui::Color32::from_rgb(
            p.accent.r().saturating_add(16),
            p.accent.g().saturating_add(16),
            p.accent.b().saturating_add(16),
        );
        let fill = if resp.hovered() { hover_fill } else { p.accent };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(4), fill);
        ui.painter().text(
            egui::pos2(rect.left() + 10.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "Gửi",
            semibold(11.5),
            egui::Color32::WHITE,
        );
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 13.0, rect.center().y),
            egui::vec2(12.0, 12.0),
        );
        draw_icon(ui.painter(), icon_rect, Icon::Send, egui::Color32::WHITE);
    }
    resp.on_hover_text("Gửi ảnh (Enter)")
}

fn rect_physical_size(sel: egui::Rect, canvas: egui::Rect, screen: &CapturedScreen) -> (u32, u32) {
    let cw = canvas.width().max(1.0);
    let ch = canvas.height().max(1.0);
    let w = ((sel.width() / cw) * screen.width as f32).round().max(0.0) as u32;
    let h = ((sel.height() / ch) * screen.height as f32)
        .round()
        .max(0.0) as u32;
    (w, h)
}

fn crop_selection(sel: egui::Rect, canvas: egui::Rect, screen: &CapturedScreen) -> Option<Vec<u8>> {
    let cw = canvas.width().max(1.0);
    let ch = canvas.height().max(1.0);
    let x0 = (((sel.min.x - canvas.min.x) / cw) * screen.width as f32).round() as i32;
    let y0 = (((sel.min.y - canvas.min.y) / ch) * screen.height as f32).round() as i32;
    let x1 = (((sel.max.x - canvas.min.x) / cw) * screen.width as f32).round() as i32;
    let y1 = (((sel.max.y - canvas.min.y) / ch) * screen.height as f32).round() as i32;

    crop_to_png_bytes(&screen.rgba, screen.width, screen.height, x0, y0, x1, y1).ok()
}

fn handle_points(r: egui::Rect) -> [(Handle, egui::Pos2); 8] {
    [
        (Handle::TopLeft, r.left_top()),
        (Handle::Top, egui::pos2(r.center().x, r.top())),
        (Handle::TopRight, r.right_top()),
        (Handle::Right, egui::pos2(r.right(), r.center().y)),
        (Handle::BottomRight, r.right_bottom()),
        (Handle::Bottom, egui::pos2(r.center().x, r.bottom())),
        (Handle::BottomLeft, r.left_bottom()),
        (Handle::Left, egui::pos2(r.left(), r.center().y)),
    ]
}

fn hit_handle(r: egui::Rect, pos: egui::Pos2) -> Option<Handle> {
    for (h, pt) in handle_points(r) {
        if pt.distance(pos) <= 9.0 {
            return Some(h);
        }
    }
    None
}

fn clamp_rect_move(mut r: egui::Rect, bounds: egui::Rect) -> egui::Rect {
    if r.min.x < bounds.min.x {
        r = r.translate(egui::vec2(bounds.min.x - r.min.x, 0.0));
    }
    if r.max.x > bounds.max.x {
        r = r.translate(egui::vec2(bounds.max.x - r.max.x, 0.0));
    }
    if r.min.y < bounds.min.y {
        r = r.translate(egui::vec2(0.0, bounds.min.y - r.min.y));
    }
    if r.max.y > bounds.max.y {
        r = r.translate(egui::vec2(0.0, bounds.max.y - r.max.y));
    }
    r
}

fn resize_rect(
    orig: egui::Rect,
    handle: Handle,
    pos: egui::Pos2,
    bounds: egui::Rect,
) -> egui::Rect {
    let mut left = orig.min.x;
    let mut top = orig.min.y;
    let mut right = orig.max.x;
    let mut bottom = orig.max.y;

    let px = pos.x.clamp(bounds.min.x, bounds.max.x);
    let py = pos.y.clamp(bounds.min.y, bounds.max.y);

    match handle {
        Handle::TopLeft => {
            left = px;
            top = py;
        }
        Handle::Top => top = py,
        Handle::TopRight => {
            right = px;
            top = py;
        }
        Handle::Right => right = px,
        Handle::BottomRight => {
            right = px;
            bottom = py;
        }
        Handle::Bottom => bottom = py,
        Handle::BottomLeft => {
            left = px;
            bottom = py;
        }
        Handle::Left => left = px,
    }

    egui::Rect::from_two_pos(egui::pos2(left, top), egui::pos2(right, bottom))
}
