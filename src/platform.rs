//! Windows 平台细节：管理员提权和窗口样式。

#[cfg(all(windows, not(test)))]
pub fn apply_frame() {
    use windows_sys::Win32::{
        Foundation::HWND,
        Graphics::Dwm::*,
        System::Threading::GetCurrentThreadId,
        UI::{Controls::MARGINS, WindowsAndMessaging::*},
    };
    // CPUI 不暴露 HWND；只处理当前 UI 线程的主窗口，跳过工具窗口。
    unsafe extern "system" fn style(hwnd: HWND, _: isize) -> i32 {
        unsafe {
            if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_APPWINDOW == 0 {
                return 1;
            }
            // 将非客户区延伸 1px，让 DWM 绘制阴影，不恢复系统标题栏。
            let margins = MARGINS {
                cxLeftWidth: 1,
                cxRightWidth: 1,
                cyTopHeight: 1,
                cyBottomHeight: 1,
            };
            DwmExtendFrameIntoClientArea(hwnd, &margins);
            for (attr, value) in [
                (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND),
                (DWMWA_BORDER_COLOR, 0x00e1d5cb), // COLORREF: #cbd5e1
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
