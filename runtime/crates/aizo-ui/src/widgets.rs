//! Reusable native UI components built on `tokens`, `surface`, `font`, `icon`, and `material`.
//! Every component uses shared semantic tokens (Dark & Light) and supports consistent
//! Normal, Hover, Pressed, Focused, Selected, and Disabled states.

use crate::font::{FontEngine, TextStyle, TypeScale};
use crate::geom::Rect;
use crate::icon::{Icon, draw_icon};
use crate::material::{Material, MaterialDepth, MaterialEngine, Sampling};
use crate::surface::Surface;
use crate::tokens::{Color, Elevation, Radius, Spacing, Theme};

/// Unified interaction state across all controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WidgetState {
    #[default]
    Normal,
    Hover,
    Pressed,
    Focused,
    Selected,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

/// Shared drawing context passed to widgets.
pub struct DrawCtx<'a> {
    pub surf: &'a mut Surface,
    pub fonts: &'a mut FontEngine,
    pub materials: &'a mut MaterialEngine,
    pub theme: &'a Theme,
}

/// Horizontal or vertical 1px hairline separator.
pub fn draw_separator(ctx: &mut DrawCtx<'_>, r: Rect) {
    ctx.surf.fill_rect(r, ctx.theme.colors.separator);
}

/// Rounded card/surface container with optional material and hairline border.
pub fn draw_card(
    ctx: &mut DrawCtx<'_>,
    r: Rect,
    radius: i32,
    material: Material,
    border: Option<Color>,
) {
    ctx.materials.paint_rounded(ctx.surf, r, radius, material);
    if let Some(bc) = border {
        ctx.surf.stroke_rounded_rect(r, radius, bc, 255);
    }
}

/// Popover / menu surface with restrained drop shadow, material/blur backdrop, and border.
pub fn draw_popover(ctx: &mut DrawCtx<'_>, r: Rect, radius: i32, use_blur: bool) {
    draw_popover_body(ctx, r, radius, use_blur, false);
}

pub fn draw_captured_popover(ctx: &mut DrawCtx<'_>, r: Rect, radius: i32) {
    draw_popover_body(ctx, r, radius, true, true);
}

fn draw_popover_body(ctx: &mut DrawCtx<'_>, r: Rect, radius: i32, use_blur: bool, captured: bool) {
    let mat = if use_blur {
        MaterialDepth::Regular.tinted(ctx.theme.colors.surface, ctx.theme.chrome_blur_tint_alpha())
    } else {
        Material::Translucent {
            tint: ctx.theme.colors.surface,
            alpha: ctx.theme.chrome_translucent_alpha(),
        }
    };
    ctx.materials.paint_over(
        ctx.surf,
        r,
        radius,
        mat,
        (
            ctx.surf.bounds(),
            if captured {
                Sampling::Captured
            } else {
                Sampling::Domain
            },
        ),
        |s| s.draw_shadow(r, radius, Elevation::POPOVER, ctx.theme.colors.shadow_color),
    );
    ctx.surf
        .stroke_rounded_rect(r, radius, ctx.theme.colors.border_strong, 255);
}

