use crate::{
    AtlasKey, AtlasTextureId, AtlasTextureKind, AtlasTile, Bounds, DevicePixels, PlatformAtlas,
    Point, Size, platform::AtlasTextureList,
};
use anyhow::{Context as _, Result};
use collections::FxHashMap;
use derive_more::{Deref, DerefMut};
use etagere::{AtlasAllocator, BucketedAtlasAllocator};
use metal::Device;
use parking_lot::Mutex;
use std::borrow::Cow;

pub(crate) struct MetalAtlas(Mutex<MetalAtlasState>);

impl MetalAtlas {
    pub(crate) fn new(device: Device) -> Self {
        MetalAtlas(Mutex::new(MetalAtlasState {
            device: AssertSend(device),
            monochrome_textures: Default::default(),
            polychrome_textures: Default::default(),
            tiles_by_key: Default::default(),
            retired: Vec::new(),
        }))
    }

    pub(crate) fn metal_texture(&self, id: AtlasTextureId) -> metal::Texture {
        self.0.lock().texture(id).metal_texture.clone()
    }

    // HAVEN PATCH: Metal can still be sampling a tile after CPU eviction.
    // Transfer its allocation to a command completion on this window's queue.
    pub(super) fn take_retired(&self) -> Vec<AtlasTile> {
        std::mem::take(&mut self.0.lock().retired)
    }

    pub(super) fn reclaim(&self, tiles: Vec<AtlasTile>) {
        let mut lock = self.0.lock();
        for tile in tiles {
            let id = tile.texture_id;
            let textures = match id.kind {
                AtlasTextureKind::Monochrome => &mut lock.monochrome_textures,
                AtlasTextureKind::Polychrome => &mut lock.polychrome_textures,
            };
            let index = id.index as usize;
            let slot = &mut textures.textures[index];
            let texture = slot.as_mut().expect("retired tiles keep their page alive");
            if texture.release(tile) {
                *slot = None;
                textures.free_list.push(index);
            }
        }
    }
}

struct MetalAtlasState {
    device: AssertSend<Device>,
    monochrome_textures: AtlasTextureList<MetalAtlasTexture>,
    polychrome_textures: AtlasTextureList<MetalAtlasTexture>,
    tiles_by_key: FxHashMap<AtlasKey, AtlasTile>,
    retired: Vec<AtlasTile>,
}

impl PlatformAtlas for MetalAtlas {
    fn get_or_insert_with<'a>(
        &self,
        key: &AtlasKey,
        build: &mut dyn FnMut() -> Result<Option<(Size<DevicePixels>, Cow<'a, [u8]>)>>,
    ) -> Result<Option<AtlasTile>> {
        let mut lock = self.0.lock();
        if let Some(tile) = lock.tiles_by_key.get(key) {
            Ok(Some(tile.clone()))
        } else {
            let Some((size, bytes)) = build()? else {
                return Ok(None);
            };
            let tile = lock
                .allocate(size, key.texture_kind())
                .context("failed to allocate")?;
            let texture = lock.texture(tile.texture_id);
            texture.upload(tile.bounds, &bytes);
            lock.tiles_by_key.insert(key.clone(), tile.clone());
            Ok(Some(tile))
        }
    }

    fn remove(&self, key: &AtlasKey) {
        let mut lock = self.0.lock();
        // HAVEN PATCH: remove the individual key even if it shares a texture.
        // Repeated evictions are a no-op and reloading gets a fresh tile.
        if let Some(tile) = lock.tiles_by_key.remove(key) {
            lock.retired.push(tile);
        }
    }
}

impl MetalAtlasState {
    fn allocate(
        &mut self,
        size: Size<DevicePixels>,
        texture_kind: AtlasTextureKind,
    ) -> Option<AtlasTile> {
        // Reject impossible requests before reserving a page. Clamping an
        // oversized image wastes up to 1 GiB and cannot satisfy the allocation.
        if !(1..=16384).contains(&size.width.0) || !(1..=16384).contains(&size.height.0) {
            return None;
        }
        {
            let textures = match texture_kind {
                AtlasTextureKind::Monochrome => &mut self.monochrome_textures,
                AtlasTextureKind::Polychrome => &mut self.polychrome_textures,
            };

            if let Some(tile) = textures
                .iter_mut()
                .rev()
                .find_map(|texture| texture.allocate(size))
            {
                return Some(tile);
            }
        }

        let texture = self.push_texture(size, texture_kind);
        texture.allocate(size)
    }

