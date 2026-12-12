use std::process::Command;

pub fn read_text() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let output = Command::new("powershell")
            .args(["-NoProfile", "-Command", "Get-Clipboard -Raw"])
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
