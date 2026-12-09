use souvlaki::{MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

pub struct OSMediaControls {
    controls: Mutex<Option<MediaControls>>,
    attached: AtomicBool,
}

impl OSMediaControls {
    pub fn new(hwnd: Option<isize>) -> Self {
        #[cfg(target_os = "windows")]
        let platform_hwnd = match hwnd {
            Some(h) if h != 0 => Some(h as *mut std::ffi::c_void),
            _ => {
                // souvlaki::MediaControls::new panics on Windows when hwnd is None.
                tracing::warn!("Skipping Windows SMTC initialization: missing HWND");
                return Self {
                    controls: Mutex::new(None),
                    attached: AtomicBool::new(false),
                };
            }
        };

        #[cfg(not(target_os = "windows"))]
        let platform_hwnd = {
            let _ = hwnd;
            None
        };

        let config = PlatformConfig {
            dbus_name: "lyria",
            display_name: "Lyria",
            hwnd: platform_hwnd,
        };

        let controls = match MediaControls::new(config) {
            Ok(c) => Some(c),
            Err(e) => {
                tracing::warn!("Failed to initialize OS media controls: {:?}", e);
                None
            }
        };

        Self {
            controls: Mutex::new(controls),
            attached: AtomicBool::new(false),
        }
    }

    pub fn is_attached(&self) -> bool {
        self.attached.load(Ordering::Acquire)
    }

    pub fn attach<F>(&self, handler: F) -> Result<(), String>
    where
        F: Fn(souvlaki::MediaControlEvent) + Send + 'static,
    {
        let mut lock = self
            .controls
            .lock()
            .map_err(|_| "OSMediaControls mutex poisoned".to_string())?;
        let Some(ref mut controls) = *lock else {
            return Err("OS media controls unavailable".to_string());
        };
        match controls.attach(handler) {
            Ok(()) => {
                self.attached.store(true, Ordering::Release);
                Ok(())
            }
            Err(e) => {
                let msg = format!("Failed to attach OS media controls: {:?}", e);
                tracing::warn!("{msg}");
                Err(msg)
            }
        }
    }

    pub fn set_metadata(
        &self,
        title: &str,
        artist: Option<&str>,
        album: Option<&str>,
        duration: Option<Duration>,
    ) {
        if !self.is_attached() {
            return;
        }
        if let Ok(mut lock) = self.controls.lock() {
            if let Some(ref mut controls) = *lock {
                let _ = controls.set_metadata(MediaMetadata {
                    title: Some(title),
                    album,
                    artist,
                    cover_url: None,
                    duration,
                });
            }
        }
    }

    pub fn update_metadata(
        &self,
        title: &str,
        artist: &str,
        album: &str,
        duration: Option<Duration>,
    ) {
        self.set_metadata(title, Some(artist), Some(album), duration);
    }

    pub fn set_playback(&self, is_playing: bool, position_ms: Option<u64>) {
        if !self.is_attached() {
            return;
        }
        if let Ok(mut lock) = self.controls.lock() {
            if let Some(ref mut controls) = *lock {
                let progress =
                    position_ms.map(|ms| souvlaki::MediaPosition(Duration::from_millis(ms)));
                let playback = if is_playing {
                    MediaPlayback::Playing { progress }
                } else {
                    MediaPlayback::Paused { progress }
                };
                let _ = controls.set_playback(playback);
            }
        }
    }

    pub fn set_stopped(&self) {
        if !self.is_attached() {
            return;
        }
        if let Ok(mut lock) = self.controls.lock() {
            if let Some(ref mut controls) = *lock {
                let _ = controls.set_playback(MediaPlayback::Stopped);
            }
        }
    }

    pub fn set_playback_status(&self, is_playing: bool) {
        self.set_playback(is_playing, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_media_controls_new_none_does_not_panic() {
        let mc = OSMediaControls::new(None);
        assert!(!mc.is_attached());
        mc.update_metadata("Track", "Artist", "Album", Some(Duration::from_secs(120)));
        mc.set_playback(true, Some(5000));
        mc.set_stopped();
    }
}
