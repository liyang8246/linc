use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap()).join("Linc")
}

pub fn apply_frame() {
    use windows_sys::Win32::{
        Foundation::HWND,
        Graphics::Dwm::*,
        System::Threading::GetCurrentThreadId,
        UI::{Controls::MARGINS, WindowsAndMessaging::*},
    };
    unsafe extern "system" fn style(hwnd: HWND, _: isize) -> i32 {
        unsafe {
            if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_APPWINDOW == 0 {
                return 1;
            }
            let margins = MARGINS {
                cxLeftWidth: 1,
                cxRightWidth: 1,
                cyTopHeight: 1,
                cyBottomHeight: 1,
            };
            DwmExtendFrameIntoClientArea(hwnd, &margins);
            for (attr, value) in [
                (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND),
                (DWMWA_BORDER_COLOR, 0x00e1d5cb),
            ] {
                DwmSetWindowAttribute(
                    hwnd,
                    attr as u32,
                    (&raw const value).cast(),
                    size_of_val(&value) as u32,
                );
            }
        }
        0
    }
    unsafe {
        EnumThreadWindows(GetCurrentThreadId(), Some(style), 0);
    }
}
