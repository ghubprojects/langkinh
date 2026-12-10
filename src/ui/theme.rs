use eframe::egui;
use std::sync::Arc;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub canvas: egui::Color32,
    pub outer_border: egui::Color32,
    pub surface_hover: egui::Color32,
    pub recessed: egui::Color32,
    pub control_bg: egui::Color32,
    pub control_hover: egui::Color32,
    pub control_border: egui::Color32,
    pub divider: egui::Color32,
    pub text: egui::Color32,
    pub secondary: egui::Color32,
    pub muted: egui::Color32,
    pub accent: egui::Color32,
    pub danger: egui::Color32,
    pub success: egui::Color32,
}

impl Palette {
    pub fn from_ctx(ctx: &egui::Context) -> Self {
        if ctx.style().visuals.dark_mode {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn dark() -> Self {
        Self {
            canvas: egui::Color32::from_rgb(20, 21, 24),
            outer_border: egui::Color32::from_rgb(42, 45, 54),
            surface_hover: egui::Color32::from_rgb(30, 32, 38),
            recessed: egui::Color32::from_rgb(25, 27, 32),
            control_bg: egui::Color32::from_rgb(32, 35, 42),
            control_hover: egui::Color32::from_rgb(42, 46, 56),
            control_border: egui::Color32::from_rgb(48, 52, 64),
            divider: egui::Color32::from_rgb(38, 41, 50),
            text: egui::Color32::from_rgb(236, 238, 242),
            secondary: egui::Color32::from_rgb(160, 166, 180),
            muted: egui::Color32::from_rgb(110, 116, 133),
            accent: egui::Color32::from_rgb(91, 141, 239),
            danger: egui::Color32::from_rgb(229, 83, 83),
            success: egui::Color32::from_rgb(52, 179, 126),
        }
    }

    pub fn light() -> Self {
        Self {
            canvas: egui::Color32::from_rgb(255, 255, 255),
            outer_border: egui::Color32::from_rgb(220, 224, 232),
            surface_hover: egui::Color32::from_rgb(244, 245, 248),
            recessed: egui::Color32::from_rgb(247, 248, 250),
            control_bg: egui::Color32::from_rgb(241, 243, 247),
            control_hover: egui::Color32::from_rgb(230, 233, 240),
            control_border: egui::Color32::from_rgb(214, 218, 228),
            divider: egui::Color32::from_rgb(229, 231, 236),
            text: egui::Color32::from_rgb(20, 22, 26),
            secondary: egui::Color32::from_rgb(75, 82, 98),
            muted: egui::Color32::from_rgb(125, 133, 150),
            accent: egui::Color32::from_rgb(37, 99, 235),
            danger: egui::Color32::from_rgb(220, 38, 38),
            success: egui::Color32::from_rgb(21, 153, 96),
        }
    }
}

pub fn semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(Arc::from("semibold")))
}

pub fn apply_modern_style(ctx: &egui::Context, dark: bool) {
    let p = if dark {
        Palette::dark()
    } else {
        Palette::light()
    };
    let mut style = (*ctx.style()).clone();

    style.spacing.item_spacing = egui::vec2(6.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.scroll.bar_width = 4.0;
    style.spacing.scroll.handle_min_length = 24.0;

    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.window_fill = p.canvas;
    visuals.panel_fill = p.canvas;
    visuals.extreme_bg_color = p.recessed;
    visuals.faint_bg_color = p.recessed;
    visuals.window_corner_radius = egui::CornerRadius::ZERO;
    visuals.window_stroke = egui::Stroke::NONE;
    visuals.selection.bg_fill = p.accent.linear_multiply(0.28);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, p.accent);

    visuals.widgets.noninteractive.bg_fill = p.canvas;
    visuals.widgets.noninteractive.weak_bg_fill = p.recessed;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.divider);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.inactive.bg_fill = p.control_bg;
    visuals.widgets.inactive.weak_bg_fill = p.control_bg;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, p.control_border);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.hovered.bg_fill = p.control_hover;
    visuals.widgets.hovered.weak_bg_fill = p.control_hover;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, p.muted);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(4);

    visuals.widgets.active.bg_fill = p.surface_hover;
    visuals.widgets.active.weak_bg_fill = p.surface_hover;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(4);

    style.visuals = visuals;
    ctx.set_style(style);
}

pub fn draw_prism_mark(ui: &mut egui::Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(13.0, 13.0), egui::Sense::hover());
    let painter = ui.painter();
    let top = egui::pos2(rect.center().x, rect.top() + 1.5);
    let bl = egui::pos2(rect.left() + 1.5, rect.bottom() - 1.5);
    let br = egui::pos2(rect.right() - 1.5, rect.bottom() - 1.5);

    painter.add(egui::Shape::convex_polygon(
        vec![top, br, bl],
        p.accent.linear_multiply(0.20),
        egui::Stroke::new(1.3_f32, p.accent),
    ));
}

pub fn hairline(ui: &mut egui::Ui, p: &Palette) {
    let rect = ui.available_rect_before_wrap();
    let y = rect.top();
    ui.painter().line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        egui::Stroke::new(1.0_f32, p.divider),
    );
    ui.allocate_space(egui::vec2(0.0, 1.0));
}

pub fn ghost_button(ui: &mut egui::Ui, text: &str, active: bool, p: &Palette) -> egui::Response {
    let text_color = if active { p.accent } else { p.secondary };
    let fill = if active {
        p.accent.linear_multiply(0.14)
    } else {
        egui::Color32::TRANSPARENT
    };
    let stroke = if active {
        egui::Stroke::new(1.0_f32, p.accent.linear_multiply(0.45))
    } else {
        egui::Stroke::NONE
    };

    let btn = egui::Button::new(
        egui::RichText::new(text)
            .font(semibold(11.5))
            .color(text_color),
    )
    .fill(fill)
    .stroke(stroke)
    .corner_radius(egui::CornerRadius::same(4));

    ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn primary_button(ui: &mut egui::Ui, text: &str, enabled: bool, p: &Palette) -> egui::Response {
    let fill = if enabled { p.accent } else { p.control_bg };
    let fg = if enabled {
        egui::Color32::WHITE
    } else {
        p.muted
    };

    let btn = egui::Button::new(egui::RichText::new(text).font(semibold(11.5)).color(fg))
        .fill(fill)
        .stroke(egui::Stroke::NONE)
        .corner_radius(egui::CornerRadius::same(4));

    let resp = ui.add_enabled(enabled, btn);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

pub fn keycap(ui: &mut egui::Ui, label: &str, p: &Palette) {
    egui::Frame::new()
        .fill(p.recessed)
        .stroke(egui::Stroke::new(1.0_f32, p.control_border))
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(label)
                    .font(semibold(10.0))
                    .color(p.muted),
            );
        });
}

pub fn tag_label(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    egui::Frame::new()
        .fill(color.linear_multiply(0.14))
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).font(semibold(9.5)).color(color));
        });
}