/// Standard push button (Primary accent, Secondary elevated, Ghost, or Danger).
pub fn draw_button(
    ctx: &mut DrawCtx<'_>,
    r: Rect,
    label: &str,
    variant: ButtonVariant,
    state: WidgetState,
) {
    let c = &ctx.theme.colors;
    let (bg, fg, border) = match (variant, state) {
        (_, WidgetState::Disabled) => (
            Some(c.disabled_fill),
            c.disabled_text,
            Some(c.border_subtle),
        ),
        (ButtonVariant::Primary, WidgetState::Pressed) => {
            (Some(c.accent_pressed), c.text_on_accent, None)
        }
        (ButtonVariant::Primary, WidgetState::Hover) => {
            (Some(c.accent_hover), c.text_on_accent, None)
        }
        (ButtonVariant::Primary, _) => (Some(c.accent), c.text_on_accent, None),
        (ButtonVariant::Secondary, WidgetState::Pressed) => {
            (Some(c.pressed_fill), c.text_primary, Some(c.border_strong))
        }
        (ButtonVariant::Secondary, WidgetState::Hover) => {
            (Some(c.hover_fill), c.text_primary, Some(c.border_strong))
        }
        (ButtonVariant::Secondary, _) => (Some(c.elevated), c.text_primary, Some(c.border_subtle)),
        (ButtonVariant::Ghost, WidgetState::Pressed) => {
            (Some(c.pressed_fill), c.text_primary, None)
        }
        (ButtonVariant::Ghost, WidgetState::Hover | WidgetState::Selected) => {
            (Some(c.hover_fill), c.text_primary, None)
        }
        (ButtonVariant::Ghost, _) => (None, c.text_secondary, None),
        (ButtonVariant::Danger, WidgetState::Pressed) => {
            (Some(c.pressed_fill), c.danger_text, Some(c.border_strong))
        }
        (ButtonVariant::Danger, WidgetState::Hover) => {
            (Some(c.hover_fill), c.danger_text, Some(c.border_subtle))
        }
        (ButtonVariant::Danger, _) => (Some(c.elevated), c.danger_text, Some(c.border_subtle)),
    };

    if let Some(fill) = bg {
        ctx.surf.fill_rounded_rect(r, Radius::MD, fill, 255);
    }
    if let Some(bc) = border {
        ctx.surf.stroke_rounded_rect(r, Radius::MD, bc, 255);
    }
    if state == WidgetState::Focused {
        ctx.surf
            .stroke_rounded_rect(r.expand(2), Radius::MD + 2, c.accent, 210);
    }

    let style = TextStyle::mono_semibold(TypeScale::UI);
    let tw = ctx.fonts.measure(label, style);
    let tx = r.x0 + (r.width() - tw) / 2;
    ctx.fonts
        .draw_text_vcenter(ctx.surf, tx, r, label, style, fg);
}

/// Square or rounded icon-only button.
pub fn draw_icon_button(
    ctx: &mut DrawCtx<'_>,
    r: Rect,
    icon: Icon,
    state: WidgetState,
    bordered: bool,
) {
    let c = &ctx.theme.colors;
    let (bg, fg, border) = match state {
        WidgetState::Disabled => (
            Some(c.disabled_fill),
            c.disabled_text,
            bordered.then_some(c.border_subtle),
        ),
        WidgetState::Pressed => (
            Some(c.pressed_fill),
            c.text_primary,
            bordered.then_some(c.border_strong),
        ),
        WidgetState::Hover => (
            Some(c.hover_fill),
            c.text_primary,
            bordered.then_some(c.border_strong),
        ),
        WidgetState::Selected => (
            Some(c.accent_subtle),
            c.accent,
            bordered.then_some(c.accent),
        ),
        WidgetState::Focused => (Some(c.elevated), c.text_primary, Some(c.accent)),
        WidgetState::Normal => (
            bordered.then_some(c.surface_subtle),
            c.text_secondary,
            bordered.then_some(c.border_subtle),
        ),
    };
    if let Some(fill) = bg {
        ctx.surf.fill_rounded_rect(r, Radius::MD, fill, 255);
    }
    if let Some(bc) = border {
        ctx.surf.stroke_rounded_rect(r, Radius::MD, bc, 255);
    }
    let ir = r.inset(crate::geom::Insets::all((r.width() - 16).max(4) / 2));
    draw_icon(ctx.surf, icon, ir, fg);
}

