//! Native CPU probe for individual compositor primitives. Run under a release
//! build with the bundled fonts. This measures warmed operations on one surface.

use aizo_ui::{Color, Elevation, FontEngine, Radius, Rect, Surface, TextStyle, Theme, ThemeMode};
use std::hint::black_box;
use std::time::Instant;

fn probe(name: &str, iterations: usize, mut draw: impl FnMut()) {
    draw();
    let start = Instant::now();
    for _ in 0..iterations {
        draw();
    }
    let elapsed_ns = start.elapsed().as_nanos();
    println!(
        "{{\"primitive\":\"{name}\",\"iterations\":{iterations},\"elapsed_ns\":{elapsed_ns}}}"
    );
}

fn main() {
    let n = 2_000;
    let theme = Theme::new(ThemeMode::Dark);
    let mut surf = Surface::new(1024, 768, theme.colors.canvas);
    let damage = Rect::new(64, 64, 600, 366);
    let window = Rect::new(82, 82, 556, 320);
    surf.clip = damage;
    probe("wallpaper", n, || {
        surf.draw_wallpaper(&theme);
        black_box(&surf.px);
    });
    probe("rounded_fill", n, || {
        surf.fill_rounded_rect(window, Radius::LG, theme.colors.surface, 255);
        black_box(&surf.px);
    });
    probe("window_shadow", n, || {
        surf.draw_shadow(window, Radius::LG, Elevation::WINDOW_ACTIVE, Color::hex(0));
        black_box(&surf.px);
    });
    probe("alpha_fill", n, || {
        surf.fill_rect_alpha(Rect::new(90, 100, 260, 180), theme.colors.accent, 127);
        black_box(&surf.px);
    });

    let mut fonts = FontEngine::load_system();
    assert_eq!(fonts.loaded_count, 4, "probe requires the bundled fonts");
    let font = TextStyle::mono(13.0);
    probe("glyph_run", n, || {
        fonts.draw_text(
            &mut surf,
            90,
            130,
            "Config.toml    OpenMono / Inter    42.5 KiB",
            font,
            theme.colors.text_primary,
        );
        black_box(&surf.px);
    });
}
