use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};

pub struct RemoteImageCache {
    textures: HashMap<String, TextureHandle>,
    pending_urls: HashSet<String>,
    tx: Sender<(String, ColorImage)>,
    rx: Receiver<(String, ColorImage)>,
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
        }
    }

    pub fn poll(&mut self, ctx: &Context) {
        let mut loaded = false;
        while let Ok((url, color_image)) = self.rx.try_recv() {
            let tex_name = format!("explore_img_{}", self.textures.len());
            let handle = ctx.load_texture(tex_name, color_image, TextureOptions::LINEAR);
            self.pending_urls.remove(&url);
            self.textures.insert(url, handle);
            loaded = true;
        }

        if loaded {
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
                        let client = reqwest::Client::builder()
                            .timeout(Duration::from_secs(6))
                            .build();

                        if let Ok(client) = client {
                            if let Ok(resp) = client.get(&url_owned).send().await {
                                if resp.status().is_success() {
                                    if let Ok(bytes) = resp.bytes().await {
                                        if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                                            let rgba = dyn_img.to_rgba8();
                                            let (w, h) = rgba.dimensions();
                                            let color_image = ColorImage::from_rgba_unmultiplied(
                                                [w as usize, h as usize],
                                                &rgba.into_raw(),
                                            );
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
                        if let Ok(bytes) = std::fs::read(&file_path) {
                            if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                                let rgba = dyn_img.to_rgba8();
                                let (w, h) = rgba.dimensions();
                                let color_image = ColorImage::from_rgba_unmultiplied(
                                    [w as usize, h as usize],
                                    &rgba.into_raw(),
                                );
                                let _ = tx.send((url_owned, color_image));
                            }
                        }
                    }
                });
            }
        }

        self.textures.get(url_str)
    }
}
