use anyhow::{anyhow, Context, Result};
use arboard::Clipboard;
use std::ffi::OsStr;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, POINT, RECT,
};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUNDSMALL,
};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    VK_CONTROL, VK_LBUTTON, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_MENU, VK_RCONTROL, VK_RMENU,
    VK_RSHIFT, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    IsIconic, IsWindowVisible, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    ShowWindowAsync, GWL_EXSTYLE, HWND_NOTOPMOST, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

pub struct SingleInstanceGuard {
    handle: HANDLE,
}

impl SingleInstanceGuard {
    pub fn try_acquire() -> Option<Self> {
        let name = to_wide("Local\\LangKinhSingleInstanceMutex");
        unsafe {
            let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if handle.is_null() {
                return None;
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                return None;
            }
            Some(Self { handle })
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MonitorInfo {
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub monitor_left: i32,
    pub monitor_top: i32,
    pub monitor_width: i32,
    pub monitor_height: i32,
    pub work_left: i32,
    pub work_top: i32,
    pub work_width: i32,
    pub work_height: i32,
    pub dpi_scale: f32,
}

pub fn get_cursor_monitor() -> Result<MonitorInfo> {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) == 0 {
            return Err(anyhow!("Không lấy được vị trí con trỏ chuột"));
        }

        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        if hmon.is_null() {
            return Err(anyhow!("Không xác định được màn hình chứa con trỏ"));
        }

        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            rcMonitor: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            rcWork: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            dwFlags: 0,
        };
        if GetMonitorInfoW(hmon, &mut mi) == 0 {
            return Err(anyhow!("Không đọc được thông tin màn hình"));
        }

        let mut dpi_x: u32 = 96;
        let mut dpi_y: u32 = 96;
        let hr = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        let dpi_scale = if hr == 0 && dpi_x > 0 {
            dpi_x as f32 / 96.0
        } else {
            1.0
        };

        Ok(MonitorInfo {
            cursor_x: pt.x,
            cursor_y: pt.y,
            monitor_left: mi.rcMonitor.left,
            monitor_top: mi.rcMonitor.top,
            monitor_width: (mi.rcMonitor.right - mi.rcMonitor.left).max(1),
            monitor_height: (mi.rcMonitor.bottom - mi.rcMonitor.top).max(1),
            work_left: mi.rcWork.left,
            work_top: mi.rcWork.top,
            work_width: (mi.rcWork.right - mi.rcWork.left).max(1),
            work_height: (mi.rcWork.bottom - mi.rcWork.top).max(1),
            dpi_scale,
        })
    }
}

pub fn capture_selected_text() -> Result<Option<String>> {
    // Chỉ backup clipboard dạng văn bản và thả handle ngay trước khi SendInput để không giữ lock clipboard
    let previous_text = Clipboard::new().ok().and_then(|mut cb| cb.get_text().ok());

    let seq_before = unsafe { GetClipboardSequenceNumber() };

    // Chờ nhẹ để người dùng kịp nhả phím Alt/Shift từ hotkey, tránh kẹt Alt+Ctrl+C
    let wait_start = Instant::now();
    while wait_start.elapsed() < Duration::from_millis(120) {
        let alt_down = unsafe { GetAsyncKeyState(VK_MENU as i32) } < 0;
        let shift_down = unsafe { GetAsyncKeyState(VK_SHIFT as i32) } < 0;
        if !alt_down && !shift_down {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }

    release_modifiers_and_send_ctrl_c();

    let mut changed = false;
    let poll_start = Instant::now();
    while poll_start.elapsed() < Duration::from_millis(260) {
        let seq_now = unsafe { GetClipboardSequenceNumber() };
        if seq_now != seq_before {
            changed = true;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }

    let result = if changed {
        thread::sleep(Duration::from_millis(15));
        let mut cb = Clipboard::new().context("Không mở được Clipboard")?;
        let text = match cb.get_text() {
            Ok(t) if !t.trim().is_empty() => Some(t),
            _ => None,
        };
        if let Some(prev) = previous_text {
            let _ = cb.set_text(prev);
        }
        text
    } else {
        None
    };

    Ok(result)
}

pub fn read_clipboard_text() -> Option<String> {
    let mut cb = Clipboard::new().ok()?;
    let text = cb.get_text().ok()?;
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

pub fn write_clipboard_text(text: &str) -> Result<()> {
    let mut cb = Clipboard::new().context("Không mở được Clipboard")?;
    cb.set_text(text.to_string())
        .context("Không ghi được vào Clipboard")
}

fn release_modifiers_and_send_ctrl_c() {
    let mut inputs = [
        key_input(VK_LMENU, KEYEVENTF_KEYUP),
        key_input(VK_RMENU, KEYEVENTF_KEYUP),
        key_input(VK_MENU, KEYEVENTF_KEYUP),
        key_input(VK_LSHIFT, KEYEVENTF_KEYUP),
        key_input(VK_RSHIFT, KEYEVENTF_KEYUP),
        key_input(VK_SHIFT, KEYEVENTF_KEYUP),
        key_input(VK_LCONTROL, KEYEVENTF_KEYUP),
        key_input(VK_RCONTROL, KEYEVENTF_KEYUP),
        key_input(VK_CONTROL, KEYEVENTF_KEYUP),
        key_input(VK_CONTROL, 0),
        key_input(0x43, 0), // 'C'
        key_input(0x43, KEYEVENTF_KEYUP),
        key_input(VK_CONTROL, KEYEVENTF_KEYUP),
    ];
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_mut_ptr(),
            size_of::<INPUT>() as i32,
        );
    }
}

fn key_input(vk: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

pub fn set_auto_start(enabled: bool) -> Result<()> {
    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = to_wide("LangKinh");

    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if status != 0 {
            return Err(anyhow!(
                "Không mở được Registry Run key (mã lỗi {})",
                status
            ));
        }

        let op_result = if enabled {
            let exe = std::env::current_exe().context("Không xác định được đường dẫn .exe")?;
            let quoted = format!("\"{}\"", exe.display());
            let data = to_wide(&quoted);
            let byte_len = (data.len() * size_of::<u16>()) as u32;
            RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                byte_len,
            )
        } else {
            let del = RegDeleteValueW(hkey, value_name.as_ptr());
            if del == 2 {
                // ERROR_FILE_NOT_FOUND -> đã không tồn tại
                0
            } else {
                del
            }
        };

        RegCloseKey(hkey);

        if op_result != 0 {
            return Err(anyhow!(
                "Không cập nhật được tùy chọn khởi động cùng Windows (mã lỗi {})",
                op_result
            ));
        }
    }
    Ok(())
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub fn set_window_corners(hwnd: isize, rounded: bool) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let target = hwnd as HWND;
        let pref: i32 = if rounded {
            DWMWCP_ROUNDSMALL
        } else {
            DWMWCP_DONOTROUND
        };
        let _ = DwmSetWindowAttribute(
            target,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&pref as *const i32).cast(),
            size_of::<i32>() as u32,
        );
    }
}

