use crate::ai::{AiRequest, PolishResponse};
use crate::ui::icons::{draw_icon, icon_button, Icon};
use crate::ui::theme::{
    draw_prism_mark, ghost_button, hairline, keycap, primary_button, semibold, tag_label, Palette,
};
use crate::ui::{LangKinhApp, WindowMode};
use crate::win32::write_clipboard_text;
use eframe::egui;
use std::time::Instant;

pub enum PopupState {
    QuickInput {
        text: String,
        clipboard_preview: Option<String>,
        focus_requested: bool,
    },
    Loading {
        stage: String,
    },
    Result {
        data: PolishResponse,
        editing_source: bool,
        edit_buffer: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, PartialEq, Eq)]
enum PopupAction {
    None,
    Hide,
    OpenSettings,
    StartWindowDrag,
    SubmitText(String),
    RetryLast,
    CopyText(String),
}

pub fn show_popup(app: &mut LangKinhApp, ctx: &egui::Context) {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.enter_hidden(ctx, true);
        return;
    }

    let mock_mode = app.config.mock_mode;
    let has_last_request = app.last_request.is_some();
    let copy_toast = app.copy_toast.as_ref().map(|(m, _)| m.clone());
    let mut popup_pinned = app.popup_pinned;

    let action = match &mut app.mode {
        WindowMode::Popup(state) => render_popup_contents(
            ctx,
            state,
            mock_mode,
            has_last_request,
            copy_toast.as_deref(),
            &mut popup_pinned,
        ),
        _ => PopupAction::None,
    };
    app.popup_pinned = popup_pinned;

    match action {
        PopupAction::None => {}
        PopupAction::Hide => app.enter_hidden(ctx, true),
        PopupAction::OpenSettings => app.enter_settings(ctx),
        PopupAction::StartWindowDrag => {
            if let (Some((cx, cy)), Some((wx, wy))) = (
                crate::win32::get_cursor_pos(),
                crate::win32::get_window_pos(app.hwnd),
            ) {
                app.popup_drag_offset = Some((wx - cx, wy - cy));
                ctx.request_repaint();
            }
        }
        PopupAction::SubmitText(text) => app.start_ai_request(ctx, AiRequest::Text(text)),
        PopupAction::RetryLast => {
            if let Some(req) = app.last_request.clone() {
                app.start_ai_request(ctx, req);
            }
        }
        PopupAction::CopyText(text) => {
            if let Err(e) = write_clipboard_text(&text) {
                app.copy_toast = Some((format!("Lỗi: {}", e), Instant::now()));
            } else if !app.popup_pinned {
                app.enter_hidden(ctx, true);
            } else {
                app.copy_toast = Some(("Đã chép".to_string(), Instant::now()));
            }
        }
    }
}

