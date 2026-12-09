use std::sync::Arc;

use masonry::parley::FontContext;
use masonry::peniko::Blob;

pub const SURFACE_MAP_PNG: &[u8] = include_bytes!("../../../assets/surface-map.png");
pub const BARLOW_CONDENSED_TTF: &[u8] =
    include_bytes!("../../../assets/BarlowCondensed-BoldItalic.ttf");

pub struct RenderResources {
    font_registered: bool,
}

impl Default for RenderResources {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderResources {
    pub fn new() -> Self {
        Self {
            font_registered: false,
        }
    }

    pub fn ensure_fonts(&mut self, font_cx: &mut FontContext) {
        if !self.font_registered {
            font_cx
                .collection
                .register_fonts(Blob::new(Arc::new(BARLOW_CONDENSED_TTF.to_vec())), None);
            self.font_registered = true;
        }
    }
}
