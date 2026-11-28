use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

const NOTIFICATION_WAV: &[u8] = include_bytes!("../resources/notification.wav");
static SOUND_PATH: OnceLock<PathBuf> = OnceLock::new();

fn sound_path() -> &'static PathBuf {
    SOUND_PATH.get_or_init(|| {
        let path = std::env::temp_dir().join(format!("jarvis-notification-{}.wav", std::process::id()));
        if fs::write(&path, NOTIFICATION_WAV).is_err() {
            eprintln!("[jarvis] could not stage notification sound");
        }
        path
    })
}

/// Play the bundled chime without blocking the scheduler thread.
pub fn play_notification() {
    let path = sound_path();

    #[cfg(target_os = "macos")]
    {
        if Command::new("afplay").arg(path).spawn().is_err() {
            eprintln!("[jarvis] afplay is unavailable for notification sound");
        }
    }

    #[cfg(target_os = "windows")]
    {
        let escaped = path.to_string_lossy().replace('\'', "''");
        let script = format!(
            "$player = New-Object System.Media.SoundPlayer '{}'; $player.PlaySync()",
            escaped
        );
        if Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .spawn()
            .is_err()
        {
            eprintln!("[jarvis] PowerShell is unavailable for notification sound");
        }
    }

    #[cfg(target_os = "linux")]
    {
        if Command::new("paplay").arg(path).spawn().is_err()
            && Command::new("aplay").arg(path).spawn().is_err()
        {
            eprintln!("[jarvis] no audio player found for notification sound");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::NOTIFICATION_WAV;

    #[test]
    fn bundled_sound_is_a_nonempty_wav() {
        assert!(NOTIFICATION_WAV.len() > 44);
        assert_eq!(&NOTIFICATION_WAV[..4], b"RIFF");
        assert_eq!(&NOTIFICATION_WAV[8..12], b"WAVE");
    }
}
