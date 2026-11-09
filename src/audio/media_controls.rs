use souvlaki::{MediaControls, MediaMetadata, PlatformConfig, MediaPlayback};
use std::sync::Mutex;
use std::time::Duration;

pub struct OSMediaControls {
    controls: Mutex<Option<MediaControls>>,
}

impl OSMediaControls {
    pub fn new(hwnd: Option<*mut std::ffi::c_void>) -> Self {
        let config = PlatformConfig {
            dbus_name: "lyria",
            display_name: "Lyria",
            hwnd,
        };

        let controls = MediaControls::new(config);
        Self {
            controls: Mutex::new(controls.ok()),
        }
    }

    pub fn attach<F>(&self, handler: F)
    where
        F: Fn(souvlaki::MediaControlEvent) + Send + 'static,
    {
        if let Ok(mut lock) = self.controls.lock() {
            if let Some(ref mut controls) = *lock {
                let _ = controls.attach(handler);
            }
        }
    }

    pub fn set_metadata(&self, title: &str, artist: Option<&str>, album: Option<&str>, duration: Option<Duration>) {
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

    pub fn update_metadata(&self, title: &str, artist: &str, album: &str, duration: Option<Duration>) {
        self.set_metadata(title, Some(artist), Some(album), duration);
    }

    pub fn set_playback(&self, is_playing: bool, position_ms: Option<u64>) {
        if let Ok(mut lock) = self.controls.lock() {
            if let Some(ref mut controls) = *lock {
                let progress = position_ms.map(|ms| souvlaki::MediaPosition(Duration::from_millis(ms)));
                let playback = if is_playing {
                    MediaPlayback::Playing { progress }
                } else {
                    MediaPlayback::Paused { progress }
                };
                let _ = controls.set_playback(playback);
            }
        }
    }

    pub fn set_playback_status(&self, is_playing: bool) {
        self.set_playback(is_playing, None);
    }
}
