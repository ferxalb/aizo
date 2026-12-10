//! Native AiZO UI Kit Gallery: exercises semantic tokens, OpenMono & Inter typography,
//! interactive controls, materials (Opaque, Translucent, BackdropBlur), themes (Dark/Light),
//! and window chrome using the actual software renderer.

use crate::font::{TextStyle, TypeScale};
use crate::geom::{Insets, Rect};
use crate::icon::{Icon, draw_icon};
use crate::layout::{Align, Grid, HStack, SplitPane, VStack};
use crate::material::MaterialDepth;
use crate::tokens::{Radius, Spacing, ThemeMode};
use crate::widgets::{
    ButtonVariant, DrawCtx, WidgetState, draw_button, draw_icon_button, draw_list_item,
    draw_scrollbar, draw_segmented_control, draw_separator, draw_text_input, draw_toggle,
};

#[derive(Clone, Debug)]
pub struct GalleryState {
    pub scroll: i32,
    pub toggle_on: bool,
    pub density: usize, // 0=Compact, 1=Default, 2=Spacious
    pub search_text: String,
    pub search_focused: bool,
    pub selected_location: usize,
    pub click_count: u32,
    pub last_action: String,
    // Hit rects cached from last layout pass
    pub rect_theme_dark: Rect,
    pub rect_theme_light: Rect,
    pub rect_blur_toggle: Rect,
    /// Solid, Thin, Regular and Thick material cards from the last layout.
    pub rect_material_cards: [Rect; 4],
    pub rect_btn_primary: Rect,
    pub rect_btn_secondary: Rect,
    pub rect_btn_icon: Rect,
    pub rect_toggle: Rect,
    pub rect_segments: [Rect; 3],
    pub rect_search: Rect,
    pub rect_locations: [Rect; 4],
}

impl Default for GalleryState {
    fn default() -> Self {
        Self {
            scroll: 0,
            toggle_on: true,
            density: 1,
            search_text: String::new(),
            search_focused: false,
            selected_location: 0,
            click_count: 0,
            last_action: "Ready".into(),
            rect_theme_dark: Rect::default(),
            rect_theme_light: Rect::default(),
            rect_blur_toggle: Rect::default(),
            rect_material_cards: [Rect::default(); 4],
            rect_btn_primary: Rect::default(),
            rect_btn_secondary: Rect::default(),
            rect_btn_icon: Rect::default(),
            rect_toggle: Rect::default(),
            rect_segments: [Rect::default(); 3],
            rect_search: Rect::default(),
            rect_locations: [Rect::default(); 4],
        }
    }
}

/// Actions emitted by the gallery back to its host shell (e.g., live theme or blur toggle).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GalleryEvent {
    None,
    Redraw,
    SetTheme(ThemeMode),
    ToggleBlur,
}

const CONTENT_HEIGHT: i32 = 900;

impl GalleryState {
    pub fn scroll_by(&mut self, delta_px: i32, viewport_h: i32) -> bool {
        let max_scroll = (CONTENT_HEIGHT - viewport_h).max(0);
        let next = (self.scroll + delta_px).clamp(0, max_scroll);
        if next != self.scroll {
            self.scroll = next;
            true
        } else {
            false
        }
    }

    pub fn click(&mut self, x: i32, y: i32) -> GalleryEvent {
        if self.rect_theme_dark.contains(x, y) {
            self.last_action = "Theme: Dark".into();
            return GalleryEvent::SetTheme(ThemeMode::Dark);
        }
        if self.rect_theme_light.contains(x, y) {
            self.last_action = "Theme: Light".into();
            return GalleryEvent::SetTheme(ThemeMode::Light);
        }
        if self.rect_blur_toggle.contains(x, y) {
            self.last_action = "Toggled backdrop blur".into();
            return GalleryEvent::ToggleBlur;
        }
        if self.rect_btn_primary.contains(x, y) {
            self.click_count += 1;
            self.last_action = format!("Continue clicked ({})", self.click_count);
            self.search_focused = false;
            return GalleryEvent::Redraw;
        }
        if self.rect_btn_secondary.contains(x, y) {
            self.last_action = "Cancel clicked".into();
            self.search_focused = false;
            return GalleryEvent::Redraw;
        }
        if self.rect_btn_icon.contains(x, y) {
            self.last_action = "Settings icon clicked".into();
            self.search_focused = false;
            return GalleryEvent::Redraw;
        }
        if self.rect_toggle.contains(x, y) {
            self.toggle_on = !self.toggle_on;
            self.last_action = format!("Toggle: {}", if self.toggle_on { "On" } else { "Off" });
            self.search_focused = false;
            return GalleryEvent::Redraw;
        }
        for (i, r) in self.rect_segments.iter().enumerate() {
            if r.contains(x, y) {
                self.density = i;
                let name = ["Compact", "Default", "Spacious"][i];
                self.last_action = format!("Density: {name}");
                self.search_focused = false;
                return GalleryEvent::Redraw;
            }
        }
        if self.rect_search.contains(x, y) {
            self.search_focused = true;
            self.last_action = "Search focused".into();
            return GalleryEvent::Redraw;
        }
        for (i, r) in self.rect_locations.iter().enumerate() {
            if r.contains(x, y) {
                self.selected_location = i;
                let name = ["Home", "Documents", "Downloads", "System"][i];
                self.last_action = format!("Selected {name}");
                self.search_focused = false;
                return GalleryEvent::Redraw;
            }
        }
        if self.search_focused {
            self.search_focused = false;
            return GalleryEvent::Redraw;
        }
        GalleryEvent::None
    }

