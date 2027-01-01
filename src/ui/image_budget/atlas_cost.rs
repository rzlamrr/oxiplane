//! What a decoded picture costs in the renderer's textures.

/// The textures the vendored GPUI atlas allocates for images (`TileClass` /
/// `DEDICATED_TEXTURE_THRESHOLD` in its backends): pictures up to `SMALL_IMAGE`
/// px a side share `SMALL_TEXTURE`² textures, pictures up to
/// `DEDICATED_TEXTURE_THRESHOLD` px a side share `ATLAS_TEXTURE`² textures, and
/// any picture wider or taller than `DEDICATED_TEXTURE_THRESHOLD` gets a
/// dedicated texture of its own size.
const SMALL_IMAGE: u32 = 128;
const SMALL_TEXTURE: u32 = 512;
const DEDICATED_TEXTURE_THRESHOLD: u32 = 512;
const ATLAS_TEXTURE: u32 = 1024;

/// What a decoded image costs: its pixels for dedicated textures (> 512 px on
/// either side), or the share of a shared atlas texture it occupies when packed
/// (512² for ≤ 128 px on both sides, 1024² for 129..=512 px). A shared texture
/// holds `cols x rows` tiles of that size at best, and only frees once its last
/// tile is evicted.
pub(super) fn atlas_cost(width: u32, height: u32) -> usize {
    let pixels = width as usize * height as usize * 4;
    if width == 0
        || height == 0
        || width > DEDICATED_TEXTURE_THRESHOLD
        || height > DEDICATED_TEXTURE_THRESHOLD
    {
        return pixels;
    }
    let side = if width <= SMALL_IMAGE && height <= SMALL_IMAGE {
        SMALL_TEXTURE
    } else {
        ATLAS_TEXTURE
    };
    let tiles = (side / width) as usize * (side / height) as usize;
    let texture = side as usize * side as usize * 4;
    pixels.max(texture / tiles)
}
