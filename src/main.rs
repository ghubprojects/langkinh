#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod capture;
mod config;
mod ui;
mod win32;

use config::{log_line, parse_hotkey, AppConfig};
use eframe::egui;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use ui::{AppEvent, LangKinhApp};
use win32::SingleInstanceGuard;

fn main() -> eframe::Result<()> {
    let _instance_guard = match SingleInstanceGuard::try_acquire() {
        Some(g) => g,
        None => return Ok(()),
    };

    config::init_log();
    std::panic::set_hook(Box::new(|info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        config::log_line(&format!("[PANIC] {} at {}", info, loc));
    }));

    let config = AppConfig::load();
    let (tx, rx) = mpsc::channel::<AppEvent>();
    let tokio_rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Không khởi tạo được Tokio runtime"),
    );

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lăng Kính")
            .with_position([-10000.0, -10000.0])
            .with_inner_size([2.0, 2.0])
            .with_decorations(false)
            .with_taskbar(false),
        ..Default::default()
    };

    let mut rx_opt = Some(rx);
    let tx_clone = tx.clone();

    let res = eframe::run_native(
        "Lăng Kính",
        native_options,
        Box::new(move |cc| {
            // Khởi tạo System Tray & Global Hotkeys trên Main Thread (Win32 message loop)
            let id_polish = MenuId::new("polish_text");
            let id_snip = MenuId::new("snip_screen");
            let id_last = MenuId::new("last_result");
            let id_settings = MenuId::new("open_settings");
            let id_quit = MenuId::new("quit_app");

            let menu = Menu::new();
            let item_polish = MenuItem::with_id(
                id_polish.clone(),
                format!("Sửa văn bản ({})", config.hotkey_text),
                true,
                None,
            );
            let item_snip = MenuItem::with_id(
                id_snip.clone(),
                format!("Chụp màn hình ({})", config.hotkey_snip),
                true,
                None,
            );
            let item_last = MenuItem::with_id(id_last.clone(), "Mở kết quả gần nhất", true, None);
            let item_settings = MenuItem::with_id(id_settings.clone(), "Cài đặt...", true, None);
            let item_quit = MenuItem::with_id(id_quit.clone(), "Thoát Lăng Kính", true, None);

            let _ = menu.append_items(&[
                &item_polish,
                &item_snip,
                &item_last,
                &PredefinedMenuItem::separator(),
                &item_settings,
                &PredefinedMenuItem::separator(),
                &item_quit,
            ]);

            let tray_icon = build_prism_icon().expect("Không tạo được icon khay hệ thống");
            let tray = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("Lăng Kính — Trợ lý tiếng Anh")
                .with_icon(tray_icon)
                .build()
                .expect("Không khởi tạo được System Tray");

            let hotkey_manager =
                GlobalHotKeyManager::new().expect("Không khởi tạo được GlobalHotKeyManager");
            let hk_text = parse_hotkey(&config.hotkey_text)
                .unwrap_or_else(|_| parse_hotkey("Ctrl+Alt+E").unwrap());
            let hk_snip = parse_hotkey(&config.hotkey_snip)
                .unwrap_or_else(|_| parse_hotkey("Ctrl+Alt+S").unwrap());

            let _ = hotkey_manager.register(hk_text);
            let _ = hotkey_manager.register(hk_snip);

            let hwnd: isize = cc
                .window_handle()
                .ok()
                .and_then(|h| match h.as_raw() {
                    RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
                    _ => None,
                })
                .unwrap_or(0);
            win32::configure_tool_window(hwnd);
            win32::set_window_corners(hwnd, true);

            let text_hk_id = Arc::new(AtomicU32::new(hk_text.id()));
            let snip_hk_id = Arc::new(AtomicU32::new(hk_snip.id()));
            let text_hk_id_listener = Arc::clone(&text_hk_id);
            let snip_hk_id_listener = Arc::clone(&snip_hk_id);
            let has_pending_events = Arc::new(AtomicBool::new(false));
            let pending_listener = Arc::clone(&has_pending_events);
            let is_hidden_flag = Arc::new(AtomicBool::new(true));
            let is_hidden_listener = Arc::clone(&is_hidden_flag);

            let tx_listener = tx_clone.clone();
            let egui_ctx = cc.egui_ctx.clone();
            thread::spawn(move || {
                let hk_rx = GlobalHotKeyEvent::receiver();
                let menu_rx = MenuEvent::receiver();
                let tray_rx = TrayIconEvent::receiver();
                let mut pending_ticks: u32 = 0;
                let mut wake_toggle = false;

                loop {
                    let mut woke = false;

                    while let Ok(ev) = hk_rx.try_recv() {
                        if ev.state == HotKeyState::Pressed {
                            if ev.id == text_hk_id_listener.load(Ordering::Relaxed) {
                                log_line("[event] hotkey: TriggerTextPolish");
                                let _ = tx_listener.send(AppEvent::TriggerTextPolish);
                                woke = true;
                            } else if ev.id == snip_hk_id_listener.load(Ordering::Relaxed) {
                                log_line("[event] hotkey: TriggerSnip");
                                let _ = tx_listener.send(AppEvent::TriggerSnip);
                                woke = true;
                            }
                        }
                    }

                    while let Ok(ev) = menu_rx.try_recv() {
                        if ev.id == id_polish {
                            log_line("[event] tray_menu: TriggerTextPolish");
                            let _ = tx_listener.send(AppEvent::TriggerTextPolish);
                            woke = true;
                        } else if ev.id == id_snip {
                            log_line("[event] tray_menu: TriggerSnip");
                            let _ = tx_listener.send(AppEvent::TriggerSnip);
                            woke = true;
                        } else if ev.id == id_last {
                            log_line("[event] tray_menu: ShowLastResult");
                            let _ = tx_listener.send(AppEvent::ShowLastResult);
                            woke = true;
                        } else if ev.id == id_settings {
                            log_line("[event] tray_menu: OpenSettings");
                            let _ = tx_listener.send(AppEvent::OpenSettings);
                            woke = true;
                        } else if ev.id == id_quit {
                            log_line("[event] tray_menu: Quit");
                            let _ = tx_listener.send(AppEvent::Quit);
                            woke = true;
                            if is_hidden_listener.load(Ordering::Acquire) {
                                win32::force_wake_hidden_window(hwnd, true);
                            }
                            thread::spawn(|| {
                                thread::sleep(Duration::from_millis(250));
                                log_line("[app] force exit after Quit");
                                std::process::exit(0);
                            });
                        }
                    }

                    while let Ok(ev) = tray_rx.try_recv() {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = ev
                        {
                            log_line("[event] tray_click: ShowLastResult");
                            let _ = tx_listener.send(AppEvent::ShowLastResult);
                            woke = true;
                        }
                    }

                    if woke {
                        pending_listener.store(true, Ordering::Release);
                    }
                    if pending_listener.load(Ordering::Acquire) {
                        pending_ticks += 1;
                        egui_ctx.request_repaint();
                        if pending_ticks >= 2 {
                            let hidden = is_hidden_listener.load(Ordering::Acquire);
                            if pending_ticks == 2 || pending_ticks.is_multiple_of(10) {
                                log_line(&format!(
                                    "[wake-recover] ticks={} hidden={} {}",
                                    pending_ticks,
                                    hidden,
                                    win32::window_debug_state(hwnd)
                                ));
                            }
                            if hidden {
                                wake_toggle = !wake_toggle;
                                win32::force_wake_hidden_window(hwnd, wake_toggle);
                            }
                        }
                    } else {
                        pending_ticks = 0;
                    }
                    thread::sleep(Duration::from_millis(30));
                }
            });

            let rx = rx_opt.take().expect("Creator closure called twice");
            Ok(Box::new(LangKinhApp::new(
                cc,
                config,
                rx,
                tx_clone,
                tokio_rt,
                tray,
                hotkey_manager,
                hk_text,
                hk_snip,
                text_hk_id,
                snip_hk_id,
                hwnd,
                has_pending_events,
                is_hidden_flag,
                item_polish,
                item_snip,
            )))
        }),
    );

    if let Err(ref e) = res {
        log_line(&format!("[eframe-err] {}", e));
    }
    res
}