fn render_popup_contents(
    ctx: &egui::Context,
    state: &mut PopupState,
    mock_mode: bool,
    has_last_request: bool,
    copy_toast: Option<&str>,
    popup_pinned: &mut bool,
) -> PopupAction {
    let p = Palette::from_ctx(ctx);
    let mut action = PopupAction::None;

    // Phẳng sát mép cửa sổ (không bo góc bên trong OpenGL để tránh lộ góc đen; DWM lo phần bo native)
    let outer_frame = egui::Frame::new()
        .fill(p.canvas)
        .stroke(egui::Stroke::new(1.0_f32, p.outer_border))
        .corner_radius(egui::CornerRadius::ZERO)
        .inner_margin(egui::Margin::ZERO);

    egui::CentralPanel::default()
        .frame(outer_frame)
        .show(ctx, |ui| {
            // Header mảnh 36px, chỉ vùng bên trái/giữa kéo được để không nuốt click các nút icon bên phải
            let mut drag_right_limit = ui.max_rect().right();
            let header_resp = egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        draw_prism_mark(ui, &p);
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new("Lăng Kính")
                                .font(semibold(13.0))
                                .color(p.text),
                        );
                        if mock_mode {
                            tag_label(ui, "MOCK", egui::Color32::from_rgb(217, 145, 30));
                        }
                        if let Some(msg) = copy_toast {
                            let (irec, _) = ui
                                .allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                            draw_icon(ui.painter(), irec, Icon::Check, p.success);
                            ui.label(
                                egui::RichText::new(msg)
                                    .font(semibold(11.0))
                                    .color(p.success),
                            );
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, Icon::Close, false, "Đóng (Esc)", &p).clicked() {
                                action = PopupAction::Hide;
                            }
                            if icon_button(ui, Icon::Sliders, false, "Cài đặt", &p).clicked() {
                                action = PopupAction::OpenSettings;
                            }
                            let (pin_icon, pin_tip) = if *popup_pinned {
                                (Icon::PinFilled, "Bỏ ghim")
                            } else {
                                (Icon::Pin, "Ghim cửa sổ")
                            };
                            let pin_resp = icon_button(ui, pin_icon, *popup_pinned, pin_tip, &p);
                            drag_right_limit = pin_resp.rect.left() - 6.0;
                            if pin_resp.clicked() {
                                *popup_pinned = !*popup_pinned;
                            }
                        });
                    });
                })
                .response;

            let mut drag_rect = header_resp.rect;
            drag_rect.max.x = drag_right_limit.clamp(drag_rect.min.x, drag_rect.max.x);
            if drag_rect.width() > 8.0 {
                let drag_resp = ui
                    .interact(
                        drag_rect,
                        ui.id().with("popup_drag_bar"),
                        egui::Sense::drag(),
                    )
                    .on_hover_cursor(egui::CursorIcon::Grab);
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    action = PopupAction::StartWindowDrag;
                }
            }

            hairline(ui, &p);

            let can_shortcut_copy = !ctx.wants_keyboard_input();

            match state {
                PopupState::QuickInput {
                    text,
                    clipboard_preview,
                    focus_requested,
                } => {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            let input_h = (ui.available_height() - 68.0).max(64.0);
                            let box_id = ui.id().with("quick_input_box");
                            let has_focus =
                                ui.data(|d| d.get_temp::<bool>(box_id)).unwrap_or(false);
                            let border_color = if has_focus {
                                p.accent
                            } else {
                                p.control_border
                            };

                            let mut editor_focused = false;
                            egui::Frame::new()
                                .fill(p.recessed)
                                .stroke(egui::Stroke::new(1.0_f32, border_color))
                                .corner_radius(egui::CornerRadius::same(4))
                                .inner_margin(egui::Margin::same(10))
                                .show(ui, |ui| {
                                    egui::ScrollArea::vertical()
                                        .max_height(input_h)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            let editor_w = ui.available_width().max(80.0);
                                            let editor = ui.add_sized(
                                                [editor_w, input_h],
                                                egui::TextEdit::multiline(text)
                                                    .frame(false)
                                                    .hint_text(
                                                        "Nhập hoặc dán tiếng Anh / tiếng Việt...",
                                                    )
                                                    .desired_width(editor_w),
                                            );
                                            if *focus_requested {
                                                editor.request_focus();
                                                *focus_requested = false;
                                            }
                                            editor_focused = editor.has_focus();
                                        });
                                });
                            // Phải gọi ngoài ui.data_mut để không deadlock RwLock của egui::Memory
                            ui.data_mut(|d| d.insert_temp(box_id, editor_focused));

                            let ctrl_enter =
                                ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter));
                            if ctrl_enter && !text.trim().is_empty() {
                                action = PopupAction::SubmitText(text.clone());
                            }

                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if let Some(clip) = clipboard_preview {
                                    if icon_button(
                                        ui,
                                        Icon::Clipboard,
                                        false,
                                        "Dán từ clipboard",
                                        &p,
                                    )
                                    .clicked()
                                    {
                                        *text = clip.clone();
                                    }
                                }

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let can_send = !text.trim().is_empty();
                                        if send_primary_button(ui, "Phân tích", can_send, &p)
                                            .clicked()
                                        {
                                            action = PopupAction::SubmitText(text.clone());
                                        }
                                        ui.add_space(4.0);
                                        ui.label(
                                            egui::RichText::new("Ctrl+Enter")
                                                .size(11.0)
                                                .color(p.muted),
                                        );
                                    },
                                );
                            });
                        });
                }
                PopupState::Loading { stage } => {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(14, 16))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().size(16.0).color(p.accent));
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(stage.as_str())
                                        .font(semibold(13.0))
                                        .color(p.text),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if icon_button(ui, Icon::Close, false, "Hủy (Esc)", &p)
                                            .clicked()
                                        {
                                            action = PopupAction::Hide;
                                        }
                                    },
                                );
                            });
                        });
                }
                PopupState::Result {
                    data,
                    editing_source,
                    edit_buffer,
                } => {
                    if can_shortcut_copy {
                        if ctx.input(|i| i.key_pressed(egui::Key::Num1)) {
                            action = PopupAction::CopyText(data.natural.clone());
                        } else if ctx.input(|i| i.key_pressed(egui::Key::Num2)) {
                            action = PopupAction::CopyText(data.concise.clone());
                        } else if ctx.input(|i| i.key_pressed(egui::Key::Num3)) {
                            action = PopupAction::CopyText(data.polite.clone());
                        }
                    }

                    let footer_h = 34.0;
                    let scroll_h = (ui.available_height() - footer_h).max(120.0);

                    egui::ScrollArea::vertical()
                        .max_height(scroll_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            // Dải câu gốc phẳng
                            egui::Frame::new()
                                .fill(p.recessed)
                                .inner_margin(egui::Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("Câu gốc")
                                                .font(semibold(10.5))
                                                .color(p.muted),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if icon_button(
                                                    ui,
                                                    Icon::Refresh,
                                                    false,
                                                    "Thử lại",
                                                    &p,
                                                )
                                                .clicked()
                                                {
                                                    action = PopupAction::RetryLast;
                                                }
                                                if icon_button(
                                                    ui,
                                                    Icon::Edit,
                                                    *editing_source,
                                                    "Sửa câu gốc",
                                                    &p,
                                                )
                                                .clicked()
                                                {
                                                    *editing_source = !*editing_source;
                                                    if *editing_source {
                                                        *edit_buffer = data.detected_text.clone();
                                                    }
                                                }
                                            },
                                        );
                                    });

                                    if *editing_source {
                                        ui.add_space(4.0);
                                        let mut ed_focused = false;
                                        egui::ScrollArea::vertical()
                                            .id_salt("edit_source_scroll")
                                            .max_height(64.0)
                                            .auto_shrink([false, false])
                                            .show(ui, |ui| {
                                                let edit_w = ui.available_width().max(80.0);
                                                let ed = ui.add_sized(
                                                    [edit_w, 58.0],
                                                    egui::TextEdit::multiline(edit_buffer)
                                                        .desired_width(edit_w),
                                                );
                                                ed_focused = ed.has_focus();
                                            });
                                        if ed_focused
                                            && ctx.input(|i| {
                                                i.modifiers.ctrl && i.key_pressed(egui::Key::Enter)
                                            })
                                            && !edit_buffer.trim().is_empty()
                                        {
                                            action = PopupAction::SubmitText(edit_buffer.clone());
                                        }
                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if send_primary_button(
                                                        ui,
                                                        "Gửi lại",
                                                        !edit_buffer.trim().is_empty(),
                                                        &p,
                                                    )
                                                    .clicked()
                                                    {
                                                        action = PopupAction::SubmitText(
                                                            edit_buffer.clone(),
                                                        );
                                                    }
                                                },
                                            );
                                        });
                                    } else {
                                        ui.label(
                                            egui::RichText::new(&data.detected_text)
                                                .size(12.0)
                                                .color(p.secondary),
                                        );
                                    }
                                });

                            hairline(ui, &p);

                            // 3 hàng gợi ý phẳng tràn viền
                            if let Some(copied) =
                                suggestion_row(ui, &p, "1", "Tự nhiên", &data.natural)
                            {
                                action = PopupAction::CopyText(copied);
                            }
                            hairline(ui, &p);

                            if let Some(copied) =
                                suggestion_row(ui, &p, "2", "Ngắn gọn", &data.concise)
                            {
                                action = PopupAction::CopyText(copied);
                            }
                            hairline(ui, &p);

                            if let Some(copied) =
                                suggestion_row(ui, &p, "3", "Lịch sự", &data.polite)
                            {
                                action = PopupAction::CopyText(copied);
                            }

                            if !data.explanation_vi.is_empty() {
                                hairline(ui, &p);
                                egui::Frame::new()
                                    .fill(p.recessed)
                                    .inner_margin(egui::Margin::symmetric(12, 9))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            egui::RichText::new("Giải thích")
                                                .font(semibold(11.0))
                                                .color(p.muted),
                                        );
                                        ui.add_space(3.0);
                                        for item in &data.explanation_vi {
                                            ui.label(
                                                egui::RichText::new(format!("- {}", item))
                                                    .size(12.0)
                                                    .color(p.secondary),
                                            );
                                        }
                                    });
                            }
                        });

                    hairline(ui, &p);
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(12, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("1-3 hoặc click để sao chép")
                                        .size(11.0)
                                        .color(p.muted),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new("Esc đóng")
                                                .size(11.0)
                                                .color(p.muted),
                                        );
                                    },
                                );
                            });
                        });
                }
                PopupState::Error { message } => {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                let (irec, _) = ui.allocate_exact_size(
                                    egui::vec2(16.0, 16.0),
                                    egui::Sense::hover(),
                                );
                                draw_icon(ui.painter(), irec, Icon::Alert, p.danger);
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new("Không thể xử lý yêu cầu")
                                            .font(semibold(13.0))
                                            .color(p.danger),
                                    );
                                    ui.add_space(2.0);
                                    egui::ScrollArea::vertical()
                                        .id_salt("error_msg_scroll")
                                        .max_height(72.0)
                                        .auto_shrink([false, true])
                                        .show(ui, |ui| {
                                            ui.label(
                                                egui::RichText::new(message.as_str())
                                                    .size(12.0)
                                                    .color(p.secondary),
                                            );
                                        });
                                });
                            });
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if primary_button(ui, "Mở Cài đặt", true, &p).clicked()
                                        {
                                            action = PopupAction::OpenSettings;
                                        }
                                        if has_last_request
                                            && ghost_button(ui, "Thử lại", false, &p).clicked()
                                        {
                                            action = PopupAction::RetryLast;
                                        }
                                    },
                                );
                            });
                        });
                }
            }
        });

    action
}

