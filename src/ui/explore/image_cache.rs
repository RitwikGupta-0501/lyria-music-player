use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::OnceLock;
use std::time::Duration;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};

/// Maximum GPU texture uploads performed on the UI thread per frame so bursts
/// of finished cover art downloads never stall tab switches or animations.
const MAX_TEXTURE_UPLOADS_PER_FRAME: usize = 2;
/// Maximum pixel edge for cover art uploaded to the GPU texture atlas.
const MAX_COVER_EDGE_PX: u32 = 256;

fn shared_http_client() -> Option<&'static reqwest::Client> {
    static CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(6))
                .build()
                .ok()
        })
        .as_ref()
}

fn decode_image_to_color_image(bytes: &[u8]) -> Option<ColorImage> {
    let dyn_img = image::load_from_memory(bytes).ok()?;
    let dyn_img = if dyn_img.width() > MAX_COVER_EDGE_PX || dyn_img.height() > MAX_COVER_EDGE_PX {
        dyn_img.thumbnail(MAX_COVER_EDGE_PX, MAX_COVER_EDGE_PX)
    } else {
        dyn_img
    };
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        &rgba.into_raw(),
    ))
}

pub struct RemoteImageCache {
    textures: HashMap<String, TextureHandle>,
    pending_urls: HashSet<String>,
    tx: Sender<(String, ColorImage)>,
    rx: Receiver<(String, ColorImage)>,
    last_poll_frame: u64,
}

impl Default for RemoteImageCache {
    fn default() -> Self {
        Self::new()
    }
}

impl RemoteImageCache {
    pub fn clear(&mut self) {
        self.textures.clear();
        self.pending_urls.clear();
        while self.rx.try_recv().is_ok() {}
    }

    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            textures: HashMap::new(),
            pending_urls: HashSet::new(),
            tx,
            rx,
            last_poll_frame: u64::MAX,
        }
    }

    pub fn poll(&mut self, ctx: &Context) {
        let frame_nr = ctx.cumulative_frame_nr();
        if self.last_poll_frame == frame_nr {
            return;
        }
        self.last_poll_frame = frame_nr;

        let mut uploaded = 0usize;
        let mut more_waiting = false;

        while uploaded < MAX_TEXTURE_UPLOADS_PER_FRAME {
            match self.rx.try_recv() {
                Ok((url, color_image)) => {
                    let tex_name = format!("explore_img_{}", self.textures.len());
                    let handle = ctx.load_texture(tex_name, color_image, TextureOptions::LINEAR);
                    self.pending_urls.remove(&url);
                    self.textures.insert(url, handle);
                    uploaded += 1;
                }
                Err(_) => break,
            }
        }

        if uploaded == MAX_TEXTURE_UPLOADS_PER_FRAME {
            more_waiting = true;
        }

        if uploaded > 0 || more_waiting {
            ctx.request_repaint();
        }
    }

    pub fn get_or_request(&mut self, ctx: &Context, url: &str) -> Option<&TextureHandle> {
        self.poll(ctx);

        let url_str = url.trim();
        if url_str.is_empty() {
            return None;
        }

        if !self.textures.contains_key(url_str) && !self.pending_urls.contains(url_str) {
            self.pending_urls.insert(url_str.to_string());
            let url_owned = url_str.to_string();
            let tx = self.tx.clone();

            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    if url_owned.starts_with("http://") || url_owned.starts_with("https://") {
                        if let Some(client) = shared_http_client() {
                            if let Ok(resp) = client.get(&url_owned).send().await {
                                if resp.status().is_success() {
                                    if let Ok(bytes) = resp.bytes().await {
                                        let decoded = tokio::task::spawn_blocking(move || {
                                            decode_image_to_color_image(&bytes)
                                        })
                                        .await
                                        .ok()
                                        .flatten();
                                        if let Some(color_image) = decoded {
                                            let _ = tx.send((url_owned, color_image));
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        let file_path = if let Some(stripped) = url_owned.strip_prefix("asset://localhost/") {
                            stripped.to_string()
                        } else {
                            url_owned.clone()
                        };
                        let decoded = tokio::task::spawn_blocking(move || {
                            let bytes = std::fs::read(&file_path).ok()?;
                            decode_image_to_color_image(&bytes)
                        })
                        .await
                        .ok()
                        .flatten();
                        if let Some(color_image) = decoded {
                            let _ = tx.send((url_owned, color_image));
                        }
                    }
                });
            }
        }

        self.textures.get(url_str)
    }
}
