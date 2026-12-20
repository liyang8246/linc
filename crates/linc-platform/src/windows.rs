use anyhow::{Context, Result};
use std::path::PathBuf;

pub fn config_dir() -> Result<PathBuf> {
    let dir = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .context("APPDATA must be an absolute path")?;
    Ok(dir.join("Linc"))
}

pub fn report_error(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_OK, MessageBoxW};
    let text: Vec<_> = message.encode_utf16().chain([0]).collect();
    unsafe {
        if MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            windows_sys::w!("Linc"),
            MB_OK,
        ) == 0
        {
            eprintln!("Linc: {message}");
        }
    }
}

pub fn set_launch_at_login(enabled: bool) -> Result<()> {
    use windows::Win32::System::Com::*;

    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = update_login_task(enabled);
        CoUninitialize();
        result
    }
}

fn update_login_task(enabled: bool) -> Result<()> {
    use windows::{
        Win32::{
            Foundation::{ERROR_FILE_NOT_FOUND, VARIANT_FALSE},
            System::{Com::*, TaskScheduler::*, Variant::VARIANT},
        },
        core::{BSTR, Interface},
    };

    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let empty = VARIANT::default();
        service.Connect(&empty, &empty, &empty, &empty)?;
        let root = service.GetFolder(&BSTR::from("\\"))?;
        let domain = String::try_from(service.ConnectedDomain()?)?;
        let user = String::try_from(service.ConnectedUser()?)?;
        let name = BSTR::from(format!("Linc - {domain} - {user}"));
        if !enabled {
            return match root.DeleteTask(&name, 0) {
                Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(()),
                result => Ok(result?),
            };
        }

        let account = BSTR::from(format!("{domain}\\{user}"));
        let task = service.NewTask(0)?;
        let principal = task.Principal()?;
        principal.SetUserId(&account)?;
        principal.SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN)?;
        principal.SetRunLevel(TASK_RUNLEVEL_HIGHEST)?;
        let trigger: ILogonTrigger = task.Triggers()?.Create(TASK_TRIGGER_LOGON)?.cast()?;
        trigger.SetUserId(&account)?;
        let settings = task.Settings()?;
        settings.SetDisallowStartIfOnBatteries(VARIANT_FALSE)?;
        settings.SetStopIfGoingOnBatteries(VARIANT_FALSE)?;
        settings.SetExecutionTimeLimit(&BSTR::from("PT0S"))?;
        let action: IExecAction = task.Actions()?.Create(TASK_ACTION_EXEC)?.cast()?;
        let exe = std::env::current_exe()?;
        let dir = exe.parent().context("missing executable directory")?;
        action.SetPath(&BSTR::from(
            exe.to_str().context("invalid executable path")?,
        ))?;
        action.SetWorkingDirectory(&BSTR::from(
            dir.to_str().context("invalid executable directory")?,
        ))?;
        root.RegisterTaskDefinition(
            &name,
            &task,
            TASK_CREATE_OR_UPDATE.0,
            &VARIANT::from(account),
            &empty,
            TASK_LOGON_INTERACTIVE_TOKEN,
            &empty,
        )?;
        Ok(())
    }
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