fn suggestion_row(
    ui: &mut egui::Ui,
    p: &Palette,
    shortcut: &str,
    title: &str,
    content: &str,
) -> Option<String> {
    let row_id = ui.id().with(("row", shortcut));
    let was_hovered = ui.data(|d| d.get_temp::<bool>(row_id)).unwrap_or(false);
    let bg = if was_hovered {
        p.surface_hover
    } else {
        p.canvas
    };

    let frame_resp = egui::Frame::new()
        .fill(bg)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(title)
                        .font(semibold(11.0))
                        .color(if was_hovered { p.accent } else { p.muted }),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    keycap(ui, shortcut, p);
                    if was_hovered {
                        let (irec, _) =
                            ui.allocate_exact_size(egui::vec2(13.0, 13.0), egui::Sense::hover());
                        draw_icon(ui.painter(), irec, Icon::Copy, p.muted);
                    }
                });
            });
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(egui::RichText::new(content).size(13.5).color(p.text))
                    .wrap()
                    .selectable(false),
            );
        });

    if was_hovered {
        let r = frame_resp.response.rect;
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(r.left(), r.top()),
                egui::pos2(r.left() + 2.5, r.bottom()),
            ),
            0.0,
            p.accent,
        );
    }

    let click_resp = ui
        .interact(frame_resp.response.rect, row_id, egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let now_hovered = click_resp.hovered();
    if now_hovered != was_hovered {
        ui.data_mut(|d| d.insert_temp(row_id, now_hovered));
    }

    if click_resp.clicked() {
        Some(content.to_string())
    } else {
        None
    }
}