    fn push_texture(
        &mut self,
        min_size: Size<DevicePixels>,
        kind: AtlasTextureKind,
    ) -> &mut MetalAtlasTexture {
        // HAVEN PATCH: start with a smaller image page. Retain the original
        // 1024-pixel glyph page to keep normalized texture coordinates and
        // subpixel sampling identical for antialiased text.
        let texture_list = match kind {
            AtlasTextureKind::Monochrome => &mut self.monochrome_textures,
            AtlasTextureKind::Polychrome => &mut self.polychrome_textures,
        };
        let first = texture_list.textures.len() == texture_list.free_list.len();
        let small = matches!(kind, AtlasTextureKind::Polychrome)
            && first
            && min_size.width.0 <= 512
            && min_size.height.0 <= 512;
        let edge = DevicePixels(if small { 512 } else { 1024 });
        let size = min_size.max(&Size {
            width: edge,
            height: edge,
        });
        let texture_descriptor = metal::TextureDescriptor::new();
        texture_descriptor.set_width(size.width.into());
        texture_descriptor.set_height(size.height.into());
        let pixel_format;
        let usage;
        match kind {
            AtlasTextureKind::Monochrome => {
                pixel_format = metal::MTLPixelFormat::A8Unorm;
                usage = metal::MTLTextureUsage::ShaderRead;
            }
            AtlasTextureKind::Polychrome => {
                pixel_format = metal::MTLPixelFormat::BGRA8Unorm;
                usage = metal::MTLTextureUsage::ShaderRead;
            }
        }
        texture_descriptor.set_pixel_format(pixel_format);
        texture_descriptor.set_usage(usage);
        let metal_texture = self.device.new_texture(&texture_descriptor);

        let index = texture_list.free_list.pop();

        let atlas_texture = MetalAtlasTexture {
            id: AtlasTextureId {
                index: index.unwrap_or(texture_list.textures.len()) as u32,
                kind,
            },
            allocator: match kind {
                AtlasTextureKind::Monochrome => {
                    PageAllocator::Glyphs(BucketedAtlasAllocator::new(size.into()))
                }
                AtlasTextureKind::Polychrome => {
                    PageAllocator::Images(AtlasAllocator::new(size.into()))
                }
            },
            metal_texture: AssertSend(metal_texture),
        };

        if let Some(ix) = index {
            texture_list.textures[ix] = Some(atlas_texture);
            texture_list.textures.get_mut(ix)
        } else {
            texture_list.textures.push(Some(atlas_texture));
            texture_list.textures.last_mut()
        }
        .unwrap()
        .as_mut()
        .unwrap()
    }

    fn texture(&self, id: AtlasTextureId) -> &MetalAtlasTexture {
        let textures = match id.kind {
            crate::AtlasTextureKind::Monochrome => &self.monochrome_textures,
            crate::AtlasTextureKind::Polychrome => &self.polychrome_textures,
        };
        textures[id.index as usize].as_ref().unwrap()
    }
}

// Glyph coordinates affect Metal's interpolation at the subpixel level.
// Preserve the original bucket layout for glyphs, but allow independent
// deallocation of images so a single permanent icon cannot pin a bucket.
enum PageAllocator {
    Glyphs(BucketedAtlasAllocator),
    Images(AtlasAllocator),
}

struct MetalAtlasTexture {
    id: AtlasTextureId,
    allocator: PageAllocator,
    metal_texture: AssertSend<metal::Texture>,
}

