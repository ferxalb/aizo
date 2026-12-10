//! Host-side native renderer preview generator for AiZO UI Kit.
//! Exercises the exact `aizo-ui` software rasterizer, OpenMono/Inter fonts, and material blur engine.

use aizo_ui::{
    BlurPolicy, Color, DrawCtx, FontEngine, GalleryState, MaterialEngine, Rect, Surface, Theme,
    ThemeMode,
};
use std::path::Path;

fn render_gallery(out_ppm: &Path, mode: ThemeMode, blur: bool) {
    let (w, h) = (720, 810);
    let theme = Theme::new(mode);
    let mut surf = Surface::new(w, h, theme.colors.canvas);
    let mut fonts = FontEngine::load_system();
    let mut mats = MaterialEngine::new(BlurPolicy {
        enabled: blur,
        ..Default::default()
    });
    let mut gallery = GalleryState {
        search_text: "Files".into(),
        search_focused: true,
        ..Default::default()
    };
    let mut ctx = DrawCtx {
        surf: &mut surf,
        fonts: &mut fonts,
        materials: &mut mats,
        theme: &theme,
        content_gen: 1,
    };
    gallery.render(&mut ctx, Rect::new(0, 0, w, h), (0, 0));
    std::fs::write(out_ppm, surf.to_ppm()).expect("write ppm");
    println!(
        "rendered {} ({}x{}, mode={:?}, blur={}, faces={}, cached_glyphs={}, last_blur_us={})",
        out_ppm.display(),
        w,
        h,
        mode,
        blur,
        fonts.loaded_count,
        fonts.cached_glyphs(),
        mats.last_blur_us
    );
}

fn main() {
    let out_dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/tmp/aizo-previews".into());
    std::fs::create_dir_all(&out_dir).expect("create preview dir");
    let dir = Path::new(&out_dir);
    render_gallery(&dir.join("gallery-dark-blur.ppm"), ThemeMode::Dark, true);
    render_gallery(&dir.join("gallery-light-blur.ppm"), ThemeMode::Light, true);
    render_gallery(&dir.join("gallery-dark-noblur.ppm"), ThemeMode::Dark, false);
    let _ = Color::hex(0);
}
