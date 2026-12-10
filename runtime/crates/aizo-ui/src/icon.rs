//! Lightweight geometric vector icons rendered natively onto `Surface`.
//! Keeps iconography crisp, monochrome, and resolution-independent with zero image assets.

use crate::geom::Rect;
use crate::surface::Surface;
use crate::tokens::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Folder,
    FolderFilled,
    File,
    Terminal,
    Diagnostics,
    Gallery,
    About,
    Search,
    Settings,
    Home,
    System,
    Close,
    Minimize,
    Maximize,
    Plus,
    ChevronLeft,
    ChevronRight,
    Power,
    Sun,
    Moon,
    Sparkle,
}

/// Draw a centered vector icon inside `r`.
pub fn draw_icon(surf: &mut Surface, icon: Icon, r: Rect, color: Color) {
    let s = r.width().min(r.height()) as f32;
    if s < 6.0 {
        return;
    }
    let cx = (r.x0 + r.x1) as f32 * 0.5;
    let cy = (r.y0 + r.y1) as f32 * 0.5;
    let u = s / 16.0; // normalized 16x16 coordinate grid
    let ox = cx - 8.0 * u;
    let oy = cy - 8.0 * u;
    let st = (1.35 * u).max(1.2);

    match icon {
        Icon::Close => {
            surf.draw_line(
                ox + 4.0 * u,
                oy + 4.0 * u,
                ox + 12.0 * u,
                oy + 12.0 * u,
                st,
                color,
                255,
            );
            surf.draw_line(
                ox + 12.0 * u,
                oy + 4.0 * u,
                ox + 4.0 * u,
                oy + 12.0 * u,
                st,
                color,
                255,
            );
        }
        Icon::Minimize => {
            surf.draw_line(ox + 3.5 * u, cy, ox + 12.5 * u, cy, st, color, 255);
        }
        Icon::Maximize => {
            let box_r = Rect::from_edges(
                (ox + 3.5 * u).round() as i32,
                (oy + 3.5 * u).round() as i32,
                (ox + 12.5 * u).round() as i32,
                (oy + 12.5 * u).round() as i32,
            );
            surf.stroke_rounded_rect(box_r, (1.5 * u).round() as i32, color, 255);
        }
        Icon::Plus => {
            surf.draw_line(cx, oy + 3.5 * u, cx, oy + 12.5 * u, st, color, 255);
            surf.draw_line(ox + 3.5 * u, cy, ox + 12.5 * u, cy, st, color, 255);
        }
        Icon::Search => {
            surf.stroke_circle(ox + 6.8 * u, oy + 6.8 * u, 4.2 * u, st, color, 255);
            surf.draw_line(
                ox + 10.0 * u,
                oy + 10.0 * u,
                ox + 13.5 * u,
                oy + 13.5 * u,
                st * 1.1,
                color,
                255,
            );
        }
        Icon::Settings => {
            surf.stroke_circle(cx, cy, 2.3 * u, st, color, 255);
            surf.stroke_circle(cx, cy, 4.8 * u, st * 0.9, color, 220);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (ca, sa) = (a.cos(), a.sin());
                surf.draw_line(
                    cx + ca * 4.7 * u,
                    cy + sa * 4.7 * u,
                    cx + ca * 6.6 * u,
                    cy + sa * 6.6 * u,
                    st * 1.15,
                    color,
                    255,
                );
            }
        }
        Icon::Folder => {
            let body = Rect::from_edges(
                (ox + 2.0 * u).round() as i32,
                (oy + 4.5 * u).round() as i32,
                (ox + 14.0 * u).round() as i32,
                (oy + 13.0 * u).round() as i32,
            );
            let tab = Rect::from_edges(
                (ox + 2.0 * u).round() as i32,
                (oy + 3.0 * u).round() as i32,
                (ox + 7.5 * u).round() as i32,
                (oy + 5.5 * u).round() as i32,
            );
            surf.stroke_rounded_rect(tab, (1.0 * u).round() as i32, color, 255);
            surf.stroke_rounded_rect(body, (1.5 * u).round() as i32, color, 255);
        }
        Icon::FolderFilled => {
            let tab = Rect::from_edges(
                (ox + 1.5 * u).round() as i32,
                (oy + 2.8 * u).round() as i32,
                (ox + 7.2 * u).round() as i32,
                (oy + 6.2 * u).round() as i32,
            );
            let body = Rect::from_edges(
                (ox + 1.5 * u).round() as i32,
                (oy + 4.5 * u).round() as i32,
                (ox + 14.5 * u).round() as i32,
                (oy + 13.2 * u).round() as i32,
            );
            surf.fill_rounded_rect(tab, (1.5 * u).round() as i32, color, 210);
            surf.fill_rounded_rect(body, (2.0 * u).round() as i32, color, 255);
        }
        Icon::File => {
            let body = Rect::from_edges(
                (ox + 3.5 * u).round() as i32,
                (oy + 2.0 * u).round() as i32,
                (ox + 12.5 * u).round() as i32,
                (oy + 14.0 * u).round() as i32,
            );
            surf.stroke_rounded_rect(body, (1.5 * u).round() as i32, color, 255);
            surf.draw_line(
                ox + 5.5 * u,
                oy + 6.0 * u,
                ox + 10.5 * u,
                oy + 6.0 * u,
                st * 0.8,
                color,
                180,
            );
            surf.draw_line(
                ox + 5.5 * u,
                oy + 9.0 * u,
                ox + 10.5 * u,
                oy + 9.0 * u,
                st * 0.8,
                color,
                180,
            );
        }
        Icon::Terminal => {
            let body = Rect::from_edges(
                (ox + 1.8 * u).round() as i32,
                (oy + 2.8 * u).round() as i32,
                (ox + 14.2 * u).round() as i32,
                (oy + 13.2 * u).round() as i32,
            );
            surf.stroke_rounded_rect(body, (2.0 * u).round() as i32, color, 255);
            surf.draw_line(
                ox + 4.5 * u,
                oy + 6.0 * u,
                ox + 7.2 * u,
                oy + 8.0 * u,
                st,
                color,
                255,
            );
            surf.draw_line(
                ox + 7.2 * u,
                oy + 8.0 * u,
                ox + 4.5 * u,
                oy + 10.0 * u,
                st,
                color,
                255,
            );
            surf.draw_line(
                ox + 8.5 * u,
                oy + 10.2 * u,
                ox + 11.5 * u,
                oy + 10.2 * u,
                st,
                color,
                255,
            );
        }
        Icon::Diagnostics => {
            let pts = [
                (2.0, 9.0),
                (5.0, 9.0),
                (6.8, 4.2),
                (9.2, 12.0),
                (11.0, 7.5),
                (14.0, 7.5),
            ];
            for w in pts.windows(2) {
                surf.draw_line(
                    ox + w[0].0 * u,
                    oy + w[0].1 * u,
                    ox + w[1].0 * u,
                    oy + w[1].1 * u,
                    st,
                    color,
                    255,
                );
            }
        }
        Icon::Gallery => {
            let r1 = Rect::from_edges(
                (ox + 2.0 * u).round() as i32,
                (oy + 2.0 * u).round() as i32,
                (ox + 7.2 * u).round() as i32,
                (oy + 7.2 * u).round() as i32,
            );
            let r2 = Rect::from_edges(
                (ox + 8.8 * u).round() as i32,
                (oy + 2.0 * u).round() as i32,
                (ox + 14.0 * u).round() as i32,
                (oy + 7.2 * u).round() as i32,
            );
            let r3 = Rect::from_edges(
                (ox + 2.0 * u).round() as i32,
                (oy + 8.8 * u).round() as i32,
                (ox + 7.2 * u).round() as i32,
                (oy + 14.0 * u).round() as i32,
            );
            let r4 = Rect::from_edges(
                (ox + 8.8 * u).round() as i32,
                (oy + 8.8 * u).round() as i32,
                (ox + 14.0 * u).round() as i32,
                (oy + 14.0 * u).round() as i32,
            );
            for rr in [r1, r2, r3, r4] {
                surf.stroke_rounded_rect(rr, (1.2 * u).round() as i32, color, 255);
            }
        }
        Icon::About => {
            surf.stroke_circle(cx, cy, 5.8 * u, st, color, 255);
            surf.fill_circle(cx, oy + 5.2 * u, 0.9 * u, color, 255);
            surf.draw_line(cx, oy + 7.5 * u, cx, oy + 11.2 * u, st, color, 255);
        }
        Icon::Home => {
            surf.draw_line(ox + 2.5 * u, oy + 7.8 * u, cx, oy + 2.6 * u, st, color, 255);
            surf.draw_line(
                cx,
                oy + 2.6 * u,
                ox + 13.5 * u,
                oy + 7.8 * u,
                st,
                color,
                255,
            );
            surf.draw_line(
                ox + 4.2 * u,
                oy + 7.2 * u,
                ox + 4.2 * u,
                oy + 13.2 * u,
                st,
                color,
                255,
            );
            surf.draw_line(
                ox + 11.8 * u,
                oy + 7.2 * u,
                ox + 11.8 * u,
                oy + 13.2 * u,
                st,
                color,
                255,
            );
            surf.draw_line(
                ox + 4.2 * u,
                oy + 13.2 * u,
                ox + 11.8 * u,
                oy + 13.2 * u,
                st,
                color,
                255,
            );
        }
        Icon::System => {
            let body = Rect::from_edges(
                (ox + 2.5 * u).round() as i32,
                (oy + 4.0 * u).round() as i32,
                (ox + 13.5 * u).round() as i32,
                (oy + 12.5 * u).round() as i32,
            );
            surf.stroke_rounded_rect(body, (2.0 * u).round() as i32, color, 255);
            surf.draw_line(
                ox + 3.5 * u,
                oy + 9.0 * u,
                ox + 12.5 * u,
                oy + 9.0 * u,
                st * 0.85,
                color,
                220,
            );
            surf.fill_circle(ox + 5.5 * u, oy + 10.7 * u, 0.8 * u, color, 255);
        }
        Icon::ChevronLeft => {
            surf.draw_line(
                ox + 10.0 * u,
                oy + 3.5 * u,
                ox + 5.5 * u,
                cy,
                st,
                color,
                255,
            );
            surf.draw_line(
                ox + 5.5 * u,
                cy,
                ox + 10.0 * u,
                oy + 12.5 * u,
                st,
                color,
                255,
            );
        }
        Icon::ChevronRight => {
            surf.draw_line(
                ox + 6.0 * u,
                oy + 3.5 * u,
                ox + 10.5 * u,
                cy,
                st,
                color,
                255,
            );
            surf.draw_line(
                ox + 10.5 * u,
                cy,
                ox + 6.0 * u,
                oy + 12.5 * u,
                st,
                color,
                255,
            );
        }
        Icon::Power => {
            surf.stroke_circle(cx, cy + 0.6 * u, 4.8 * u, st, color, 255);
            surf.draw_line(cx, oy + 2.2 * u, cx, oy + 7.8 * u, st, color, 255);
        }
        Icon::Sun => {
            surf.stroke_circle(cx, cy, 3.0 * u, st, color, 255);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (ca, sa) = (a.cos(), a.sin());
                surf.draw_line(
                    cx + ca * 4.8 * u,
                    cy + sa * 4.8 * u,
                    cx + ca * 6.5 * u,
                    cy + sa * 6.5 * u,
                    st * 0.9,
                    color,
                    255,
                );
            }
        }
        Icon::Moon => {
            surf.stroke_circle(cx, cy, 4.8 * u, st, color, 255);
            surf.fill_circle(cx + 2.2 * u, cy - 1.2 * u, 1.4 * u, color, 90);
        }
        Icon::Sparkle => {
            surf.draw_line(cx, oy + 2.5 * u, cx, oy + 13.5 * u, st, color, 255);
            surf.draw_line(ox + 2.5 * u, cy, ox + 13.5 * u, cy, st, color, 255);
            surf.fill_circle(cx, cy, 2.0 * u, color, 255);
        }
    }
}