/// Pill toggle switch (macOS-inspired).
pub fn draw_toggle(ctx: &mut DrawCtx<'_>, r: Rect, checked: bool, state: WidgetState) {
    let c = &ctx.theme.colors;
    let track_h = r.height().min(26);
    let track_w = r.width().min(46);
    let tr = Rect::new(
        r.x0 + (r.width() - track_w) / 2,
        r.y0 + (r.height() - track_h) / 2,
        track_w,
        track_h,
    );
    let rad = track_h / 2;
    let bg = match (checked, state) {
        (_, WidgetState::Disabled) => c.disabled_fill,
        (true, WidgetState::Hover) => c.accent_hover,
        (true, WidgetState::Pressed) => c.accent_pressed,
        (true, _) => c.accent,
        (false, WidgetState::Hover) => c.hover_fill,
        (false, _) => c.elevated,
    };
    ctx.surf.fill_rounded_rect(tr, rad, bg, 255);
    if !checked {
        ctx.surf.stroke_rounded_rect(tr, rad, c.border_subtle, 255);
    }
    let knob_r = (track_h as f32 * 0.5) - 2.5;
    let knob_cx = if checked {
        tr.x1 as f32 - rad as f32
    } else {
        tr.x0 as f32 + rad as f32
    };
    let knob_cy = (tr.y0 + tr.y1) as f32 * 0.5;
    let knob_col = if state == WidgetState::Disabled {
        c.disabled_text
    } else {
        Color::hex(0xFFFFFF)
    };
    ctx.surf
        .fill_circle(knob_cx, knob_cy, knob_r, knob_col, 255);
}

/// Segmented control returning the rect of each segment for hit-testing.
pub fn draw_segmented_control(
    ctx: &mut DrawCtx<'_>,
    r: Rect,
    labels: &[&str],
    selected: usize,
    hovered: Option<usize>,
) -> Vec<Rect> {
    let c = &ctx.theme.colors;
    ctx.surf
        .fill_rounded_rect(r, Radius::MD, c.surface_subtle, 255);
    ctx.surf
        .stroke_rounded_rect(r, Radius::MD, c.border_subtle, 255);

    let n = labels.len().max(1);
    let inner = r.inset(crate::geom::Insets::all(2));
    let seg_w = inner.width() / n as i32;
    let mut rects = Vec::with_capacity(n);
    let style = TextStyle::mono(TypeScale::LABEL);

    for (i, label) in labels.iter().enumerate() {
        let sx = inner.x0 + i as i32 * seg_w;
        let sw = if i + 1 == n { inner.x1 - sx } else { seg_w };
        let sr = Rect::new(sx, inner.y0, sw, inner.height());
        rects.push(sr);

        let is_sel = i == selected;
        let is_hov = hovered == Some(i);
        if is_sel {
            ctx.surf.fill_rounded_rect(sr, Radius::SM, c.elevated, 255);
            ctx.surf
                .stroke_rounded_rect(sr, Radius::SM, c.border_strong, 180);
        } else if is_hov {
            ctx.surf
                .fill_rounded_rect(sr, Radius::SM, c.hover_fill, 120);
        }
        let tw = ctx.fonts.measure(label, style);
        let fg = if is_sel {
            c.text_primary
        } else {
            c.text_secondary
        };
        ctx.fonts.draw_text_vcenter(
            ctx.surf,
            sr.x0 + (sr.width() - tw) / 2,
            sr,
            label,
            style,
            fg,
        );
    }
    rects
}