    pub fn type_char(&mut self, ch: char) -> bool {
        if self.search_focused && self.search_text.len() < 48 {
            self.search_text.push(ch);
            self.last_action = format!("Query: {}", self.search_text);
            return true;
        }
        false
    }

    pub fn backspace(&mut self) -> bool {
        if self.search_focused && self.search_text.pop().is_some() {
            self.last_action = format!("Query: {}", self.search_text);
            return true;
        }
        false
    }

    /// Render the complete interactive UI Kit Gallery into `bounds`.
    pub fn render(&mut self, ctx: &mut DrawCtx<'_>, bounds: Rect, pointer: (i32, i32)) {
        let c = ctx.theme.colors;
        let scroll_w = 8;
        let viewport = Rect::from_edges(bounds.x0, bounds.y0, bounds.x1 - scroll_w, bounds.y1);
        let track = Rect::from_edges(
            bounds.x1 - scroll_w,
            bounds.y0 + 4,
            bounds.x1 - 2,
            bounds.y1 - 4,
        );

        let max_scroll = (CONTENT_HEIGHT - viewport.height()).max(0);
        self.scroll = self.scroll.clamp(0, max_scroll);

        ctx.surf.fill_rect(bounds, c.surface);
        let prev_clip = ctx.surf.clip;
        ctx.surf.clip = prev_clip.intersect(viewport).clip(ctx.surf.w, ctx.surf.h);

        let content_rect = Rect::new(
            viewport.x0,
            viewport.y0 - self.scroll,
            viewport.width(),
            CONTENT_HEIGHT,
        );
        let mut vs = VStack::padded(
            content_rect,
            Insets::xy(Spacing::LG, Spacing::MD),
            Spacing::MD,
        );

        // ---- Top header bar: Title + Theme & Blur switches
        let hdr = vs.take(30);
        ctx.fonts.draw_text_vcenter(
            ctx.surf,
            hdr.x0,
            hdr,
            "AiZO UI Kit",
            TextStyle::sans_semibold(TypeScale::TITLE),
            c.text_primary,
        );
        let sub = "Design System · 0.1";
        let sub_style = TextStyle::mono(TypeScale::CAPTION);
        let sub_w = ctx.fonts.measure(sub, sub_style);
        ctx.fonts
            .draw_text_vcenter(ctx.surf, hdr.x0 + 114, hdr, sub, sub_style, c.text_muted);

        // Theme segmented toggle (Dark / Light) + Blur toggle on right
        let blur_label = if ctx.materials.policy.enabled {
            "Blur: On"
        } else {
            "Blur: Off"
        };
        let blur_r = Rect::new(hdr.x1 - 82, hdr.y0 + 2, 82, 26);
        self.rect_blur_toggle = blur_r;
        let blur_state = if blur_r.contains(pointer.0, pointer.1) {
            WidgetState::Hover
        } else if ctx.materials.policy.enabled {
            WidgetState::Selected
        } else {
            WidgetState::Normal
        };
        draw_button(
            ctx,
            blur_r,
            blur_label,
            if ctx.materials.policy.enabled {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Ghost
            },
            blur_state,
        );

        let theme_seg_r = Rect::new(blur_r.x0 - 116 - Spacing::SM, hdr.y0 + 2, 116, 26);
        let sel_idx = match ctx.theme.mode {
            ThemeMode::Dark => 0,
            ThemeMode::Light => 1,
        };
        let hov_theme = if theme_seg_r.contains(pointer.0, pointer.1) {
            Some(if pointer.0 < theme_seg_r.x0 + theme_seg_r.width() / 2 {
                0
            } else {
                1
            })
        } else {
            None
        };
        let t_rects =
            draw_segmented_control(ctx, theme_seg_r, &["Dark", "Light"], sel_idx, hov_theme);
        if t_rects.len() == 2 {
            self.rect_theme_dark = t_rects[0];
            self.rect_theme_light = t_rects[1];
        }
        let _ = sub_w;

        draw_separator(ctx, vs.take(1));

        // ---- 1. COLOR SYSTEM
        let sec1 = vs.take(16);
        ctx.fonts.draw_text(
            ctx.surf,
            sec1.x0,
            sec1.y0,
            "COLOR SYSTEM",
            TextStyle::mono_semibold(TypeScale::CAPTION),
            c.text_muted,
        );
        let swatch_row = vs.take(94);
        let sw_grid = Grid::new(swatch_row, 5, 94, Spacing::MD, 0);
        let swatches = [
            ("Canvas", c.canvas),
            ("Surface", c.surface),
            ("Elevated", c.elevated),
            ("Text", c.text_primary),
            ("Accent", c.accent),
        ];
        for (i, (name, col)) in swatches.iter().enumerate() {
            let cell = sw_grid.cell(i);
            let box_r = Rect::new(cell.x0, cell.y0, cell.width(), 54);
            ctx.surf.fill_rounded_rect(box_r, Radius::MD, *col, 255);
            ctx.surf
                .stroke_rounded_rect(box_r, Radius::MD, c.border_strong, 200);
            ctx.fonts.draw_text(
                ctx.surf,
                cell.x0,
                box_r.y1 + 6,
                name,
                TextStyle::sans_semibold(TypeScale::LABEL),
                c.text_primary,
            );
            let hex = col.to_hex_string();
            ctx.fonts.draw_text(
                ctx.surf,
                cell.x0,
                box_r.y1 + 22,
                &hex,
                TextStyle::mono(TypeScale::CAPTION),
                c.text_muted,
            );
        }

        draw_separator(ctx, vs.take(1));

        // ---- 2. TYPOGRAPHY
        let sec2 = vs.take(16);
        ctx.fonts.draw_text(
            ctx.surf,
            sec2.x0,
            sec2.y0,
            "TYPOGRAPHY · OPENMONO & INTER",
            TextStyle::mono_semibold(TypeScale::CAPTION),
            c.text_muted,
        );
        let t_disp = vs.take(28);
        ctx.fonts.draw_text(
            ctx.surf,
            t_disp.x0,
            t_disp.y0,
            "AiZO Operating System",
            TextStyle::sans_semibold(TypeScale::DISPLAY),
            c.text_primary,
        );
        let t_body = vs.take(20);
        ctx.fonts.draw_text(
            ctx.surf,
            t_body.x0,
            t_body.y0,
            "A native desktop experience built on OpenMono and Inter.",
            TextStyle::sans(TypeScale::BODY),
            c.text_secondary,
        );
        let t_mono_row = vs.take(28);
        let pill_text = "Aa Bb Cc Dd 0123456789  -> != =>";
        let pill_style = TextStyle::mono(TypeScale::MONO);
        let pill_w = ctx.fonts.measure(pill_text, pill_style) + Spacing::LG;
        let pill_r = Rect::new(
            t_mono_row.x0,
            t_mono_row.y0,
            pill_w.min(t_mono_row.width()),
            26,
        );
        ctx.surf
            .fill_rounded_rect(pill_r, Radius::SM, c.elevated, 255);
        ctx.fonts.draw_text_vcenter(
            ctx.surf,
            pill_r.x0 + Spacing::SM,
            pill_r,
            pill_text,
            pill_style,
            c.text_primary,
        );

        draw_separator(ctx, vs.take(1));

        // ---- 3. CONTROLS
        let sec3 = vs.take(16);
        ctx.fonts.draw_text(
            ctx.surf,
            sec3.x0,
            sec3.y0,
            "CONTROLS",
            TextStyle::mono_semibold(TypeScale::CAPTION),
            c.text_muted,
        );
        let ctrl_row = vs.take(34);
        let mut hs = HStack::new(ctrl_row, Spacing::MD);
        let r_pri = hs.take_aligned(96, 32, Align::Center);
        let r_sec = hs.take_aligned(84, 32, Align::Center);
        let r_ico = hs.take_aligned(34, 32, Align::Center);
        let r_tog = hs.take_aligned(46, 32, Align::Center);
        let r_dis = hs.take_aligned(86, 32, Align::Center);
        let r_seg = hs.remaining();

        self.rect_btn_primary = r_pri;
        self.rect_btn_secondary = r_sec;
        self.rect_btn_icon = r_ico;
        self.rect_toggle = r_tog;

        let hover_state = |r: Rect| {
            if r.contains(pointer.0, pointer.1) {
                WidgetState::Hover
            } else {
                WidgetState::Normal
            }
        };
        draw_button(
            ctx,
            r_pri,
            "Continue",
            ButtonVariant::Primary,
            hover_state(r_pri),
        );
        draw_button(
            ctx,
            r_sec,
            "Cancel",
            ButtonVariant::Secondary,
            hover_state(r_sec),
        );
        draw_icon_button(ctx, r_ico, Icon::Settings, hover_state(r_ico), true);
        draw_toggle(ctx, r_tog, self.toggle_on, hover_state(r_tog));
        draw_button(
            ctx,
            r_dis,
            "Disabled",
            ButtonVariant::Secondary,
            WidgetState::Disabled,
        );

        if r_seg.width() >= 150 {
            let seg_box = Rect::new(r_seg.x0, r_seg.y0 + 2, r_seg.width().min(220), 28);
            let hov_s = (0..3).find(|&i| self.rect_segments[i].contains(pointer.0, pointer.1));
            let srects = draw_segmented_control(
                ctx,
                seg_box,
                &["Compact", "Default", "Spacious"],
                self.density,
                hov_s,
            );
            for (i, sr) in srects.into_iter().take(3).enumerate() {
                self.rect_segments[i] = sr;
            }
        }

        let search_r = vs.take(34);
        self.rect_search = search_r;
        let search_state = if self.search_focused {
            WidgetState::Focused
        } else if search_r.contains(pointer.0, pointer.1) {
            WidgetState::Hover
        } else {
            WidgetState::Normal
        };
        draw_text_input(
            ctx,
            search_r,
            &self.search_text,
            "Search applications",
            Some(Icon::Search),
            Some("Ctrl K"),
            search_state,
        );

        // Live interaction status line
        let st_r = vs.take(16);
        let st_msg = format!("State: {}", self.last_action);
        ctx.fonts.draw_text(
            ctx.surf,
            st_r.x0,
            st_r.y0,
            &st_msg,
            TextStyle::mono(TypeScale::CAPTION),
            c.text_muted,
        );

        draw_separator(ctx, vs.take(1));

        // ---- 4. SURFACES & MATERIALS
        let sec4 = vs.take(16);
        ctx.fonts.draw_text(
            ctx.surf,
            sec4.x0,
            sec4.y0,
            "SURFACES & MATERIALS",
            TextStyle::mono_semibold(TypeScale::CAPTION),
            c.text_muted,
        );
        let mat_band = vs.take(120);
        // Abstract accent/slate backdrop strip so Opaque vs Translucent vs Blur is unmistakable
        draw_material_backdrop(ctx, mat_band, pointer);
        let mat_inner = mat_band.inset(Insets::all(Spacing::MD));
        let mat_grid = Grid::new(mat_inner, 4, mat_inner.height(), Spacing::SM, 0);
        let mat_specs = [
            ("Solid", MaterialDepth::Solid),
            ("Thin", MaterialDepth::Thin),
            ("Regular", MaterialDepth::Regular),
            ("Thick", MaterialDepth::Thick),
        ];
        let cards: [Rect; 4] = std::array::from_fn(|i| {
            let cell = mat_grid.cell(i);
            if matches!(i, 1 | 2) {
                Rect::from_edges(cell.x0 - 6, cell.y0, cell.x1 + 6, cell.y1)
            } else {
                cell
            }
        });
        self.rect_material_cards = cards;
        let backdrop = mat_band.intersect(ctx.surf.clip);
        ctx.materials.capture_backdrop(ctx.surf, backdrop);
        for (i, (_, depth)) in mat_specs.iter().enumerate() {
            let card_r = cards[i];
            ctx.materials.paint_captured(
                ctx.surf,
                card_r,
                Radius::MD,
                depth.for_theme(ctx.theme),
                backdrop,
            );
        }
        for (i, (label, _)) in mat_specs.iter().enumerate() {
            let card_r = cards[i];
            ctx.surf
                .stroke_rounded_rect(card_r, Radius::MD, c.border_strong, 175);
            let cx = (card_r.x0 + card_r.x1) as f32 * 0.5;
            let cy = card_r.y0 as f32 + 34.0;
            ctx.surf.fill_circle(cx, cy, 13.0, c.elevated, 210);
            draw_icon(
                ctx.surf,
                Icon::Plus,
                Rect::new(cx as i32 - 7, cy as i32 - 7, 14, 14),
                c.text_primary,
            );
            let lstyle = TextStyle::mono(TypeScale::LABEL);
            let lw = ctx.fonts.measure(label, lstyle);
            ctx.fonts.draw_text(
                ctx.surf,
                card_r.x0 + (card_r.width() - lw) / 2,
                card_r.y1 - 26,
                label,
                lstyle,
                c.text_primary,
            );
        }

        draw_separator(ctx, vs.take(1));

        // ---- 5. WINDOW CHROME PREVIEW
        let sec5 = vs.take(16);
        ctx.fonts.draw_text(
            ctx.surf,
            sec5.x0,
            sec5.y0,
            "WINDOW CHROME & SIDEBAR",
            TextStyle::mono_semibold(TypeScale::CAPTION),
            c.text_muted,
        );
        let demo_win = vs.take(184);
        ctx.surf
            .fill_rounded_rect(demo_win, Radius::LG, c.surface_subtle, 255);
        ctx.surf
            .stroke_rounded_rect(demo_win, Radius::LG, c.border_strong, 255);
        let tb = Rect::new(demo_win.x0, demo_win.y0, demo_win.width(), 32);
        ctx.surf.with_clip(tb, |s| {
            s.fill_rounded_rect(demo_win, Radius::LG, c.titlebar_active, 255);
        });
        ctx.surf.fill_rect(
            Rect::new(demo_win.x0 + 1, tb.y1 - 1, demo_win.width() - 2, 1),
            c.separator,
        );
        draw_icon(
            ctx.surf,
            Icon::Folder,
            Rect::new(tb.x0 + 12, tb.y0 + 8, 15, 15),
            c.text_secondary,
        );
        ctx.fonts.draw_text_vcenter(
            ctx.surf,
            tb.x0 + 34,
            tb,
            "Files",
            TextStyle::mono_semibold(TypeScale::UI),
            c.text_primary,
        );
        for (idx, ic) in [Icon::Minimize, Icon::Maximize, Icon::Close]
            .iter()
            .enumerate()
        {
            let ix = tb.x1 - 76 + idx as i32 * 22;
            draw_icon(
                ctx.surf,
                *ic,
                Rect::new(ix, tb.y0 + 10, 12, 12),
                c.text_secondary,
            );
        }

        let body = Rect::from_edges(demo_win.x0 + 1, tb.y1, demo_win.x1 - 1, demo_win.y1 - 1);
        let split = SplitPane::horizontal(body, 154);
        ctx.surf.fill_rect(split.divider, c.separator);
        let mut sbs = VStack::padded(split.sidebar, Insets::all(Spacing::SM), Spacing::XS);
        let loc_hdr = sbs.take(18);
        ctx.fonts.draw_text(
            ctx.surf,
            loc_hdr.x0 + 6,
            loc_hdr.y0,
            "Locations",
            TextStyle::sans_semibold(TypeScale::CAPTION),
            c.text_muted,
        );
        let locs = [
            ("Home", Icon::Home),
            ("Documents", Icon::File),
            ("Downloads", Icon::Folder),
            ("System", Icon::System),
        ];
        for (i, (name, ic)) in locs.iter().enumerate() {
            let row = sbs.take(26);
            self.rect_locations[i] = row;
            let st = if self.selected_location == i {
                WidgetState::Selected
            } else if row.contains(pointer.0, pointer.1) {
                WidgetState::Hover
            } else {
                WidgetState::Normal
            };
            draw_list_item(ctx, row, Some(*ic), name, None, st, false);
        }

        let mut main_vs = VStack::padded(split.content, Insets::all(Spacing::MD), Spacing::SM);
        let heading = locs[self.selected_location.min(3)].0;
        let mh = main_vs.take(20);
        ctx.fonts.draw_text(
            ctx.surf,
            mh.x0,
            mh.y0,
            heading,
            TextStyle::sans_semibold(TypeScale::HEADING),
            c.text_primary,
        );
        let fgrid = Grid::new(main_vs.remaining(), 4, 72, Spacing::MD, Spacing::SM);
        for (i, folder) in ["Documents", "Downloads", "Projects", "Pictures"]
            .iter()
            .enumerate()
        {
            let cell = fgrid.cell(i);
            let ir = Rect::new(cell.x0 + (cell.width() - 36) / 2, cell.y0 + 4, 36, 36);
            draw_icon(ctx.surf, Icon::FolderFilled, ir, c.text_secondary);
            let ls = TextStyle::mono(TypeScale::CAPTION);
            let lw = ctx.fonts.measure(folder, ls);
            ctx.fonts.draw_text(
                ctx.surf,
                cell.x0 + (cell.width() - lw) / 2,
                ir.y1 + 6,
                folder,
                ls,
                c.text_primary,
            );
        }

        ctx.surf.clip = prev_clip;
        draw_scrollbar(
            ctx,
            track,
            CONTENT_HEIGHT as usize,
            viewport.height().max(1) as usize,
            self.scroll as usize,
        );
    }
}

