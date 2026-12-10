use crate::ui::theme::Palette;
use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Pin,
    PinFilled,
    Sliders,
    Close,
    Edit,
    Refresh,
    Copy,
    Clipboard,
    Eye,
    EyeOff,
    Send,
    Reset,
    Check,
    Alert,
}

pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    active: bool,
    tooltip: &str,
    p: &Palette,
) -> egui::Response {
    let size = egui::vec2(26.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    if ui.is_rect_visible(rect) {
        let bg = if active {
            p.accent.linear_multiply(0.16)
        } else if resp.hovered() {
            p.surface_hover
        } else {
            egui::Color32::TRANSPARENT
        };

        if bg != egui::Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(4), bg);
        }

        let fg = if active {
            p.accent
        } else if resp.hovered() {
            p.text
        } else {
            p.muted
        };

        let icon_rect = if rect.width() >= 14.0 && rect.height() >= 14.0 {
            rect.shrink(6.0)
        } else {
            rect
        };
        draw_icon(ui.painter(), icon_rect, icon, fg);
    }

    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

pub fn draw_icon(painter: &egui::Painter, rect: egui::Rect, icon: Icon, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.35_f32, color);
    let thin = egui::Stroke::new(1.25_f32, color);
    let cx = rect.center().x;
    let cy = rect.center().y;
    let w = rect.width();
    let h = rect.height();
    let p = |nx: f32, ny: f32| egui::pos2(rect.left() + nx * w, rect.top() + ny * h);

    match icon {
        Icon::Close => {
            painter.line_segment([p(0.20, 0.20), p(0.80, 0.80)], stroke);
            painter.line_segment([p(0.80, 0.20), p(0.20, 0.80)], stroke);
        }
        Icon::Check => {
            painter.add(egui::Shape::line(
                vec![p(0.16, 0.54), p(0.40, 0.78), p(0.84, 0.24)],
                stroke,
            ));
        }
        Icon::Pin | Icon::PinFilled => {
            let head = vec![p(0.32, 0.16), p(0.68, 0.16), p(0.62, 0.45), p(0.38, 0.45)];
            let brim = vec![p(0.38, 0.45), p(0.62, 0.45), p(0.78, 0.60), p(0.22, 0.60)];
            if icon == Icon::PinFilled {
                let fill = color.linear_multiply(0.32);
                painter.add(egui::Shape::convex_polygon(head.clone(), fill, thin));
                painter.add(egui::Shape::convex_polygon(brim.clone(), fill, thin));
            } else {
                painter.add(egui::Shape::closed_line(head, thin));
                painter.add(egui::Shape::closed_line(brim, thin));
            }
            painter.line_segment([p(0.50, 0.60), p(0.50, 0.90)], stroke);
        }
        Icon::Sliders => {
            for (y, knob_x) in [(0.24, 0.34), (0.50, 0.68), (0.76, 0.42)] {
                painter.line_segment([p(0.12, y), p(0.88, y)], thin);
                painter.circle_filled(p(knob_x, y), (w * 0.10).max(1.8), color);
            }
        }
        Icon::Edit => {
            painter.add(egui::Shape::closed_line(
                vec![
                    p(0.20, 0.64),
                    p(0.68, 0.16),
                    p(0.84, 0.32),
                    p(0.36, 0.80),
                    p(0.16, 0.84),
                ],
                thin,
            ));
            painter.line_segment([p(0.58, 0.26), p(0.74, 0.42)], thin);
        }
        Icon::Refresh | Icon::Reset => {
            let r = (w.min(h) * 0.36).max(3.5);
            let mut pts = Vec::with_capacity(18);
            for i in 0..=16 {
                let t = i as f32 / 16.0;
                let angle = -0.3 + t * 4.85;
                pts.push(egui::pos2(cx + r * angle.cos(), cy + r * angle.sin()));
            }
            painter.add(egui::Shape::line(pts, stroke));
            // Mũi tên ở điểm cuối cung
            let tip = egui::pos2(cx + r * (-0.3_f32).cos(), cy + r * (-0.3_f32).sin());
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(tip.x - 3.6, tip.y - 0.8),
                    tip,
                    egui::pos2(tip.x + 0.6, tip.y - 3.8),
                ],
                thin,
            ));
        }
        Icon::Copy => {
            let back = egui::Rect::from_min_max(p(0.32, 0.14), p(0.86, 0.68));
            painter.line_segment([back.left_top(), back.right_top()], thin);
            painter.line_segment([back.right_top(), back.right_bottom()], thin);
            let front = egui::Rect::from_min_max(p(0.14, 0.32), p(0.68, 0.86));
            painter.rect_stroke(front, 1.5_f32, thin, egui::StrokeKind::Inside);
        }
        Icon::Clipboard => {
            let board = egui::Rect::from_min_max(p(0.20, 0.22), p(0.80, 0.88));
            painter.rect_stroke(board, 1.5_f32, thin, egui::StrokeKind::Inside);
            let clip = egui::Rect::from_min_max(p(0.36, 0.12), p(0.64, 0.28));
            painter.rect_stroke(clip, 1.0_f32, thin, egui::StrokeKind::Inside);
            painter.line_segment([p(0.34, 0.48), p(0.66, 0.48)], thin);
            painter.line_segment([p(0.34, 0.66), p(0.58, 0.66)], thin);
        }
        Icon::Eye | Icon::EyeOff => {
            let top = vec![
                p(0.10, 0.50),
                p(0.30, 0.26),
                p(0.50, 0.22),
                p(0.70, 0.26),
                p(0.90, 0.50),
            ];
            let bot = vec![
                p(0.10, 0.50),
                p(0.30, 0.74),
                p(0.50, 0.78),
                p(0.70, 0.74),
                p(0.90, 0.50),
            ];
            painter.add(egui::Shape::line(top, thin));
            painter.add(egui::Shape::line(bot, thin));
            painter.circle_stroke(egui::pos2(cx, cy), (w * 0.15).max(2.0), thin);
            if icon == Icon::EyeOff {
                painter.line_segment([p(0.18, 0.82), p(0.82, 0.18)], stroke);
            }
        }
        Icon::Send => {
            painter.add(egui::Shape::line(
                vec![p(0.16, 0.50), p(0.84, 0.50)],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![p(0.56, 0.22), p(0.84, 0.50), p(0.56, 0.78)],
                stroke,
            ));
        }
        Icon::Alert => {
            painter.circle_stroke(egui::pos2(cx, cy), (w * 0.40).max(4.5), stroke);
            painter.line_segment([p(0.50, 0.28), p(0.50, 0.56)], stroke);
            painter.circle_filled(p(0.50, 0.72), 1.0, color);
        }
    }
}