/// Tạo icon lăng kính 32x32 RGBA trực tiếp trong RAM (không cần file .ico ngoài)
fn build_prism_icon() -> Result<Icon, tray_icon::BadIcon> {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];

    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let fx = x as f32 / (size as f32 - 1.0);
            let fy = y as f32 / (size as f32 - 1.0);

            // Hình tam giác lăng kính cân giữa khung
            let half_w = (fy - 0.12) * 0.56;
            let in_prism = (0.12..=0.88).contains(&fy) && (fx - 0.5).abs() <= half_w;

            if in_prism {
                // Gradient xanh lam -> tím nhạt + tia sáng cầu vồng nhẹ bên cạnh
                let r = (70.0 + fx * 130.0) as u8;
                let g = (165.0 + (1.0 - fy) * 70.0) as u8;
                let b = 255u8;
                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = 255;
            } else {
                // Nền bo tròn tối nhẹ giúp icon nổi trên cả taskbar Sáng & Tối
                let dx = (fx - 0.5).abs();
                let dy = (fy - 0.5).abs();
                if dx <= 0.46 && dy <= 0.46 {
                    rgba[idx] = 24;
                    rgba[idx + 1] = 28;
                    rgba[idx + 2] = 38;
                    rgba[idx + 3] = 235;
                }
            }
        }
    }

    Icon::from_rgba(rgba, size as u32, size as u32)
}
