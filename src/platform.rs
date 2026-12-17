//! Windows 平台细节：管理员提权和窗口样式。

/// 自己拉起一个提升权限的副本并退出当前进程（wintun 需要管理员）。
/// 用户取消 UAC 时直接退出，与官方 EasyTier GUI 的行为一致。
pub fn ensure_elevated() {
    #[cfg(all(windows, not(test)))]
    unsafe {
        use std::os::windows::ffi::OsStrExt as _;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::Security::{
            GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) != 0 {
            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut size = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                (&raw mut elevation).cast(),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut size,
            ) != 0;
            CloseHandle(token);
            if ok && elevation.TokenIsElevated != 0 {
                return;
            }
        }

        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let exe: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
        let operation: Vec<u16> = "runas".encode_utf16().chain([0]).collect();
        let result = ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            exe.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
        std::process::exit(if result as isize > 32 { 0 } else { 1 });
    }
}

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
