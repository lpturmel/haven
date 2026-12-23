//! Native Finder icons and file images, decoded off the main thread.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use haven_core::Entry;
use haven_ui::{
    App, AppContext, Asset, ElementId, Entity, Global, Image, ImageCacheError, ImageFormat,
    ImageSource, ImgResourceLoader, RenderImage, Resource,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum IconSize {
    /// 16–20pt rows.
    Small,
    /// Grid tiles and start page.
    Large,
    /// The preview pane.
    Preview,
}

impl IconSize {
    fn px(self) -> f64 {
        match self {
            IconSize::Small => 64.0,
            IconSize::Large => 256.0,
            IconSize::Preview => 1024.0,
        }
    }
}

/// Keep native paths intact, and compare timestamps directly. Only real
/// file images need a version. Ordinary icons never format a timestamp.
#[derive(Clone, Debug, Hash, Eq, PartialEq)]
struct FileKey {
    path: Arc<Path>,
    version: Option<(u64, Option<SystemTime>)>,
}

#[derive(Default)]
struct Icons {
    // A present None reserves an in-flight request and caches a negative
    // result. This lets a warm lookup use a borrowed key and a single probe.
    types: HashMap<Arc<str>, Option<ImageSource>>,
    paths: HashMap<Arc<Path>, Option<ImageSource>>,
    thumbnails: HashMap<FileKey, Option<ImageSource>>,
}

#[derive(Default)]
pub struct IconCache {
    home: PathBuf,
    icons: [Icons; 3],
    thumbs: VecDeque<((FileKey, IconSize), usize)>,
    thumb_bytes: usize,
    files: FileImages,
}

/// Decoded per-file thumbnail bytes. Atlas space is reclaimed separately by
/// drop_image after each window has finished using its previous frame.
const THUMB_BUDGET: usize = 192 * 1024 * 1024;
/// Budget charged for a cached "no thumbnail" entry.
const FAILED_ENTRY_COST: usize = 4096;

/// What the background job produced.
enum Loaded {
    /// A shared type/path icon: gpui decodes and caches it by content.
    Encoded(Arc<Image>),
    /// A per-file thumbnail decoded here, so its atlas tile can be freed
    /// with `drop_image` on eviction (gpui's own asset cache can't: a
    /// re-decode gets a new id and orphans the old tile).
    Decoded(Arc<RenderImage>, usize),
}

/// PNG -> gpui's BGRA frame.
fn decode_png(png: &[u8]) -> Option<(Arc<RenderImage>, usize)> {
    let mut rgba = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let bytes = rgba.len();
    let frame = image::Frame::new(rgba);
    Some((
        Arc::new(RenderImage::new(smallvec::smallvec![frame])),
        bytes,
    ))
}

impl Global for IconCache {}

#[cfg(test)]
pub fn active_file_images(cx: &App) -> usize {
    cx.global::<IconCache>()
        .files
        .slots
        .values()
        .filter(|s| s.users > 0)
        .count()
}

// Full-resolution grid and preview images used to live indefinitely in the
// generic asset cache. All windows now share their decodes. A frame holding
// an image always takes precedence over this soft resident-byte budget.
const FILE_IMAGE_BUDGET: usize = 128 * 1024 * 1024;
const MAX_DECODES: usize = 4;
const MAX_FILE_IMAGES: usize = 512;
type Decoded = Result<Arc<RenderImage>, ImageCacheError>;

#[derive(Default)]
struct FileSlot {
    users: usize,
    image: Option<Decoded>,
    bytes: usize,
}

#[derive(Default)]
struct FileImages {
    slots: HashMap<FileKey, FileSlot>,
    waiting: VecDeque<FileKey>,
    idle: VecDeque<FileKey>,
    decoding: usize,
    bytes: usize,
}

impl FileImages {
    fn retain(&mut self, key: &FileKey) {
        let slot = self.slots.entry(key.clone()).or_insert_with(|| {
            self.waiting.push_back(key.clone());
            FileSlot::default()
        });
        if slot.users == 0 && slot.image.is_some() {
            self.idle.retain(|old| old != key);
        }
        slot.users += 1;
    }

    fn release(&mut self, key: &FileKey) {
        let slot = self.slots.get_mut(key).expect("file image lease");
        slot.users -= 1;
        if slot.users != 0 {
            return;
        }
        if slot.image.is_some() {
            self.idle.push_back(key.clone());
        } else if let Some(i) = self.waiting.iter().position(|queued| queued == key) {
            // Fast scrolling can retire a row before its turn to decode.
            self.waiting.remove(i);
            self.slots.remove(key);
        }
        // A running decode stays shareable until its completion.
    }

    fn next_load(&mut self) -> Option<FileKey> {
        if self.decoding >= MAX_DECODES {
            return None;
        }
        let key = self.waiting.pop_front()?;
        self.decoding += 1;
        Some(key)
    }

    fn finish(&mut self, key: FileKey, result: Decoded) -> bool {
        self.decoding -= 1;
        let slot = self.slots.get_mut(&key).expect("in-flight file image");
        slot.bytes = result.as_ref().map_or(FAILED_ENTRY_COST, |data| {
            (0..data.frame_count())
                .filter_map(|i| data.as_bytes(i))
                .map(<[u8]>::len)
                .sum()
        });
        self.bytes += slot.bytes;
        slot.image = Some(result);
        if slot.users == 0 {
            self.idle.push_back(key);
            return false;
        }
        true
    }

    fn trim(&mut self, budget: usize) -> Vec<Arc<RenderImage>> {
        let mut retired = Vec::new();
        while self.bytes > budget || self.slots.len() > MAX_FILE_IMAGES {
            let Some(key) = self.idle.pop_front() else {
                // The visible working set alone may exceed the budget.
                break;
            };
            let slot = self.slots.remove(&key).expect("idle file image");
            debug_assert_eq!(slot.users, 0);
            self.bytes -= slot.bytes;
            if let Some(Ok(image)) = slot.image {
                retired.push(image);
            }
        }
        retired
    }
}

fn trim_file_images(cx: &mut App) {
    let retired = cx.global_mut::<IconCache>().files.trim(FILE_IMAGE_BUDGET);
    for image in retired {
        // The lease outlives the frame. Metal fences reuse of each tile
        // until all earlier commands on its window's queue have completed.
        cx.drop_image(image, None);
    }
}

fn load_file_images(cx: &mut App) {
    while let Some(key) = cx.global_mut::<IconCache>().files.next_load() {
        // Use the same full-resolution decoders, SVG scale and GIF/WebP frames
        // as img(path), bypassing only the generic cache's unbounded retention.
        let load = ImgResourceLoader::load(Resource::Path(key.path.clone()), cx);
        let task = cx.background_executor().spawn(load);
        cx.spawn(async move |cx| {
            let result = task.await.and_then(|data| {
                if data.frame_count() == 0 {
                    Err(ImageCacheError::Asset("Image contains no frames".into()))
                } else {
                    Ok(data)
                }
            });
            let _ = cx.update(|cx| {
                let visible = cx.global_mut::<IconCache>().files.finish(key, result);
                trim_file_images(cx);
                if visible {
                    cx.refresh_windows();
                }
                load_file_images(cx);
            });
        })
        .detach();
    }
}

/// Each element's lease is retained with the rendered frame, including
/// during paint replay. Its release callback runs after the old frame drops.
/// The path identifies the element and the directory snapshot versions it
/// without doing a filesystem lookup during layout or paint.
pub fn file_image(entry: &Entry) -> ImageSource {
    let key = FileKey {
        path: Arc::from(entry.path.as_path()),
        version: Some((entry.size, entry.modified)),
    };
    ImageSource::Custom(Arc::new(move |window, cx| {
        window.with_global_id(ElementId::Path(key.path.clone()), |id, window| {
            window.with_element_state(id, |lease: Option<Entity<FileKey>>, _| {
                let lease = lease.filter(|pin| pin.read(cx) == &key).unwrap_or_else(|| {
                    let pin = cx.new(|_| key.clone());
                    cx.global_mut::<IconCache>().files.retain(&key);
                    cx.observe_release(&pin, |key, cx| {
                        cx.global_mut::<IconCache>().files.release(key);
                        trim_file_images(cx);
                    })
                    .detach();
                    load_file_images(cx);
                    pin
                });
                let image = cx.global::<IconCache>().files.slots[&key].image.clone();
                (image, lease)
            })
        })
    }))
}

enum Request {
    Type(Arc<str>),
    Path(Arc<Path>),
    Thumb(FileKey),
}

impl Request {
    fn load(&self, px: f64) -> Option<Loaded> {
        let png = match self {
            Self::Type(name) => haven_macos::type_icon_png(name, px)?,
            Self::Path(path) => haven_macos::file_icon_png(path, px)?,
            Self::Thumb(key) => {
                let png = haven_macos::image_thumbnail_png(&key.path, px as u32)
                    .or_else(|| haven_macos::file_icon_png(&key.path, px))?;
                let (img, bytes) = decode_png(&png)?;
                return Some(Loaded::Decoded(img, bytes));
            }
        };
        Some(Loaded::Encoded(Arc::new(Image::from_bytes(
            ImageFormat::Png,
            png,
        ))))
    }
}

impl Icons {
    fn store(&mut self, request: &Request, image: Option<ImageSource>) {
        match request {
            Request::Type(name) => self.types.insert(name.clone(), image),
            Request::Path(path) => self.paths.insert(path.clone(), image),
            Request::Thumb(key) => self.thumbnails.insert(key.clone(), image),
        };
    }
}

impl IconCache {
    pub fn init(cx: &mut App) {
        cx.set_global(IconCache {
            home: haven_core::home_dir(),
            ..Self::default()
        });
    }

    /// Return a cached hit (including a pending or failed lookup), or the
    /// owned request needed by the background worker on a miss.
    fn lookup(
        &self,
        path: &Path,
        is_dir: bool,
        is_package: bool,
        ext: &str,
        size: IconSize,
        entry: Option<&Entry>,
    ) -> Result<Option<ImageSource>, Request> {
        let icons = &self.icons[size as usize];
        if !is_dir && haven_core::kind::is_native_image_ext(ext) {
            let key = FileKey {
                path: Arc::from(path),
                version: entry.map(|e| (e.size, e.modified)),
            };
            return icons
                .thumbnails
                .get(&key)
                .cloned()
                .ok_or(Request::Thumb(key));
        }
        let special = is_dir
            && (path.parent() == Some(self.home.as_path())
                || path == self.home
                || path == Path::new("/")
                || path.parent() == Some(Path::new("/Volumes"))
                || path == Path::new("/Applications"));
        if special || is_package || matches!(ext, "icns" | "app") {
            return icons
                .paths
                .get(path)
                .cloned()
                .ok_or_else(|| Request::Path(path.into()));
        }
        let name = if is_dir {
            "public.folder"
        } else if ext.is_empty() {
            "public.data"
        } else {
            ext
        };
        icons
            .types
            .get(name)
            .cloned()
            .ok_or_else(|| Request::Type(name.into()))
    }

    fn finish(
        &mut self,
        request: Request,
        size: IconSize,
        loaded: Option<Loaded>,
    ) -> Vec<Arc<RenderImage>> {
        let (source, cost) = match loaded {
            None => (None, FAILED_ENTRY_COST),
            Some(Loaded::Encoded(img)) => (Some(ImageSource::Image(img)), 0),
            Some(Loaded::Decoded(img, bytes)) => (Some(ImageSource::Render(img)), bytes),
        };
        self.icons[size as usize].store(&request, source);
        let mut evicted = Vec::new();
        if let Request::Thumb(key) = request {
            self.thumbs.push_back(((key, size), cost));
            self.thumb_bytes += cost;
            // Negative results must trigger eviction too. Otherwise a stream
            // of unreadable files keeps every failed entry in memory forever.
            while self.thumb_bytes > THUMB_BUDGET && self.thumbs.len() > 1 {
                let Some(((old, old_size), old_bytes)) = self.thumbs.pop_front() else {
                    break;
                };
                self.thumb_bytes -= old_bytes;
                if let Some(Some(ImageSource::Render(image))) =
                    self.icons[old_size as usize].thumbnails.remove(&old)
                {
                    evicted.push(image);
                }
            }
        }
        evicted
    }
}

pub fn entry_icon(entry: &Entry, size: IconSize, cx: &mut App) -> Option<ImageSource> {
    icon(
        &entry.path,
        entry.is_dir,
        entry.is_package,
        &entry.ext,
        size,
        Some(entry),
        cx,
    )
}

pub fn path_icon(
    path: &Path,
    is_dir: bool,
    is_package: bool,
    ext: &str,
    size: IconSize,
    cx: &mut App,
) -> Option<ImageSource> {
    icon(path, is_dir, is_package, ext, size, None, cx)
}

fn icon(
    path: &Path,
    is_dir: bool,
    is_package: bool,
    ext: &str,
    size: IconSize,
    entry: Option<&Entry>,
    cx: &mut App,
) -> Option<ImageSource> {
    let request = match cx
        .global::<IconCache>()
        .lookup(path, is_dir, is_package, ext, size, entry)
    {
        Ok(hit) => return hit,
        Err(request) => request,
    };
    cx.global_mut::<IconCache>().icons[size as usize].store(&request, None);
    let task = cx.background_executor().spawn(async move {
        let loaded = request.load(size.px());
        (request, loaded)
    });
    cx.spawn(async move |cx| {
        let (request, loaded) = task.await;
        let _ = cx.update(|cx| {
            let evicted = cx.global_mut::<IconCache>().finish(request, size, loaded);
            for image in evicted {
                cx.drop_image(image, None);
            }
            cx.refresh_windows();
        });
    })
    .detach();
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(i: u64) -> FileKey {
        FileKey {
            path: Path::new("image.png").into(),
            version: Some((i, None)),
        }
    }

    #[test]
    fn visible_and_running_images_are_not_evicted_or_requested_twice() {
        let mut files = FileImages::default();
        let key = version(1);
        files.retain(&key);
        assert_eq!(files.next_load(), Some(key.clone()));
        files.release(&key);
        files.retain(&key);
        files.retain(&key);
        assert!(files.next_load().is_none());
        let frame = || image::Frame::new(image::RgbaImage::new(3, 2));
        let image = Arc::new(RenderImage::new(smallvec::smallvec![frame(), frame()]));
        assert!(files.finish(key.clone(), Ok(image.clone())));
        assert_eq!(files.bytes, 48);
        files.release(&key);
        assert!(files.trim(0).is_empty());
        files.release(&key);
        files.retain(&key);
        assert!(files.next_load().is_none());
        assert!(files.trim(0).is_empty());
        files.release(&key);
        let retired = files.trim(47);
        assert_eq!(retired.len(), 1);
        assert!(Arc::ptr_eq(&retired[0], &image));
        assert_eq!(files.bytes, 0);
    }

    #[test]
    fn fast_scrolling_skips_queued_files_and_limits_parallel_decodes() {
        let mut files = FileImages::default();
        for i in 0..MAX_DECODES + 2 {
            files.retain(&version(i as u64));
        }
        for i in 0..MAX_DECODES {
            assert_eq!(files.next_load(), Some(version(i as u64)));
        }
        assert!(files.next_load().is_none());
        files.release(&version(MAX_DECODES as u64));
        files.release(&version(0));
        let failed = Err(ImageCacheError::Asset("invalid".into()));
        assert!(!files.finish(version(0), failed));
        assert_eq!(files.next_load(), Some(version(MAX_DECODES as u64 + 1)));
        assert_eq!(files.bytes, FAILED_ENTRY_COST);
        files.trim(0);
        assert_eq!(files.slots.len(), MAX_DECODES);
    }

    #[cfg(unix)]
    #[haven_ui::test]
    async fn image_links_to_special_files_are_rejected(cx: &mut haven_ui::TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("device.png");
        std::os::unix::fs::symlink("/dev/null", &path).unwrap();
        let load = cx.update(|cx| {
            let job = ImgResourceLoader::load(Resource::Path(path.into()), cx);
            cx.background_executor().spawn(job)
        });
        assert!(
            matches!(load.await, Err(ImageCacheError::Io(e)) if e.kind() == std::io::ErrorKind::InvalidInput)
        );
    }

    #[haven_ui::test]
    async fn a_file_stays_pinned_until_its_last_frame_is_replaced(
        cx: &mut haven_ui::TestAppContext,
    ) {
        use haven_ui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, img, px};
        struct Pane(Option<Entry>);
        impl Render for Pane {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().size_full().children(
                    self.0
                        .as_ref()
                        .map(|entry| img(file_image(entry)).size(px(16.))),
                )
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tile.png");
        image::RgbaImage::new(3, 2).save(&path).unwrap();
        let entry = Entry::from_path(&path).unwrap();
        cx.update(IconCache::init);
        let (pane, cx) = cx.add_window_view(|_, _| Pane(Some(entry)));
        cx.run_until_parked();
        cx.update(|_, cx| {
            let files = &mut cx.global_mut::<IconCache>().files;
            assert_eq!(files.bytes, 24);
            assert!(files.trim(0).is_empty());
        });
        pane.update(cx, |pane, cx| {
            pane.0 = None;
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        cx.update(|_, cx| {
            let files = &mut cx.global_mut::<IconCache>().files;
            assert_eq!(files.trim(0).len(), 1);
            assert!(files.slots.is_empty());
        });
    }

    #[test]
    fn borrowed_type_hits_share_pending_requests_but_keep_sizes_distinct() {
        let mut cache = IconCache::default();
        let find = |cache: &IconCache, path: &str, size| {
            cache.lookup(Path::new(path), false, false, "rs", size, None)
        };
        let request = find(&cache, "first.rs", IconSize::Small).err().unwrap();
        assert!(matches!(&request, Request::Type(name) if name.as_ref() == "rs"));
        cache.icons[IconSize::Small as usize].store(&request, None);
        assert!(matches!(
            find(&cache, "other.rs", IconSize::Small),
            Ok(None)
        ));
        assert!(find(&cache, "first.rs", IconSize::Large).is_err());
    }

    #[test]
    fn failed_thumbnails_enforce_the_budget_and_release_old_frames() {
        let mut cache = IconCache::default();
        let key = |name: &str| FileKey {
            path: Path::new(name).into(),
            version: None,
        };
        let image = Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
            image::RgbaImage::new(1, 1)
        )]));
        cache.finish(
            Request::Thumb(key("photo.heic")),
            IconSize::Preview,
            Some(Loaded::Decoded(image.clone(), THUMB_BUDGET)),
        );
        let evicted = cache.finish(Request::Thumb(key("bad.heic")), IconSize::Small, None);
        assert_eq!(evicted.len(), 1);
        assert!(Arc::ptr_eq(&image, &evicted[0]));
        assert_eq!(cache.thumb_bytes, FAILED_ENTRY_COST);
        assert!(
            cache.icons[IconSize::Preview as usize]
                .thumbnails
                .is_empty()
        );
        assert!(matches!(
            cache.lookup(
                Path::new("bad.heic"),
                false,
                false,
                "heic",
                IconSize::Small,
                None
            ),
            Ok(None)
        ));
    }

    #[test]
    fn decoded_thumbnails_are_bgra() {
        let mut png = Vec::new();
        let red = image::RgbaImage::from_pixel(2, 1, image::Rgba([255, 0, 0, 255]));
        red.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let (img, bytes) = decode_png(&png).expect("decodes");
        assert_eq!(bytes, 2 * 4);
        let frame = img.as_bytes(0).unwrap();
        assert_eq!(&frame[..4], &[0, 0, 255, 255]); // B, G, R, A
        assert!(decode_png(b"not a png").is_none());
    }
}
