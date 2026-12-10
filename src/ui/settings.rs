use crate::config::{config_path, AppConfig, ThemeMode};
use crate::ui::icons::{draw_icon, icon_button, Icon};
use crate::ui::theme::{ghost_button, hairline, primary_button, semibold, Palette};
use crate::ui::{apply_theme, LangKinhApp, WindowMode};
use crate::win32::set_auto_start;
use eframe::egui;

pub struct SettingsState {
    pub draft: AppConfig,
    pub show_api_key: bool,
    pub testing: bool,
    pub test_status: Option<Result<String, String>>,
    pub save_error: Option<String>,
}

impl SettingsState {
    pub fn from_config(cfg: &AppConfig) -> Self {
        Self {
            draft: cfg.clone(),
            show_api_key: false,
            testing: false,
            test_status: None,
            save_error: None,
        }
    }
}

enum SettingsAction {
    None,
    Close,
    Save,
    Test,
}

pub fn show_settings(app: &mut LangKinhApp, ctx: &egui::Context) {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !ctx.wants_keyboard_input() {
        app.enter_hidden(ctx, true);
        return;
    }

    let action = match &mut app.mode {
        WindowMode::Settings(state) => render_settings_contents(ctx, state),
        _ => SettingsAction::None,
    };

    match action {
        SettingsAction::None => {}
        SettingsAction::Close => app.enter_hidden(ctx, true),
        SettingsAction::Test => {
            let draft_clone = if let WindowMode::Settings(state) = &mut app.mode {
                state.testing = true;
                state.test_status = None;
                Some(state.draft.clone())
            } else {
                None
            };
            if let Some(d) = draft_clone {
                app.start_test_connection(ctx, &d);
            }
        }
        SettingsAction::Save => {
            let draft_opt = if let WindowMode::Settings(state) = &app.mode {
                Some(state.draft.clone())
            } else {
                None
            };
            if let Some(draft) = draft_opt {
                let mut err_msg: Option<String> = None;

                if let Err(e) = app.re_register_hotkeys(&draft.hotkey_text, &draft.hotkey_snip) {
                    err_msg = Some(e.to_string());
                } else if draft.auto_start != app.config.auto_start {
                    if let Err(e) = set_auto_start(draft.auto_start) {
                        err_msg = Some(e.to_string());
                    }
                }

                if err_msg.is_none() {
                    if let Err(e) = draft.save() {
                        err_msg = Some(e.to_string());
                    }
                }

                if let Some(err) = err_msg {
                    if let WindowMode::Settings(state) = &mut app.mode {
                        state.save_error = Some(err);
                    }
                } else {
                    app.config = draft;
                    apply_theme(ctx, app.config.theme);
                    app.enter_hidden(ctx, true);
                }
            }
        }
    }
}