fn draw_material_backdrop(ctx: &mut DrawCtx<'_>, r: Rect, pointer: (i32, i32)) {
    let colors = ctx.theme.colors;
    ctx.surf.with_clip(r, |surf| {
        surf.fill_rect(r, colors.canvas);
        // An invariant, high-frequency target for inspecting reconstruction and
        // a large hard edge that moves with input without waking an idle shell.
        let tile = Spacing::SM;
        for y in (r.y0..r.y1).step_by((2 * tile) as usize) {
            for x in (r.x0..r.x1).step_by((2 * tile) as usize) {
                surf.fill_rect(Rect::new(x, y, tile, tile), colors.text_muted);
                surf.fill_rect(Rect::new(x + tile, y + tile, tile, tile), colors.text_muted);
            }
        }
        let edge = if r.contains(pointer.0, pointer.1) {
            pointer.0
        } else {
            r.x0 + r.width() / 2
        };
        surf.fill_rounded_rect(
            Rect::new(edge - 18, r.y0 + Spacing::XS, 36, r.height() - Spacing::SM),
            Radius::LG,
            colors.accent,
            255,
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::FontEngine;
    use crate::material::{BlurPolicy, MaterialEngine};
    use crate::surface::Surface;
    use crate::tokens::{Color, Theme};

    #[test]
    fn gallery_renders_and_handles_interaction() {
        let mut surf = Surface::new(720, 820, Color::hex(0x0C0C0E));
        let mut fonts = FontEngine::load_system();
        let mut mats = MaterialEngine::new(BlurPolicy::default());
        let theme = Theme::dark();
        let mut g = GalleryState::default();
        let mut ctx = DrawCtx {
            surf: &mut surf,
            fonts: &mut fonts,
            materials: &mut mats,
            theme: &theme,
        };
        g.render(&mut ctx, Rect::new(0, 0, 720, 820), (0, 0));

        // Click Primary button
        let bx = g.rect_btn_primary.x0 + 10;
        let by = g.rect_btn_primary.y0 + 10;
        assert_eq!(g.click(bx, by), GalleryEvent::Redraw);
        assert_eq!(g.click_count, 1);

        // Click Toggle
        let tx = g.rect_toggle.x0 + 10;
        let ty = g.rect_toggle.y0 + 10;
        assert_eq!(g.click(tx, ty), GalleryEvent::Redraw);
        assert!(!g.toggle_on);

        // Click Search & type
        let sx = g.rect_search.x0 + 10;
        let sy = g.rect_search.y0 + 10;
        assert_eq!(g.click(sx, sy), GalleryEvent::Redraw);
        assert!(g.type_char('a'));
        assert!(g.type_char('i'));
        assert_eq!(g.search_text, "ai");
        assert!(g.backspace());
        assert_eq!(g.search_text, "a");

        // Switch theme to Light
        let lx = g.rect_theme_light.x0 + 10;
        let ly = g.rect_theme_light.y0 + 10;
        assert_eq!(g.click(lx, ly), GalleryEvent::SetTheme(ThemeMode::Light));
    }
}
