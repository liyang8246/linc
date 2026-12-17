//! Windows 平台细节：管理员提权。放在应用入口层，不搅进界面逻辑。

/// 自己拉起一个提升权限的副本并退出当前进程（wintun 需要管理员）。
/// 用户取消 UAC 时直接退出，与官方 EasyTier GUI 的行为一致。
pub fn ensure_elevated() {
    #[cfg(all(windows, not(test)))]
    unsafe {
        use std::os::windows::ffi::OsStrExt as _;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::Security::{
            TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation, GetTokenInformation,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) != 0 {
            let mut elevation = TOKEN_ELEVATION {
                TokenIsElevated: 0,
            };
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