/// Text input / search field with optional leading icon, placeholder, shortcut badge, and focus ring.
#[allow(clippy::too_many_arguments)]
pub fn draw_text_input(
    ctx: &mut DrawCtx<'_>,
    r: Rect,
    value: &str,
    placeholder: &str,
    leading_icon: Option<Icon>,
    shortcut: Option<&str>,
    state: WidgetState,
) {
    let c = &ctx.theme.colors;
    let bg = if state == WidgetState::Disabled {
        c.disabled_fill
    } else {
        c.surface_subtle
    };
    let border = match state {
        WidgetState::Focused => c.accent,
        WidgetState::Hover => c.border_strong,
        _ => c.border_subtle,
    };
    ctx.surf.fill_rounded_rect(r, Radius::MD, bg, 255);
    ctx.surf.stroke_rounded_rect(r, Radius::MD, border, 255);
    if state == WidgetState::Focused {
        ctx.surf
            .stroke_rounded_rect(r.expand(1), Radius::MD + 1, c.accent, 110);
    }

    let mut tx = r.x0 + Spacing::MD;
    if let Some(ic) = leading_icon {
        let ir = Rect::new(tx, r.y0 + (r.height() - 16) / 2, 16, 16);
        draw_icon(ctx.surf, ic, ir, c.text_muted);
        tx += 22;
    }

    let mut right_limit = r.x1 - Spacing::MD;
    if let Some(sc) = shortcut {
        let sc_style = TextStyle::mono(TypeScale::CAPTION);
        let sc_w = ctx.fonts.measure(sc, sc_style);
        let sc_x = right_limit - sc_w;
        ctx.fonts
            .draw_text_vcenter(ctx.surf, sc_x, r, sc, sc_style, c.text_muted);
        right_limit = sc_x - Spacing::SM;
    }

    let style = TextStyle::mono(TypeScale::UI);
    let max_w = (right_limit - tx).max(0);
    if value.is_empty() {
        let ph = ctx.fonts.truncate(placeholder, style, max_w);
        ctx.fonts
            .draw_text_vcenter(ctx.surf, tx, r, &ph, style, c.text_muted);
        if state == WidgetState::Focused {
            ctx.surf
                .fill_rect(Rect::new(tx, r.y0 + 7, 1, r.height() - 14), c.accent);
        }
    } else {
        let shown = ctx.fonts.truncate(value, style, max_w);
        let end_x = ctx.fonts.draw_text_vcenter(
            ctx.surf,
            tx,
            r,
            &shown,
            style,
            if state == WidgetState::Disabled {
                c.disabled_text
            } else {
                c.text_primary
            },
        );
        if state == WidgetState::Focused && end_x + 2 < right_limit {
            ctx.surf
                .fill_rect(Rect::new(end_x + 1, r.y0 + 7, 1, r.height() - 14), c.accent);
        }
    }
}

/// Sidebar or list row with optional icon, primary text, and optional right-aligned detail/badge.
pub fn draw_list_item(
    ctx: &mut DrawCtx<'_>,
    r: Rect,
    icon: Option<Icon>,
    label: &str,
    detail: Option<&str>,
    state: WidgetState,
    danger: bool,
) {
    let c = &ctx.theme.colors;
    let (bg, fg, ic_col) = match state {
        WidgetState::Selected => (Some(c.accent_subtle), c.accent, c.accent),
        WidgetState::Pressed => (Some(c.pressed_fill), c.text_primary, c.text_primary),
        WidgetState::Hover => (Some(c.hover_fill), c.text_primary, c.text_primary),
        WidgetState::Disabled => (None, c.disabled_text, c.disabled_text),
        _ => (
            None,
            if danger {
                c.danger_text
            } else {
                c.text_primary
            },
            if danger {
                c.danger_text
            } else {
                c.text_secondary
            },
        ),
    };
    if let Some(fill) = bg {
        ctx.surf.fill_rounded_rect(r, Radius::SM, fill, 255);
    }

    let mut tx = r.x0 + Spacing::SM;
    if let Some(ic) = icon {
        let ir = Rect::new(tx, r.y0 + (r.height() - 15) / 2, 15, 15);
        draw_icon(ctx.surf, ic, ir, ic_col);
        tx += 22;
    }

    let mut right = r.x1 - Spacing::SM;
    if let Some(det) = detail {
        let dstyle = TextStyle::mono(TypeScale::CAPTION);
        let dw = ctx.fonts.measure(det, dstyle);
        ctx.fonts
            .draw_text_vcenter(ctx.surf, right - dw, r, det, dstyle, c.text_muted);
        right -= dw + Spacing::SM;
    }

    let style = TextStyle::mono(TypeScale::UI);
    let shown = ctx.fonts.truncate(label, style, (right - tx).max(0));
    ctx.fonts
        .draw_text_vcenter(ctx.surf, tx, r, &shown, style, fg);
}