fn send_primary_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    p: &Palette,
) -> egui::Response {
    let fill = if enabled { p.accent } else { p.control_bg };
    let fg = if enabled {
        egui::Color32::WHITE
    } else {
        p.muted
    };

    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(92.0, 26.0), sense);
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };

    if ui.is_rect_visible(rect) {
        let hover_fill = egui::Color32::from_rgb(
            p.accent.r().saturating_add(16),
            p.accent.g().saturating_add(16),
            p.accent.b().saturating_add(16),
        );
        let actual_fill = if enabled && resp.hovered() {
            hover_fill
        } else {
            fill
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(4), actual_fill);

        let text_pos = egui::pos2(rect.left() + 10.0, rect.center().y);
        ui.painter().text(
            text_pos,
            egui::Align2::LEFT_CENTER,
            label,
            semibold(11.5),
            fg,
        );

        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 14.0, rect.center().y),
            egui::vec2(12.0, 12.0),
        );
        draw_icon(ui.painter(), icon_rect, Icon::Send, fg);
    }

    if enabled {
        resp
    } else {
        resp.on_disabled_hover_text("Hãy nhập nội dung trước")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::apply_modern_style;

    fn sample_response() -> PolishResponse {
        PolishResponse {
            detected_text: "I very like this feature.".to_string(),
            natural: "I really like this feature.".to_string(),
            concise: "Love this feature.".to_string(),
            polite: "I truly appreciate this feature.".to_string(),
            explanation_vi: vec!["Thay 'very like' bằng 'really like'.".to_string()],
        }
    }

    #[test]
    fn production_render_popup_contents_never_deadlocks_across_all_states() {
        let ctx = egui::Context::default();
        crate::ui::setup_fonts(&ctx);

        for dark in [false, true] {
            apply_modern_style(&ctx, dark);

            let mut states: Vec<(PopupState, (f32, f32))> = vec![
                (
                    PopupState::QuickInput {
                        text: "Dòng 1\nDòng 2\nDòng 3".to_string(),
                        clipboard_preview: Some("Clipboard text".to_string()),
                        focus_requested: true,
                    },
                    (420.0, 252.0),
                ),
                (
                    PopupState::Loading {
                        stage: "Đang phân tích...".to_string(),
                    },
                    (320.0, 110.0),
                ),
                (
                    PopupState::Result {
                        data: sample_response(),
                        editing_source: false,
                        edit_buffer: String::new(),
                    },
                    (440.0, 475.0),
                ),
                (
                    PopupState::Result {
                        data: sample_response(),
                        editing_source: true,
                        edit_buffer: "Edit me".to_string(),
                    },
                    (440.0, 475.0),
                ),
                (
                    PopupState::Error {
                        message: "Lỗi kết nối mẫu".to_string(),
                    },
                    (410.0, 184.0),
                ),
            ];

            for (state, (w, h)) in &mut states {
                for (rw, rh) in [(2.0_f32, 2.0_f32), (*w, *h)] {
                    let raw = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(rw, rh),
                        )),
                        ..Default::default()
                    };
                    let mut pinned = dark;
                    let out = ctx.run(raw, |ctx| {
                        let _ = render_popup_contents(
                            ctx,
                            state,
                            true,
                            true,
                            Some("Đã chép"),
                            &mut pinned,
                        );
                    });
                    let _ = ctx.tessellate(out.shapes, out.pixels_per_point);
                }
            }
        }
    }

    fn run_popup_frame(
        ctx: &egui::Context,
        state: &mut PopupState,
        pinned: &mut bool,
        events: Vec<egui::Event>,
    ) -> PopupAction {
        let mut action = PopupAction::None;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(420.0, 252.0),
            )),
            events,
            ..Default::default()
        };
        let out = ctx.run(raw, |ctx| {
            action = render_popup_contents(ctx, state, true, true, None, pinned);
        });
        let _ = ctx.tessellate(out.shapes, out.pixels_per_point);
        action
    }

    fn click_at(
        ctx: &egui::Context,
        state: &mut PopupState,
        pinned: &mut bool,
        pos: egui::Pos2,
    ) -> PopupAction {
        let _ = run_popup_frame(
            ctx,
            state,
            pinned,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        run_popup_frame(
            ctx,
            state,
            pinned,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        )
    }

    #[test]
    fn header_icon_buttons_are_clickable_and_drag_zone_triggers_drag() {
        let ctx = egui::Context::default();
        crate::ui::setup_fonts(&ctx);
        apply_modern_style(&ctx, false);

        let mut state = PopupState::QuickInput {
            text: String::new(),
            clipboard_preview: Some("Clipboard".to_string()),
            focus_requested: false,
        };
        let mut pinned = false;

        // Warmup frame để đăng ký widget rects
        let _ = run_popup_frame(&ctx, &mut state, &mut pinned, vec![]);

        // Close (394, 19), Sliders (362, 19), Pin (330, 19)
        assert_eq!(
            click_at(&ctx, &mut state, &mut pinned, egui::pos2(394.0, 19.0)),
            PopupAction::Hide
        );
        assert_eq!(
            click_at(&ctx, &mut state, &mut pinned, egui::pos2(362.0, 19.0)),
            PopupAction::OpenSettings
        );
        let _ = click_at(&ctx, &mut state, &mut pinned, egui::pos2(330.0, 19.0));
        assert!(pinned, "Clicking Pin button must toggle popup_pinned");

        // Kéo vùng tiêu đề bên trái/giữa phải phát ra StartWindowDrag
        let start = egui::pos2(120.0, 19.0);
        let moved = egui::pos2(140.0, 24.0);
        let press_act = run_popup_frame(
            &ctx,
            &mut state,
            &mut pinned,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let move_act = run_popup_frame(
            &ctx,
            &mut state,
            &mut pinned,
            vec![egui::Event::PointerMoved(moved)],
        );
        assert!(
            press_act == PopupAction::StartWindowDrag || move_act == PopupAction::StartWindowDrag,
            "Dragging header must emit StartWindowDrag (press={press_act:?}, move={move_act:?})"
        );
    }

    #[test]
    fn quick_input_fits_within_viewport_without_clipping() {
        let ctx = egui::Context::default();
        crate::ui::setup_fonts(&ctx);
        apply_modern_style(&ctx, false);

        let mut state = PopupState::QuickInput {
            text: "This is a sample line for wrapping verification inside QuickInput.".to_string(),
            clipboard_preview: Some("Clipboard text".to_string()),
            focus_requested: false,
        };
        let mut pinned = false;
        let _ = run_popup_frame(&ctx, &mut state, &mut pinned, vec![]);
        let _ = run_popup_frame(&ctx, &mut state, &mut pinned, vec![]);
        let used = ctx.used_rect();
        assert!(
            used.max.x <= 420.5,
            "QuickInput overflowed horizontally: used.max.x = {}",
            used.max.x
        );
        assert!(
            used.max.y <= 252.5,
            "QuickInput overflowed vertically: used.max.y = {}",
            used.max.y
        );
    }
}
