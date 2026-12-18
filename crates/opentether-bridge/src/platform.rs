//! Host-side OS integration: folder picker and opening files/folders in the system shell.
//! Windows is the primary target; other platforms fall back gracefully.

use std::path::Path;

/// Native folder picker (Windows PowerShell FolderBrowserDialog; zenity on Linux if present).
pub fn pick_folder(start: &str) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let start_escaped = start.replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms;\
             $d=New-Object System.Windows.Forms.FolderBrowserDialog;\
             $d.SelectedPath='{start_escaped}';$d.ShowNewFolderButton=$true;\
             if($d.ShowDialog() -eq 'OK'){{$d.SelectedPath}}"
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-STA", "-Command", &script])
            .creation_flags(NO_WINDOW)
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return if text.is_empty() { None } else { Some(text) };
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(out) = std::process::Command::new("zenity")
            .args(["--file-selection", "--directory", &format!("--filename={start}/")])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !text.is_empty() {
                return Some(text);
            }
        }
        None
    }
}

/// Open a folder or file with the user's default application.
pub fn open_path(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let status = std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(path)
            .creation_flags(NO_WINDOW)
            .status()
            .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("could not open {}", path.display()))
        }
    }
    #[cfg(target_os = "macos")]
    {
        let status = std::process::Command::new("open")
            .arg(path)
            .status()
            .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("could not open {}", path.display()))
        }
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        let status = std::process::Command::new("xdg-open")
            .arg(path)
            .status()
            .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("could not open {}", path.display()))
        }
    }
}