/// Subtle vertical scrollbar thumb inside `track`.
pub fn draw_scrollbar(
    ctx: &mut DrawCtx<'_>,
    track: Rect,
    total_items: usize,
    visible_items: usize,
    scroll: usize,
) {
    if total_items <= visible_items || visible_items == 0 || track.height() < 16 {
        return;
    }
    let ratio = visible_items as f32 / total_items as f32;
    let thumb_h = ((track.height() as f32 * ratio).round() as i32).clamp(20, track.height());
    let max_scroll = total_items.saturating_sub(visible_items).max(1);
    let frac = (scroll.min(max_scroll) as f32) / max_scroll as f32;
    let thumb_y = track.y0 + ((track.height() - thumb_h) as f32 * frac).round() as i32;
    let thumb = Rect::new(track.x0 + 1, thumb_y, (track.width() - 2).max(3), thumb_h);
    ctx.surf
        .fill_rounded_rect(thumb, Radius::PILL, ctx.theme.colors.border_strong, 200);
}

/// Centered modal dialog card with title, body text, and primary/secondary action buttons.
#[allow(clippy::too_many_arguments)]
pub fn draw_dialog(
    ctx: &mut DrawCtx<'_>,
    r: Rect,
    title: &str,
    body: &str,
    primary_label: &str,
    secondary_label: &str,
) -> (Rect, Rect) {
    let c = &ctx.theme.colors;
    draw_popover(ctx, r, Radius::LG, true);
    let inner = r.inset(crate::geom::Insets::all(Spacing::LG));
    ctx.fonts.draw_text(
        ctx.surf,
        inner.x0,
        inner.y0,
        title,
        TextStyle::sans_semibold(TypeScale::HEADING),
        c.text_primary,
    );
    ctx.fonts.draw_text(
        ctx.surf,
        inner.x0,
        inner.y0 + 26,
        body,
        TextStyle::sans(TypeScale::BODY),
        c.text_secondary,
    );
    let btn_h = 30;
    let btn_w = 88;
    let by = inner.y1 - btn_h;
    let primary_r = Rect::new(inner.x1 - btn_w, by, btn_w, btn_h);
    let secondary_r = Rect::new(primary_r.x0 - Spacing::SM - btn_w, by, btn_w, btn_h);
    draw_button(
        ctx,
        secondary_r,
        secondary_label,
        ButtonVariant::Secondary,
        WidgetState::Normal,
    );
    draw_button(
        ctx,
        primary_r,
        primary_label,
        ButtonVariant::Primary,
        WidgetState::Normal,
    );
    (primary_r, secondary_r)
}

/// Geometry returned by `draw_window_frame` for consistent hit-testing and content clipping.
#[derive(Clone, Copy, Debug)]
pub struct WindowChromeLayout {
    pub titlebar: Rect,
    pub content: Rect,
    pub btn_minimize: Rect,
    pub btn_maximize: Rect,
    pub btn_close: Rect,
    pub resize_grip: Rect,
}

pub const WINDOW_TITLE_H: i32 = 34;

impl WindowChromeLayout {
    pub fn compute(r: Rect) -> Self {
        let titlebar = Rect::new(r.x0, r.y0, r.width(), WINDOW_TITLE_H);
        // Keep rectangular app fills within the opaque part of the lower corners.
        let content = Rect::from_edges(
            r.x0 + 1,
            r.y0 + WINDOW_TITLE_H,
            r.x1 - 1,
            r.y1 - Spacing::SM,
        );
        let bw = 24;
        let bh = 22;
        let by = r.y0 + (WINDOW_TITLE_H - bh) / 2;
        let btn_close = Rect::new(r.x1 - 8 - bw, by, bw, bh);
        let btn_maximize = Rect::new(btn_close.x0 - 4 - bw, by, bw, bh);
        let btn_minimize = Rect::new(btn_maximize.x0 - 4 - bw, by, bw, bh);
        let resize_grip = Rect::new(r.x1 - 16, r.y1 - 16, 16, 16);
        Self {
            titlebar,
            content,
            btn_minimize,
            btn_maximize,
            btn_close,
            resize_grip,
        }
    }
}

