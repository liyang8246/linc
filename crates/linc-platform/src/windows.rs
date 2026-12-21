use crate::{Native, Platform};
use anyhow::{Context, Result};
use std::{ffi::OsStr, io, process::Command};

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

impl Platform for Native {
    fn set_launch_at_login(enabled: bool) -> Result<()> {
        use windows::Win32::System::Com::*;

        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let result = update_login_task(enabled);
            CoUninitialize();
            result
        }
    }

    fn open(target: &OsStr) -> io::Result<()> {
        Command::new("rundll32.exe")
            .arg("url.dll,FileProtocolHandler")
            .arg(target)
            .spawn()
            .map(|_| ())
    }

    fn apply_frame([r, g, b]: [u8; 3]) {
        use windows_sys::Win32::{
            Foundation::HWND,
            Graphics::Dwm::*,
            System::Threading::GetCurrentThreadId,
            UI::{Controls::MARGINS, WindowsAndMessaging::*},
        };
        unsafe extern "system" fn style(hwnd: HWND, border: isize) -> i32 {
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
                    (DWMWA_BORDER_COLOR, border as i32),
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
            let border = u32::from_le_bytes([r, g, b, 0]);
            EnumThreadWindows(GetCurrentThreadId(), Some(style), border as isize);
        }
    }
}
