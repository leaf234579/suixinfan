pub fn get_text() -> Result<String, String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("打开剪贴板失败: {e}"))?;
    cb.get_text().map_err(|e| format!("读取剪贴板失败: {e}"))
}

pub fn set_text(text: &str) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| format!("打开剪贴板失败: {e}"))?;
    cb.set_text(text.to_string())
        .map_err(|e| format!("写入剪贴板失败: {e}"))
}

/// 按译文语言选择 Windows 语音，并等待播放完成。
#[cfg(target_os = "macos")]
pub use crate::ocr::{set_autostart, speak};

#[cfg(windows)]
pub fn speak(text: &str, language: &str) -> Result<(), String> {
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let script = r#"
        $ErrorActionPreference = 'Stop'
        [Console]::InputEncoding = [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
        Add-Type -AssemblyName System.Speech
        $s = New-Object System.Speech.Synthesis.SpeechSynthesizer
        try {
            $language = $env:TRANILATION_SPEECH_LANG
            $base = ($language -split '-')[0]
            $voices = $s.GetInstalledVoices() | Where-Object { $_.Enabled }
            $voice = $voices | Where-Object { $_.VoiceInfo.Culture.Name -eq $language } | Select-Object -First 1
            if (-not $voice) {
                $voice = $voices | Where-Object { $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq $base } | Select-Object -First 1
            }
            if (-not $voice) { exit 2 }
            $s.SelectVoice($voice.VoiceInfo.Name)
            $s.Speak([Console]::In.ReadToEnd())
        } finally {
            $s.Dispose()
        }
    "#;
    let mut child = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("TRANILATION_SPEECH_LANG", language)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("无法启动 Windows 朗读：{e}"))?;
    let mut input = child.stdin.take().ok_or("无法打开朗读文本输入")?;
    let result = input.write_all(text.as_bytes());
    drop(input);
    let output = child.wait_with_output().map_err(|e| format!("朗读失败：{e}"))?;
    if output.status.code() == Some(2) {
        return Err(format!("请在 Windows 中安装 {language} 语音包"));
    }
    if !output.status.success() {
        return Err(format!("Windows 朗读失败：{}", String::from_utf8_lossy(&output.stderr).trim()));
    }
    result.map_err(|e| format!("无法读取朗读文本：{e}"))
}

/// 开机自启（HKCU Run 注册表项）
#[cfg(windows)]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .map_err(|e| format!("打开注册表失败: {e}"))?;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("获取程序路径失败: {e}"))?;
        let value = format!("\"{}\"", exe.display());
        key.set_value("Translation", &value)
            .map_err(|e| format!("写入注册表失败: {e}"))?;
    } else {
        if let Err(e) = key.delete_value("Translation") {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(format!("关闭开机自启失败：{e}"));
            }
        }
    }
    Ok(())
}