/// Render a refined macOS Sequoia-inspired native window frame with shadow, titlebar,
/// app icon, OpenMono SemiBold title, subtle `− □ ×` controls, and active/inactive state.
pub fn draw_window_frame(
    ctx: &mut DrawCtx<'_>,
    r: Rect,
    icon: Icon,
    title: &str,
    active: bool,
    pointer: (i32, i32),
) -> WindowChromeLayout {
    let c = &ctx.theme.colors;
    let layout = WindowChromeLayout::compute(r);

    // 1. Restrained drop shadow
    let elev = if active {
        Elevation::WINDOW_ACTIVE
    } else {
        Elevation::WINDOW_INACTIVE
    };
    // The body and title bar below cover every pixel the shadow can skip.
    ctx.surf
        .draw_shadow_under_opaque(r, Radius::LG, elev, c.shadow_color);

    // 2. Opaque window body (application content stays opaque for readability & performance)
    let body_bg = if active {
        c.surface
    } else {
        c.surface_inactive
    };
    ctx.surf.with_clip(
        Rect::from_edges(r.x0, layout.titlebar.y1, r.x1, r.y1),
        |s| s.fill_rounded_rect(r, Radius::LG, body_bg, 255),
    );

    // 3. Titlebar band shares the corner edge with the window body.
    let tb_bg = if active {
        c.titlebar_active
    } else {
        c.titlebar_inactive
    };
    ctx.surf.with_clip(layout.titlebar, |s| {
        s.fill_rounded_rect(r, Radius::LG, tb_bg, 255);
    });
    // Hairline divider below titlebar
    ctx.surf.fill_rect(
        Rect::new(r.x0 + 1, r.y0 + WINDOW_TITLE_H - 1, r.width() - 2, 1),
        c.separator,
    );

    // 4. App icon + OpenMono SemiBold title
    let title_fg = if active { c.text_primary } else { c.text_muted };
    let icon_fg = if active {
        c.text_secondary
    } else {
        c.text_muted
    };
    let ic_r = Rect::new(r.x0 + 12, r.y0 + (WINDOW_TITLE_H - 15) / 2, 15, 15);
    draw_icon(ctx.surf, icon, ic_r, icon_fg);
    let title_style = TextStyle::mono_semibold(TypeScale::UI);
    let max_tw = (layout.btn_minimize.x0 - (r.x0 + 36) - 8).max(0);
    let shown = ctx.fonts.truncate(title, title_style, max_tw);
    ctx.fonts.draw_text_vcenter(
        ctx.surf,
        r.x0 + 34,
        layout.titlebar,
        &shown,
        title_style,
        title_fg,
    );

    // 5. Window controls (−, □, ×)
    let (px, py) = pointer;
    for (btn_r, ic, is_close) in [
        (layout.btn_minimize, Icon::Minimize, false),
        (layout.btn_maximize, Icon::Maximize, false),
        (layout.btn_close, Icon::Close, true),
    ] {
        let hot = active && btn_r.contains(px, py);
        if hot {
            ctx.surf
                .fill_rounded_rect(btn_r, Radius::SM, c.hover_fill, 255);
        }
        let fg = if hot && is_close {
            c.danger_text
        } else if active {
            c.text_secondary
        } else {
            c.text_muted
        };
        let ir = Rect::new(
            btn_r.x0 + (btn_r.width() - 12) / 2,
            btn_r.y0 + (btn_r.height() - 12) / 2,
            12,
            12,
        );
        draw_icon(ctx.surf, ic, ir, fg);
    }

    // 6. Outer border (crisp hairline, slightly stronger when active)
    let border_col = if active {
        c.border_strong
    } else {
        c.border_inactive
    };
    ctx.surf.stroke_rounded_rect(r, Radius::LG, border_col, 255);

    // 7. Subtle resize grip lines in bottom-right corner when active
    if active {
        let gx = r.x1 - 4;
        let gy = r.y1 - 4;
        ctx.surf.draw_line(
            (gx - 8) as f32,
            gy as f32,
            gx as f32,
            (gy - 8) as f32,
            1.0,
            c.border_strong,
            140,
        );
        ctx.surf.draw_line(
            (gx - 4) as f32,
            gy as f32,
            gx as f32,
            (gy - 4) as f32,
            1.0,
            c.border_strong,
            140,
        );
    }

    layout
}
