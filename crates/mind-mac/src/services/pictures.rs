//! What: This file is responsible for the pictures of the open notes. It adds a picture to the
//! database, and keeps the bytes of each picture that a view showed.
//! Why: a picture can be on the screen in many views and many frames. The database must read its
//! bytes one time, on its own thread, and only when its row comes on the screen.
//! How: one GPUI entity for the app, which the library makes. `image` gives the bytes of a
//! picture when they are loaded. `load` starts the read, and the entity notifies its observers
//! when the bytes come. GPUI decodes the bytes on a background thread
//! when the frame first draws them, and keeps the result.

use std::{collections::HashMap, sync::Arc};

use gpui_kit::{Context, Image, ImageFormat};
use mind_core::{Asset, AssetFormat, AssetsService};
use mind_editor::AssetId;

/// The pictures of the app.
pub struct Pictures {
    /// The files of the database.
    service: AssetsService,
    /// Each picture that a view asked for: its bytes, or `None` while they load, or when the
    /// read failed.
    // shortcut: the bytes of each shown picture stay until Mind quits; drop the pictures of
    // closed notes when a note has many large pictures.
    loaded: HashMap<AssetId, Option<Arc<Image>>>,
}

impl Pictures {
    /// Makes the pictures of the files of `service`.
    pub fn new(service: AssetsService) -> Self {
        Self {
            service,
            loaded: HashMap::new(),
        }
    }

    /// Saves the picture in `bytes` as a new file, and returns its id and size. The service
    /// refuses a file over the size limit and a file that is not a picture.
    pub fn add(&self, bytes: Vec<u8>) -> impl Future<Output = mind_core::Result<Asset>> + use<> {
        self.service.add(bytes)
    }

    /// The bytes of picture `id`: `Some(None)` while they load or when the read failed, and
    /// `None` when no view asked for them yet. Then `load` starts the read.
    pub fn image(&self, id: AssetId) -> Option<Option<Arc<Image>>> {
        self.loaded.get(&id).cloned()
    }

    /// Starts the read of the bytes of picture `id`, when no view asked for them yet. The
    /// entity notifies its observers when they come.
    pub fn load(&mut self, id: AssetId, cx: &mut Context<Self>) {
        if self.loaded.contains_key(&id) {
            return;
        }
        self.loaded.insert(id, None);
        let read = self.service.bytes(id);
        cx.spawn(async move |this, cx| {
            let image = match read.await {
                // The hash of a large file is slow, thus it is not on the UI thread.
                Ok((format, bytes)) => {
                    let format = gpui_format(format);
                    let image = cx
                        .background_executor()
                        .spawn(async move { Arc::new(Image::from_bytes(format, bytes)) });
                    Some(image.await)
                }
                // A read is not a change, thus no alert. The row keeps its pale box.
                Err(error) => {
                    eprintln!("mind: the picture {id:?} did not load: {error}");
                    None
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.loaded.insert(id, image);
                cx.notify();
            });
        })
        .detach();
    }
}

/// The GPUI format of `format`.
fn gpui_format(format: AssetFormat) -> ImageFormat {
    match format {
        AssetFormat::Png => ImageFormat::Png,
        AssetFormat::Jpeg => ImageFormat::Jpeg,
        AssetFormat::Gif => ImageFormat::Gif,
        AssetFormat::Webp => ImageFormat::Webp,
    }
}
