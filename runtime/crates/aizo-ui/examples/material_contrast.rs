//! Perceptual separation of the Gallery's Solid, Thin, Regular and Thick
//! materials (M004.1). Renders the real Gallery in both appearances and
//! measures each card's backdrop area (between its icon and label) in CIELAB
//! (sRGB, D65): mean color, L* standard deviation of the backdrop that shows
//! through, and CIE76 color difference to the next depth. One JSON line per
//! card; nothing is estimated.

use aizo_ui::{
    BlurPolicy, DrawCtx, FontEngine, GalleryState, MaterialEngine, Rect, Surface, Theme, ThemeMode,
};

fn lab(px: u32) -> [f64; 3] {
    let lin = |c: u32| {
        let c = f64::from(c & 0xff) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (lin(px >> 16), lin(px >> 8), lin(px));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f64| {
        if t > 216.0 / 24389.0 {
            t.cbrt()
        } else {
            (24389.0 / 27.0 * t + 16.0) / 116.0
        }
    };
    [
        116.0 * f(y) - 16.0,
        500.0 * (f(x) - f(y)),
        200.0 * (f(y) - f(z)),
    ]
}

fn main() {
    let names = ["Solid", "Thin", "Regular", "Thick"];
    for (mode, label) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let (w, h) = (720, 810);
        let theme = Theme::new(mode);
        let mut surf = Surface::new(w, h, theme.colors.canvas);
        let mut fonts = FontEngine::load_system();
        let mut mats = MaterialEngine::new(BlurPolicy {
            budget_us: 1_000_000,
            ..BlurPolicy::default()
        });
        let mut gallery = GalleryState::default();
        let mut ctx = DrawCtx {
            surf: &mut surf,
            fonts: &mut fonts,
            materials: &mut mats,
            theme: &theme,
        };
        gallery.render(&mut ctx, Rect::new(0, 0, w, h), (-1, -1));
        assert_eq!(mats.blur_fallbacks, 0);
        let mut previous: Option<[f64; 3]> = None;
        for (card, name) in gallery.rect_material_cards.iter().zip(names) {
            let area = Rect::from_edges(card.x0 + 12, card.y0 + 52, card.x1 - 12, card.y1 - 30);
            let mut values = Vec::new();
            for y in area.y0..area.y1 {
                for x in area.x0..area.x1 {
                    values.push(lab(surf.px[(y * w + x) as usize]));
                }
            }
            let n = values.len() as f64;
            let mean: [f64; 3] =
                std::array::from_fn(|i| values.iter().map(|v| v[i]).sum::<f64>() / n);
            let l_std = (values.iter().map(|v| (v[0] - mean[0]).powi(2)).sum::<f64>() / n).sqrt();
            let delta = previous.map(|p| {
                ((p[0] - mean[0]).powi(2) + (p[1] - mean[1]).powi(2) + (p[2] - mean[2]).powi(2))
                    .sqrt()
            });
            println!(
                "{{\"appearance\":\"{label}\",\"material\":\"{name}\",\"pixels\":{},\"mean_lab\":[{:.2},{:.2},{:.2}],\"l_std\":{l_std:.2},\"delta_e76_from_previous\":{}}}",
                values.len(),
                mean[0],
                mean[1],
                mean[2],
                delta.map_or("null".into(), |d| format!("{d:.2}"))
            );
            previous = Some(mean);
        }
        if let Some(dir) = std::env::args().nth(1) {
            std::fs::write(format!("{dir}/gallery-{label}.ppm"), surf.to_ppm()).expect("write ppm");
        }
    }
}
