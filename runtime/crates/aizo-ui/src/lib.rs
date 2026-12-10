//! AiZO UI Kit — lightweight native Rust UI framework for AiZO OS.
//!
//! Zero `unsafe` code. Decoupled from DRM/KMS and evdev so multiple native applications
//! (desktop shell, component gallery, future tools) share one visual language and renderer.

#![forbid(unsafe_code)]

mod bitmap_font;
pub mod font;
pub mod gallery;
pub mod geom;
pub mod icon;
pub mod layout;
pub mod material;
pub mod surface;
pub mod tokens;
pub mod widgets;

pub use font::{FontEngine, FontFamily, FontWeight, LineMetrics, TextStyle, TypeScale};
pub use gallery::{GalleryEvent, GalleryState};
pub use geom::{Insets, Point, Rect, Size};
pub use icon::{Icon, draw_icon};
pub use layout::{Align, Grid, HStack, SplitPane, VStack};
pub use material::{BlurPolicy, Material, MaterialDepth, MaterialEngine};
pub use surface::Surface;
pub use tokens::{Color, Elevation, Opacity, Palette, Radius, Spacing, Theme, ThemeMode};
pub use widgets::{
    ButtonVariant, DrawCtx, WINDOW_TITLE_H, WidgetState, WindowChromeLayout, draw_button,
    draw_captured_popover, draw_card, draw_dialog, draw_icon_button, draw_list_item, draw_popover,
    draw_scrollbar, draw_segmented_control, draw_separator, draw_text_input, draw_toggle,
    draw_window_frame,
};
