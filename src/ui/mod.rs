pub mod icons;
pub mod popup;
pub mod settings;
pub mod snip;
pub mod theme;

use crate::ai::dify::{build_http_client, DifyClient};
use crate::ai::mock::MockAiClient;
use crate::ai::{AiClient, AiRequest, PolishResponse, StageCallback};
use crate::capture::{capture_monitor_at_cursor, CapturedScreen};
use crate::config::{log_line, parse_hotkey, AppConfig, ThemeMode};
use crate::win32::{capture_selected_text, get_cursor_monitor, read_clipboard_text, MonitorInfo};
use eframe::egui;
use global_hotkey::hotkey::HotKey;
use global_hotkey::GlobalHotKeyManager;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;
use tokio::task::JoinHandle;
use tray_icon::menu::MenuItem;
use tray_icon::TrayIcon;

use popup::PopupState;
use settings::SettingsState;
use snip::SnipState;

pub const POPUP_WIDTH: f32 = 440.0;
pub const POPUP_HEIGHT: f32 = 475.0;
pub const SETTINGS_WIDTH: f32 = 460.0;
pub const SETTINGS_HEIGHT: f32 = 440.0;

pub fn popup_size_for(state: &PopupState) -> (f32, f32) {
    match state {
        PopupState::QuickInput { .. } => (420.0, 252.0),
        PopupState::Loading { .. } => (320.0, 110.0),
        PopupState::Result { .. } => (POPUP_WIDTH, POPUP_HEIGHT),
        PopupState::Error { .. } => (410.0, 184.0),
    }
}

#[derive(Debug)]
pub enum AppEvent {
    TriggerTextPolish,
    TriggerSnip,
    ShowLastResult,
    OpenSettings,
    Quit,
    AiStage {
        request_id: u64,
        stage: String,
    },
    AiDone {
        request_id: u64,
        result: anyhow::Result<PolishResponse>,
    },
    TestConnectionDone(anyhow::Result<String>),
}

pub enum WindowMode {
    Hidden,
    SnipOverlay(SnipState),
    Popup(PopupState),
    Settings(SettingsState),
}

pub struct LangKinhApp {
    pub config: AppConfig,
    pub mode: WindowMode,
    pub last_result: Option<PolishResponse>,
    pub last_request: Option<AiRequest>,
    pub popup_pinned: bool,
    pub popup_seen_focus: bool,
    pub popup_opened_at: Instant,
    pub copy_toast: Option<(String, Instant)>,
    pub active_task: Option<JoinHandle<()>>,
    pub next_request_id: u64,
    pub should_quit: bool,

    pub rx: Receiver<AppEvent>,
    pub tx: Sender<AppEvent>,
    pub tokio_rt: Arc<Runtime>,
    pub http_client: reqwest::Client,
    pub _tray: TrayIcon,
    pub tray_item_polish: MenuItem,
    pub tray_item_snip: MenuItem,
    pub hotkey_manager: GlobalHotKeyManager,
    pub registered_text_hotkey: HotKey,
    pub registered_snip_hotkey: HotKey,
    pub text_hk_id: Arc<AtomicU32>,
    pub snip_hk_id: Arc<AtomicU32>,
    pub hwnd: isize,
    pub prev_foreground_hwnd: isize,
    pub popup_anchor: Option<(f32, f32, MonitorInfo)>,
    pub has_pending_events: Arc<AtomicBool>,
    pub is_hidden_flag: Arc<AtomicBool>,
    pub pending_focus_frames: u8,
    pub trace_next_frame: bool,
    pub popup_drag_offset: Option<(i32, i32)>,
}

