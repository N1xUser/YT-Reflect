use std::io::Write;
use std::process::{Command, Stdio};

fn pipe(command: &mut Command, text: &str) -> bool {
    let Ok(mut child) = command.stdin(Stdio::piped()).spawn() else {
        return false;
    };
    let written = child
        .stdin
        .take()
        .is_some_and(|mut input| input.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|status| status.success()) && written
}

pub fn write_text(text: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let copied = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        pipe(Command::new("clip").creation_flags(CREATE_NO_WINDOW), text)
    };
    #[cfg(not(target_os = "windows"))]
    let copied = [
        ("wl-copy", &[][..]),
        ("xclip", &["-selection", "clipboard"][..]),
        ("xsel", &["-ib"][..]),
    ]
    .into_iter()
    .any(|(bin, args)| pipe(Command::new(bin).args(args), text));
    copied
        .then_some(())
        .ok_or_else(|| String::from("Could not copy to the clipboard"))
}

pub fn read_text() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let output = Command::new("powershell")
            .args(["-NoProfile", "-Command", "Get-Clipboard -Raw"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(String::from("Could not read clipboard"));
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if text.is_empty() {
            return Err(String::from("Clipboard is empty"));
        }
        Ok(text)
    }

    #[cfg(not(target_os = "windows"))]
    {
        for (bin, args) in [
            ("wl-paste", &["-n"][..]),
            ("xclip", &["-o", "-selection", "clipboard"][..]),
            ("xsel", &["-ob"][..]),
        ] {
            if let Ok(output) = Command::new(bin).args(args).output()
                && output.status.success()
            {
                let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                if !text.is_empty() {
                    return Ok(text);
                }
            }
        }
        Err(String::from(
            "Clipboard is empty or clipboard tool unavailable",
        ))
    }
}