fn render_settings_contents(ctx: &egui::Context, state: &mut SettingsState) -> SettingsAction {
    let p = Palette::from_ctx(ctx);
    let mut action = SettingsAction::None;

    let frame = egui::Frame::new()
        .fill(p.canvas)
        .corner_radius(egui::CornerRadius::ZERO)
        .inner_margin(egui::Margin::ZERO);

    egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
        let footer_h = 54.0;
        let scroll_h = (ui.available_height() - footer_h).max(120.0);

        egui::ScrollArea::vertical()
            .max_height(scroll_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Phần 1: Kết nối Dify
                section_block(ui, &p, "Kết nối Dify", |ui| {
                    field_label(ui, "Base URL", &p);
                    ui.add(
                        egui::TextEdit::singleline(&mut state.draft.dify_base_url)
                            .desired_width(f32::INFINITY)
                            .hint_text("https://api.dify.ai/v1"),
                    );
                    ui.add_space(6.0);

                    field_label(ui, "API Key", &p);
                    ui.horizontal(|ui| {
                        let key_w = (ui.available_width() - 34.0).max(80.0);
                        ui.add_sized(
                            [key_w, 26.0],
                            egui::TextEdit::singleline(&mut state.draft.dify_api_key)
                                .password(!state.show_api_key)
                                .hint_text("app-xxxxxxxxxxxxxxxx"),
                        );
                        let (eye_icon, eye_tip) = if state.show_api_key {
                            (Icon::EyeOff, "Ẩn API Key")
                        } else {
                            (Icon::Eye, "Hiện API Key")
                        };
                        if icon_button(ui, eye_icon, state.show_api_key, eye_tip, &p).clicked() {
                            state.show_api_key = !state.show_api_key;
                        }
                    });
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        let test_btn = egui::Button::new(
                            egui::RichText::new("Kiểm tra kết nối")
                                .font(semibold(11.5))
                                .color(p.text),
                        )
                        .corner_radius(egui::CornerRadius::same(4));
                        if ui.add_enabled(!state.testing, test_btn).clicked() {
                            action = SettingsAction::Test;
                        }
                        if state.testing {
                            ui.add(egui::Spinner::new().size(14.0).color(p.accent));
                            ui.label(
                                egui::RichText::new("Đang kiểm tra...")
                                    .size(11.5)
                                    .color(p.muted),
                            );
                        } else if let Some(status) = &state.test_status {
                            match status {
                                Ok(ok_msg) => {
                                    let (irec, _) = ui.allocate_exact_size(
                                        egui::vec2(13.0, 13.0),
                                        egui::Sense::hover(),
                                    );
                                    draw_icon(ui.painter(), irec, Icon::Check, p.success);
                                    ui.label(
                                        egui::RichText::new(ok_msg)
                                            .font(semibold(11.5))
                                            .color(p.success),
                                    );
                                }
                                Err(err_msg) => {
                                    ui.label(
                                        egui::RichText::new(err_msg).size(11.5).color(p.danger),
                                    );
                                }
                            }
                        }
                    });
                });

                hairline(ui, &p);

                // Phần 2: Phím tắt
                section_block(ui, &p, "Phím tắt toàn cục", |ui| {
                    ui.columns(2, |cols| {
                        field_label(&mut cols[0], "Sửa văn bản", &p);
                        cols[0].add(
                            egui::TextEdit::singleline(&mut state.draft.hotkey_text)
                                .desired_width(f32::INFINITY)
                                .hint_text("Ctrl+Alt+E"),
                        );

                        field_label(&mut cols[1], "Chụp màn hình", &p);
                        cols[1].add(
                            egui::TextEdit::singleline(&mut state.draft.hotkey_snip)
                                .desired_width(f32::INFINITY)
                                .hint_text("Ctrl+Alt+S"),
                        );
                    });
                });

                hairline(ui, &p);

                // Phần 3: Tùy chọn
                section_block(ui, &p, "Tùy chọn", |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Giao diện")
                                .font(semibold(11.5))
                                .color(p.muted),
                        );
                        ui.add_space(6.0);
                        if ghost_button(ui, "Tối", state.draft.theme == ThemeMode::Dark, &p)
                            .clicked()
                        {
                            state.draft.theme = ThemeMode::Dark;
                        }
                        if ghost_button(ui, "Sáng", state.draft.theme == ThemeMode::Light, &p)
                            .clicked()
                        {
                            state.draft.theme = ThemeMode::Light;
                        }
                        if ghost_button(ui, "Hệ thống", state.draft.theme == ThemeMode::System, &p)
                            .clicked()
                        {
                            state.draft.theme = ThemeMode::System;
                        }
                    });

                    ui.add_space(6.0);
                    ui.checkbox(
                        &mut state.draft.auto_start,
                        "Tự khởi động Lăng Kính cùng Windows",
                    );
                    ui.checkbox(
                        &mut state.draft.mock_mode,
                        "Chế độ Mock (test offline không tốn token Dify)",
                    );
                });

                if let Some(err) = &state.save_error {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(16, 6))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(err).size(12.0).color(p.danger));
                        });
                }
            });

        hairline(ui, &p);

        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(16, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("config.toml").size(11.0).color(p.muted))
                        .on_hover_text(config_path().display().to_string());

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, "Lưu", true, &p).clicked() {
                            action = SettingsAction::Save;
                        }
                        if ghost_button(ui, "Hủy", false, &p).clicked() {
                            action = SettingsAction::Close;
                        }
                    });
                });
            });
    });

    action
}

fn section_block(
    ui: &mut egui::Ui,
    p: &Palette,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(title)
                    .font(semibold(12.5))
                    .color(p.text),
            );
            ui.add_space(6.0);
            add_contents(ui);
        });
}

fn field_label(ui: &mut egui::Ui, text: &str, p: &Palette) {
    ui.label(
        egui::RichText::new(text)
            .font(semibold(11.0))
            .color(p.muted),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::apply_modern_style;

    #[test]
    fn production_render_settings_contents_works_across_states() {
        let ctx = egui::Context::default();
        crate::ui::setup_fonts(&ctx);

        for dark in [false, true] {
            apply_modern_style(&ctx, dark);
            let mut states = vec![
                SettingsState::from_config(&AppConfig::default()),
                SettingsState {
                    draft: AppConfig::default(),
                    show_api_key: true,
                    testing: true,
                    test_status: None,
                    save_error: Some("Phím tắt không hợp lệ".to_string()),
                },
                SettingsState {
                    draft: AppConfig::default(),
                    show_api_key: false,
                    testing: false,
                    test_status: Some(Ok("Kết nối Dify thành công!".to_string())),
                    save_error: None,
                },
                SettingsState {
                    draft: AppConfig::default(),
                    show_api_key: false,
                    testing: false,
                    test_status: Some(Err("Kết nối thất bại (401)".to_string())),
                    save_error: None,
                },
            ];

            for state in &mut states {
                for (w, h) in [(2.0_f32, 2.0_f32), (460.0, 440.0)] {
                    let raw = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(w, h),
                        )),
                        ..Default::default()
                    };
                    let out = ctx.run(raw, |ctx| {
                        let _ = render_settings_contents(ctx, state);
                    });
                    let _ = ctx.tessellate(out.shapes, out.pixels_per_point);
                }
            }
        }
    }
}