impl LangKinhApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        config: AppConfig,
        rx: Receiver<AppEvent>,
        tx: Sender<AppEvent>,
        tokio_rt: Arc<Runtime>,
        tray: TrayIcon,
        hotkey_manager: GlobalHotKeyManager,
        registered_text_hotkey: HotKey,
        registered_snip_hotkey: HotKey,
        text_hk_id: Arc<AtomicU32>,
        snip_hk_id: Arc<AtomicU32>,
        hwnd: isize,
        has_pending_events: Arc<AtomicBool>,
        is_hidden_flag: Arc<AtomicBool>,
        tray_item_polish: MenuItem,
        tray_item_snip: MenuItem,
    ) -> Self {
        setup_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, config.theme);
        let http_client = build_http_client().unwrap_or_default();

        Self {
            config,
            mode: WindowMode::Hidden,
            last_result: None,
            last_request: None,
            popup_pinned: false,
            popup_seen_focus: false,
            popup_opened_at: Instant::now(),
            copy_toast: None,
            active_task: None,
            next_request_id: 1,
            should_quit: false,
            rx,
            tx,
            tokio_rt,
            http_client,
            _tray: tray,
            tray_item_polish,
            tray_item_snip,
            hotkey_manager,
            registered_text_hotkey,
            registered_snip_hotkey,
            text_hk_id,
            snip_hk_id,
            hwnd,
            prev_foreground_hwnd: 0,
            popup_anchor: None,
            has_pending_events,
            is_hidden_flag,
            pending_focus_frames: 0,
            trace_next_frame: false,
            popup_drag_offset: None,
        }
    }

    fn save_foreground_if_hidden(&mut self) {
        if matches!(self.mode, WindowMode::Hidden) {
            let fg = crate::win32::get_foreground_window();
            if fg != 0 && fg != self.hwnd {
                self.prev_foreground_hwnd = fg;
            }
        }
    }

    pub fn enter_hidden(&mut self, ctx: &egui::Context, restore_focus: bool) {
        log_line("[mode] -> Hidden");
        self.cancel_active_task();
        self.mode = WindowMode::Hidden;
        self.popup_anchor = None;
        self.popup_drag_offset = None;
        self.is_hidden_flag.store(true, Ordering::Release);
        self.pending_focus_frames = 0;

        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::Normal,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
            -10000.0, -10000.0,
        )));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(2.0, 2.0)));

        if restore_focus {
            let prev = std::mem::take(&mut self.prev_foreground_hwnd);
            if prev != 0 && prev != self.hwnd {
                crate::win32::restore_foreground_window(prev);
            }
        } else {
            self.prev_foreground_hwnd = 0;
        }
    }

    pub fn enter_snip(&mut self, ctx: &egui::Context, screen: CapturedScreen) {
        log_line("[mode] -> SnipOverlay");
        self.cancel_active_task();
        let monitor = screen.monitor;
        let state = SnipState::new(ctx, screen);
        self.mode = WindowMode::SnipOverlay(state);
        self.popup_drag_offset = None;
        self.is_hidden_flag.store(false, Ordering::Release);
        self.pending_focus_frames = 2;

        let dpi = monitor.dpi_scale.max(1.0);
        let x = monitor.monitor_left as f32 / dpi;
        let y = monitor.monitor_top as f32 / dpi;
        let w = monitor.monitor_width as f32 / dpi;
        let h = monitor.monitor_height as f32 / dpi;

        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::AlwaysOnTop,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    pub fn enter_popup(
        &mut self,
        ctx: &egui::Context,
        popup_state: PopupState,
        monitor: Option<MonitorInfo>,
    ) {
        log_line("[mode] -> Popup");
        let (pw, ph) = popup_size_for(&popup_state);
        let mon = monitor.or_else(|| {
            self.popup_anchor
                .map(|(_, _, m)| m)
                .or_else(|| get_cursor_monitor().ok())
        });
        self.mode = WindowMode::Popup(popup_state);
        self.popup_drag_offset = None;
        self.is_hidden_flag.store(false, Ordering::Release);
        self.popup_seen_focus = false;
        self.popup_opened_at = Instant::now();
        self.pending_focus_frames = 2;
        self.trace_next_frame = true;

        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::AlwaysOnTop,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(pw, ph)));

        if let Some(m) = mon {
            let dpi = m.dpi_scale.max(1.0);
            let work_l = m.work_left as f32 / dpi;
            let work_t = m.work_top as f32 / dpi;
            let work_w = m.work_width as f32 / dpi;
            let work_h = m.work_height as f32 / dpi;

            let (anchor_x, anchor_y) = match self.popup_anchor {
                Some((ax, ay, _)) => (ax, ay),
                None => {
                    let ax = m.cursor_x as f32 / dpi + 14.0;
                    let ay = m.cursor_y as f32 / dpi + 14.0;
                    self.popup_anchor = Some((ax, ay, m));
                    (ax, ay)
                }
            };

            let min_x = work_l + 8.0;
            let max_x = (work_l + work_w - pw - 8.0).max(min_x);
            let min_y = work_t + 8.0;
            let max_y = (work_t + work_h - ph - 8.0).max(min_y);

            let pos_x = anchor_x.clamp(min_x, max_x);
            let pos_y = anchor_y.clamp(min_y, max_y);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                pos_x, pos_y,
            )));
        }

        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    pub fn resize_popup_for_state(&mut self, ctx: &egui::Context, state: &PopupState) {
        let (pw, ph) = popup_size_for(state);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(pw, ph)));

        let current_pos = ctx
            .input(|i| i.viewport().outer_rect)
            .filter(|r| r.min.x > -5000.0 && r.min.y > -5000.0)
            .map(|r| (r.min.x, r.min.y));

        if let Some((anchor_x, anchor_y, m)) = self.popup_anchor {
            let dpi = m.dpi_scale.max(1.0);
            let work_l = m.work_left as f32 / dpi;
            let work_t = m.work_top as f32 / dpi;
            let work_w = m.work_width as f32 / dpi;
            let work_h = m.work_height as f32 / dpi;

            let (base_x, base_y) = current_pos.unwrap_or((anchor_x, anchor_y));
            let min_x = work_l + 8.0;
            let max_x = (work_l + work_w - pw - 8.0).max(min_x);
            let min_y = work_t + 8.0;
            let max_y = (work_t + work_h - ph - 8.0).max(min_y);

            let pos_x = base_x.clamp(min_x, max_x);
            let pos_y = base_y.clamp(min_y, max_y);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                pos_x, pos_y,
            )));
        }
        ctx.request_repaint();
    }

    pub fn enter_settings(&mut self, ctx: &egui::Context) {
        log_line("[mode] -> Settings");
        self.cancel_active_task();
        self.popup_anchor = None;
        self.popup_drag_offset = None;
        self.mode = WindowMode::Settings(SettingsState::from_config(&self.config));
        self.is_hidden_flag.store(false, Ordering::Release);
        self.pending_focus_frames = 2;
        self.trace_next_frame = true;

        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::Normal,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
            SETTINGS_WIDTH,
            SETTINGS_HEIGHT,
        )));

        if let Ok(m) = get_cursor_monitor() {
            let dpi = m.dpi_scale.max(1.0);
            let work_l = m.work_left as f32 / dpi;
            let work_t = m.work_top as f32 / dpi;
            let work_w = m.work_width as f32 / dpi;
            let work_h = m.work_height as f32 / dpi;
            let pos_x = work_l + ((work_w - SETTINGS_WIDTH) * 0.5).max(0.0);
            let pos_y = work_t + ((work_h - SETTINGS_HEIGHT) * 0.5).max(0.0);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                pos_x, pos_y,
            )));
        }

        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    pub fn cancel_active_task(&mut self) {
        if let Some(handle) = self.active_task.take() {
            handle.abort();
        }
    }

    pub fn start_ai_request(&mut self, ctx: &egui::Context, req: AiRequest) {
        self.cancel_active_task();
        self.next_request_id += 1;
        let request_id = self.next_request_id;
        self.last_request = Some(req.clone());

        let initial_stage = match &req {
            AiRequest::Text(_) => {
                log_line("[ai] start text request");
                "Đang phân tích văn bản..."
            }
            AiRequest::Image { png_bytes } => {
                log_line(&format!(
                    "[ai] start image request ({} bytes)",
                    png_bytes.len()
                ));
                "Đang tải ảnh lên Dify..."
            }
        }
        .to_string();

        self.enter_popup(
            ctx,
            PopupState::Loading {
                stage: initial_stage,
            },
            None,
        );

        let tx = self.tx.clone();
        let egui_ctx = ctx.clone();
        let config = self.config.clone();
        let http = self.http_client.clone();
        let pending_flag = Arc::clone(&self.has_pending_events);

        let handle = self.tokio_rt.spawn(async move {
            let client: Box<dyn AiClient> = if config.mock_mode {
                Box::new(MockAiClient)
            } else {
                Box::new(DifyClient::with_client(
                    http,
                    &config.dify_base_url,
                    &config.dify_api_key,
                ))
            };

            let tx_stage = tx.clone();
            let ctx_stage = egui_ctx.clone();
            let pending_stage = Arc::clone(&pending_flag);
            let on_stage: StageCallback = Box::new(move |stage: &str| {
                let _ = tx_stage.send(AppEvent::AiStage {
                    request_id,
                    stage: stage.to_string(),
                });
                pending_stage.store(true, Ordering::Release);
                ctx_stage.request_repaint();
            });

            let result = client.polish(req, on_stage).await;
            let _ = tx.send(AppEvent::AiDone { request_id, result });
            pending_flag.store(true, Ordering::Release);
            egui_ctx.request_repaint();
        });

        self.active_task = Some(handle);
    }

    pub fn start_test_connection(&mut self, ctx: &egui::Context, draft: &AppConfig) {
        let tx = self.tx.clone();
        let egui_ctx = ctx.clone();
        let draft = draft.clone();
        let http = self.http_client.clone();
        let pending_flag = Arc::clone(&self.has_pending_events);

        self.tokio_rt.spawn(async move {
            let res = if draft.mock_mode {
                MockAiClient.test_connection().await
            } else {
                DifyClient::with_client(http, &draft.dify_base_url, &draft.dify_api_key)
                    .test_connection()
                    .await
            };
            let _ = tx.send(AppEvent::TestConnectionDone(res));
            pending_flag.store(true, Ordering::Release);
            egui_ctx.request_repaint();
        });
    }

    pub fn re_register_hotkeys(&mut self, text_spec: &str, snip_spec: &str) -> anyhow::Result<()> {
        let new_text = parse_hotkey(text_spec)?;
        let new_snip = parse_hotkey(snip_spec)?;
        if new_text.id() == new_snip.id() {
            anyhow::bail!("Hai phím tắt không được trùng nhau");
        }

        let _ = self.hotkey_manager.unregister(self.registered_text_hotkey);
        let _ = self.hotkey_manager.unregister(self.registered_snip_hotkey);

        if let Err(e) = self.hotkey_manager.register(new_text) {
            let _ = self.hotkey_manager.register(self.registered_text_hotkey);
            let _ = self.hotkey_manager.register(self.registered_snip_hotkey);
            anyhow::bail!("Không đăng ký được phím tắt sửa chữ ({}): {}", text_spec, e);
        }
        if let Err(e) = self.hotkey_manager.register(new_snip) {
            let _ = self.hotkey_manager.unregister(new_text);
            let _ = self.hotkey_manager.register(self.registered_text_hotkey);
            let _ = self.hotkey_manager.register(self.registered_snip_hotkey);
            anyhow::bail!(
                "Không đăng ký được phím tắt chụp ảnh ({}): {}",
                snip_spec,
                e
            );
        }

        self.registered_text_hotkey = new_text;
        self.registered_snip_hotkey = new_snip;
        self.text_hk_id.store(new_text.id(), Ordering::Relaxed);
        self.snip_hk_id.store(new_snip.id(), Ordering::Relaxed);
        self.tray_item_polish
            .set_text(format!("Sửa văn bản ({})", text_spec.trim()));
        self.tray_item_snip
            .set_text(format!("Chụp màn hình ({})", snip_spec.trim()));
        Ok(())
    }

    fn handle_events(&mut self, ctx: &egui::Context) {
        self.has_pending_events.store(false, Ordering::Release);
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AppEvent::TriggerTextPolish => {
                    self.save_foreground_if_hidden();
                    match capture_selected_text() {
                        Ok(Some(text)) => {
                            log_line(&format!("[capture] selected text ({} chars)", text.len()));
                            self.start_ai_request(ctx, AiRequest::Text(text));
                        }
                        Ok(None) => {
                            log_line("[capture] no selection -> QuickInput");
                            let clip = read_clipboard_text();
                            self.enter_popup(
                                ctx,
                                PopupState::QuickInput {
                                    text: String::new(),
                                    clipboard_preview: clip,
                                    focus_requested: true,
                                },
                                None,
                            );
                        }
                        Err(e) => {
                            log_line(&format!("[capture] clipboard error: {} -> QuickInput", e));
                            let clip = read_clipboard_text();
                            self.enter_popup(
                                ctx,
                                PopupState::QuickInput {
                                    text: String::new(),
                                    clipboard_preview: clip,
                                    focus_requested: true,
                                },
                                None,
                            );
                        }
                    }
                }
                AppEvent::TriggerSnip => {
                    self.save_foreground_if_hidden();
                    if !matches!(self.mode, WindowMode::Hidden) {
                        crate::win32::park_offscreen_sync(self.hwnd);
                        std::thread::sleep(Duration::from_millis(30));
                    }
                    match capture_monitor_at_cursor() {
                        Ok(screen) => {
                            log_line(&format!(
                                "[capture] monitor {}x{}",
                                screen.width, screen.height
                            ));
                            self.enter_snip(ctx, screen);
                        }
                        Err(e) => {
                            log_line(&format!("[capture] screen error: {}", e));
                            self.enter_popup(
                                ctx,
                                PopupState::Error {
                                    message: format!("Không chụp được màn hình: {}", e),
                                },
                                None,
                            );
                        }
                    }
                }
                AppEvent::ShowLastResult => {
                    self.save_foreground_if_hidden();
                    if let Some(res) = self.last_result.clone() {
                        self.enter_popup(
                            ctx,
                            PopupState::Result {
                                data: res,
                                editing_source: false,
                                edit_buffer: String::new(),
                            },
                            None,
                        );
                    } else {
                        let clip = read_clipboard_text();
                        self.enter_popup(
                            ctx,
                            PopupState::QuickInput {
                                text: String::new(),
                                clipboard_preview: clip,
                                focus_requested: true,
                            },
                            None,
                        );
                    }
                }
                AppEvent::OpenSettings => {
                    self.save_foreground_if_hidden();
                    self.enter_settings(ctx);
                }
                AppEvent::Quit => {
                    log_line("[app] Quit");
                    self.should_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                AppEvent::AiStage { request_id, stage } => {
                    if request_id == self.next_request_id {
                        if let WindowMode::Popup(PopupState::Loading { stage: cur }) =
                            &mut self.mode
                        {
                            *cur = stage;
                        }
                    }
                }
                AppEvent::AiDone { request_id, result } => {
                    if request_id == self.next_request_id {
                        self.active_task = None;
                        match result {
                            Ok(data) => {
                                log_line("[ai] done: ok");
                                self.last_result = Some(data.clone());
                                let next_state = PopupState::Result {
                                    data,
                                    editing_source: false,
                                    edit_buffer: String::new(),
                                };
                                self.resize_popup_for_state(ctx, &next_state);
                                self.mode = WindowMode::Popup(next_state);
                            }
                            Err(e) => {
                                log_line(&format!("[ai] done: error {}", e));
                                let next_state = PopupState::Error {
                                    message: e.to_string(),
                                };
                                self.resize_popup_for_state(ctx, &next_state);
                                self.mode = WindowMode::Popup(next_state);
                            }
                        }
                    }
                }
                AppEvent::TestConnectionDone(res) => {
                    if let WindowMode::Settings(state) = &mut self.mode {
                        state.testing = false;
                        state.test_status = Some(match res {
                            Ok(msg) => Ok(msg),
                            Err(e) => Err(e.to_string()),
                        });
                    }
                }
            }
        }
    }
}

