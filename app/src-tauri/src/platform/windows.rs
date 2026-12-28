use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
};

use super::Foreground;

/// Looks only at the window's owner ID, title and class. It never opens a handle
/// to the VRChat process.
pub fn foreground() -> Foreground {
    // SAFETY: these calls accept any window handle, including one that has just
    // closed, and each buffer is passed with its real length.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return Foreground::Unknown;
        }
        let mut process = 0;
        GetWindowThreadProcessId(window, &mut process);
        if process == std::process::id() {
            return Foreground::ThisApp;
        }
        let mut title = [0u16; 64];
        let title_len = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
        let mut class = [0u16; 64];
        let class_len = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
        let text = |buffer: &[u16], len: i32| String::from_utf16_lossy(&buffer[..len as usize]);
        if text(&title, title_len) == "VRChat" && text(&class, class_len) == "UnityWndClass" {
            Foreground::VrChat
        } else {
            Foreground::Other
        }
    }
}
