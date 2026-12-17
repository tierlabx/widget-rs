use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 过滤待朗读文本，仅保留常规语言字符与空格，避免命令注入
fn sanitize_speech_text(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '\''))
        .take(80)
        .collect()
}

/// 在后台静默调用 Windows 原生 SpeechSynthesizer 朗读单词（零常驻内存、无黑框）
pub fn speak_word_async(word: String) {
    let text = sanitize_speech_text(&word);
    if text.trim().is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let script = "Add-Type -AssemblyName System.Speech; \
            $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
            $s.Rate = 0; \
            $s.Speak($env:WIDGET_SPEAK_TEXT); \
            $s.Dispose()";
        let _ = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .env("WIDGET_SPEAK_TEXT", &text)
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    });
}