impl eframe::App for LangKinhApp {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        let p = if visuals.dark_mode {
            theme::Palette::dark()
        } else {
            theme::Palette::light()
        };
        egui::Rgba::from(p.canvas).to_array()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_events(ctx);

        if let Some((ox, oy)) = self.popup_drag_offset {
            if crate::win32::is_left_mouse_down() && matches!(self.mode, WindowMode::Popup(_)) {
                if let Some((cx, cy)) = crate::win32::get_cursor_pos() {
                    crate::win32::move_window_pos(self.hwnd, cx + ox, cy + oy);
                }
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                ctx.request_repaint();
            } else {
                self.popup_drag_offset = None;
            }
        }

        if self.pending_focus_frames > 0 && !matches!(self.mode, WindowMode::Hidden) {
            self.pending_focus_frames -= 1;
            if self.pending_focus_frames == 0 {
                crate::win32::bring_to_front(self.hwnd);
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                if self.trace_next_frame {
                    log_line("[trace] focus applied");
                }
            } else {
                ctx.request_repaint();
            }
        }

        if ctx.input(|i| i.viewport().close_requested()) && !self.should_quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.enter_hidden(ctx, true);
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }

        if let Some((_, at)) = &self.copy_toast {
            if at.elapsed() > Duration::from_millis(1500) {
                self.copy_toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }

        if let WindowMode::Popup(state) = &self.mode {
            let focused = ctx.input(|i| i.viewport().focused);
            if focused == Some(true) {
                self.popup_seen_focus = true;
            } else if self.pending_focus_frames == 0
                && self.popup_drag_offset.is_none()
                && !matches!(state, PopupState::Loading { .. })
                && !self.popup_pinned
                && self.popup_seen_focus
                && self.popup_opened_at.elapsed() > Duration::from_millis(500)
                && focused == Some(false)
            {
                self.enter_hidden(ctx, false);
                ctx.request_repaint_after(Duration::from_millis(250));
                return;
            }
        }

        let screen_rect = ctx.screen_rect();
        if self.pending_focus_frames > 0
            && (screen_rect.width() < 60.0 || screen_rect.height() < 60.0)
        {
            let p = theme::Palette::from_ctx(ctx);
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(p.canvas))
                .show(ctx, |_| {});
            ctx.request_repaint();
            return;
        }

        match &self.mode {
            WindowMode::Hidden => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |_| {});
                // Giữ nhịp kiểm tra nền nhẹ để không bao giờ kẹt sự kiện
                ctx.request_repaint_after(Duration::from_millis(250));
            }
            WindowMode::SnipOverlay(_) => {
                snip::show_snip_overlay(self, ctx);
            }
            WindowMode::Popup(_) => {
                popup::show_popup(self, ctx);
                if self.trace_next_frame {
                    self.trace_next_frame = false;
                    log_line("[trace] popup drawn");
                }
            }
            WindowMode::Settings(_) => {
                settings::show_settings(self, ctx);
                if self.trace_next_frame {
                    self.trace_next_frame = false;
                    log_line("[trace] settings drawn");
                }
            }
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) {
    let dark = match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => !matches!(ctx.system_theme(), Some(egui::Theme::Light)),
    };
    theme::apply_modern_style(ctx, dark);
}

pub(crate) fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let regular_bytes = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf")
        .or_else(|_| std::fs::read("C:\\Windows\\Fonts\\arial.ttf"));
    if let Ok(bytes) = regular_bytes {
        fonts.font_data.insert(
            "windows_vi".to_string(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            fam.insert(0, "windows_vi".to_string());
        }
        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
            fam.push("windows_vi".to_string());
        }
    }

    let semibold_bytes = std::fs::read("C:\\Windows\\Fonts\\seguisb.ttf")
        .or_else(|_| std::fs::read("C:\\Windows\\Fonts\\segoeuib.ttf"))
        .or_else(|_| std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf"));
    if let Ok(bytes) = semibold_bytes {
        fonts.font_data.insert(
            "windows_vi_sb".to_string(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        fonts.families.insert(
            egui::FontFamily::Name(Arc::from("semibold")),
            vec!["windows_vi_sb".to_string()],
        );
    } else if let Some(prop) = fonts.families.get(&egui::FontFamily::Proportional).cloned() {
        fonts
            .families
            .insert(egui::FontFamily::Name(Arc::from("semibold")), prop);
    }

    ctx.set_fonts(fonts);
}
