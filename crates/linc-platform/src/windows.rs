use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap()).join("Linc")
}

pub fn set_launch_at_login(enabled: bool) {
    use windows::Win32::System::Com::*;

    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
        let result = update_login_task(enabled);
        CoUninitialize();
        result.unwrap();
    }
}

fn update_login_task(enabled: bool) -> windows::core::Result<()> {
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
        let domain = String::try_from(service.ConnectedDomain()?).unwrap();
        let user = String::try_from(service.ConnectedUser()?).unwrap();
        let name = BSTR::from(format!("Linc - {domain} - {user}"));
        if !enabled {
            return match root.DeleteTask(&name, 0) {
                Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(()),
                result => result,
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
        let exe = std::env::current_exe().unwrap();
        action.SetPath(&BSTR::from(exe.to_str().unwrap()))?;
        action.SetWorkingDirectory(&BSTR::from(exe.parent().unwrap().to_str().unwrap()))?;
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