impl MetalAtlasTexture {
    fn allocate(&mut self, size: Size<DevicePixels>) -> Option<AtlasTile> {
        let allocation = match &mut self.allocator {
            PageAllocator::Glyphs(a) => a.allocate(size.into()),
            PageAllocator::Images(a) => a.allocate(size.into()),
        }?;
        let tile = AtlasTile {
            texture_id: self.id,
            tile_id: allocation.id.into(),
            bounds: Bounds {
                origin: allocation.rectangle.min.into(),
                size,
            },
            padding: 0,
        };
        Some(tile)
    }

    fn release(&mut self, tile: AtlasTile) -> bool {
        let id = tile.tile_id.into();
        match &mut self.allocator {
            PageAllocator::Glyphs(a) => {
                a.deallocate(id);
                a.is_empty()
            }
            PageAllocator::Images(a) => {
                a.deallocate(id);
                a.is_empty()
            }
        }
    }

    fn upload(&self, bounds: Bounds<DevicePixels>, bytes: &[u8]) {
        let region = metal::MTLRegion::new_2d(
            bounds.origin.x.into(),
            bounds.origin.y.into(),
            bounds.size.width.into(),
            bounds.size.height.into(),
        );
        self.metal_texture.replace_region(
            region,
            0,
            bytes.as_ptr() as *const _,
            bounds.size.width.to_bytes(self.bytes_per_pixel()) as u64,
        );
    }

    fn bytes_per_pixel(&self) -> u8 {
        use metal::MTLPixelFormat::*;
        match self.metal_texture.pixel_format() {
            A8Unorm | R8Unorm => 1,
            RGBA8Unorm | BGRA8Unorm => 4,
            _ => unimplemented!(),
        }
    }
}

impl From<Size<DevicePixels>> for etagere::Size {
    fn from(size: Size<DevicePixels>) -> Self {
        etagere::Size::new(size.width.into(), size.height.into())
    }
}

impl From<etagere::Point> for Point<DevicePixels> {
    fn from(value: etagere::Point) -> Self {
        Point {
            x: DevicePixels::from(value.x),
            y: DevicePixels::from(value.y),
        }
    }
}

impl From<etagere::Size> for Size<DevicePixels> {
    fn from(size: etagere::Size) -> Self {
        Size {
            width: DevicePixels::from(size.width),
            height: DevicePixels::from(size.height),
        }
    }
}

impl From<etagere::Rectangle> for Bounds<DevicePixels> {
    fn from(rectangle: etagere::Rectangle) -> Self {
        Bounds {
            origin: rectangle.min.into(),
            size: rectangle.size().into(),
        }
    }
}

#[derive(Deref, DerefMut)]
struct AssertSend<T>(T);

unsafe impl<T> Send for AssertSend<T> {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImageId, RenderImageParams, size};

    #[test]
    fn retiring_one_tile_preserves_its_neighbors_and_fences_reuse() {
        let Some(device) = Device::system_default() else {
            return;
        };
        let atlas = MetalAtlas::new(device);
        let key = |id| {
            AtlasKey::Image(RenderImageParams {
                image_id: ImageId(id),
                frame_index: 0,
            })
        };
        let insert = |id| {
            atlas
                .get_or_insert_with(&key(id), &mut || {
                    Ok(Some((
                        size(DevicePixels(32), DevicePixels(32)),
                        Cow::Owned(vec![255; 32 * 32 * 4]),
                    )))
                })
                .unwrap()
                .unwrap()
        };
        let first = insert(1);
        let other = insert(2);
        assert_eq!(first.texture_id, other.texture_id);
        assert_eq!(atlas.metal_texture(first.texture_id).width(), 512);
        atlas.remove(&key(1));
        atlas.remove(&key(1));
        let retired = atlas.take_retired();
        assert_eq!(retired.len(), 1);
        let replacement = insert(1);
        assert_ne!(replacement.bounds, first.bounds);
        atlas.reclaim(retired);
        assert_eq!(insert(2), other);
        atlas.remove(&key(1));
        atlas.remove(&key(2));
        atlas.reclaim(atlas.take_retired());
        assert_eq!(atlas.0.lock().polychrome_textures.free_list.len(), 1);
        assert_eq!(insert(3).texture_id, first.texture_id);
    }
}