pub fn configure_tool_window(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let target = hwnd as HWND;
        let ex = GetWindowLongPtrW(target, GWL_EXSTYLE);
        let new_ex = (ex | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize);
        if new_ex != ex {
            SetWindowLongPtrW(target, GWL_EXSTYLE, new_ex);
            SetWindowPos(
                target,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

pub fn park_offscreen_sync(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        SetWindowPos(
            hwnd as HWND,
            HWND_NOTOPMOST,
            -10000,
            -10000,
            2,
            2,
            SWP_NOACTIVATE,
        );
    }
}

pub fn window_debug_state(hwnd: isize) -> String {
    if hwnd == 0 {
        return "hwnd=0".to_string();
    }
    unsafe {
        let target = hwnd as HWND;
        let visible = IsWindowVisible(target) != 0;
        let iconic = IsIconic(target) != 0;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let ok = GetWindowRect(target, &mut rect) != 0;
        if ok {
            format!(
                "visible={} iconic={} rect=({},{},{},{})",
                visible, iconic, rect.left, rect.top, rect.right, rect.bottom
            )
        } else {
            format!("visible={} iconic={} rect=err", visible, iconic)
        }
    }
}

pub fn force_wake_hidden_window(hwnd: isize, toggle: bool) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let target = hwnd as HWND;
        if IsIconic(target) != 0 || IsWindowVisible(target) == 0 {
            ShowWindowAsync(target, SW_SHOWNOACTIVATE);
        }
        let w = if toggle { 3 } else { 2 };
        SetWindowPos(
            target,
            std::ptr::null_mut(),
            -10000,
            -10000,
            w,
            2,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS,
        );
    }
}

pub fn get_foreground_window() -> isize {
    unsafe { GetForegroundWindow() as isize }
}

pub fn restore_foreground_window(hwnd: isize) {
    if hwnd != 0 {
        unsafe {
            SetForegroundWindow(hwnd as HWND);
        }
    }
}

pub fn bring_to_front(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let target = hwnd as HWND;
        SetForegroundWindow(target);
        BringWindowToTop(target);
    }
}

pub fn get_cursor_pos() -> Option<(i32, i32)> {
    let mut pt = POINT { x: 0, y: 0 };
    let ok = unsafe { GetCursorPos(&mut pt) } != 0;
    ok.then_some((pt.x, pt.y))
}

pub fn get_window_pos(hwnd: isize) -> Option<(i32, i32)> {
    if hwnd == 0 {
        return None;
    }
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let ok = unsafe { GetWindowRect(hwnd as HWND, &mut rect) } != 0;
    ok.then_some((rect.left, rect.top))
}

pub fn move_window_pos(hwnd: isize, x: i32, y: i32) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        SetWindowPos(
            hwnd as HWND,
            std::ptr::null_mut(),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

pub fn is_left_mouse_down() -> bool {
    unsafe { (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_foreground_window_returns_cleanly() {
        let _ = get_foreground_window();
    }
}
