use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, PathBuilder, Pixmap,
    Point, SpreadMode, Stroke, Transform,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Settings,
    Bell,
    Phone,
    Wifi,
    Bluetooth,
    Brightness,
    Volume,
    VolumeMuted,
    DoNotDisturb,
    DarkMode,
    KeepAwake,
    Airplane,
    Hotspot,
    NightLight,
    Captions,
    Gamepad,
    ChevronRight,
    ChevronLeft,
    Lock,
    Check,
    Refresh,
    Mic,
    Drives,
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    Project,
    Accessibility,
}

fn fill_paint(color: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color);
    p.anti_alias = true;
    p
}

fn stroke_style(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

/// Draw a vector icon centered in a box at `(x, y)` of size `size x size`.
/// Coordinates inside each helper are authored on a 24x24 grid.
pub fn draw_icon(pixmap: &mut Pixmap, icon: Icon, x: f32, y: f32, size: f32, color: Color) {
    let s = size / 24.0;
    let tf = Transform::from_translate(x, y).pre_scale(s, s);
    let paint = fill_paint(color);

    match icon {
        Icon::Settings => {
            let mut pb = PathBuilder::new();
            let cx = 12.0;
            let cy = 12.0;
            let teeth = 8;
            for i in 0..(teeth * 4) {
                let a = (i as f32) * std::f32::consts::TAU / ((teeth * 4) as f32);
                let r = match i % 4 {
                    1 | 2 => 10.2,
                    _ => 7.6,
                };
                let px = cx + a.cos() * r;
                let py = cy + a.sin() * r;
                if i == 0 {
                    pb.move_to(px, py);
                } else {
                    pb.line_to(px, py);
                }
            }
            pb.close();
            // Inner cutout using even-odd fill
            pb.push_circle(cx, cy, 3.2);
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::EvenOdd, tf, None);
            }
        }
        Icon::Bell => {
            let mut pb = PathBuilder::new();
            pb.move_to(12.0, 2.5);
            pb.line_to(12.0, 4.4);
            pb.move_to(6.2, 10.2);
            pb.cubic_to(6.2, 6.2, 8.8, 4.4, 12.0, 4.4);
            pb.cubic_to(15.2, 4.4, 17.8, 6.2, 17.8, 10.2);
            pb.cubic_to(17.8, 13.6, 18.8, 15.6, 20.0, 17.2);
            pb.line_to(4.0, 17.2);
            pb.cubic_to(5.2, 15.6, 6.2, 13.6, 6.2, 10.2);
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
            let mut pb2 = PathBuilder::new();
            pb2.push_circle(12.0, 19.3, 2.1);
            if let Some(path) = pb2.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
        }
        Icon::Phone => {
            let mut pb = PathBuilder::new();
            rounded_rect_path(&mut pb, 6.5, 2.8, 11.0, 18.4, 2.4);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.8), tf, None);
            }
            let mut pb2 = PathBuilder::new();
            pb2.move_to(10.5, 18.4);
            pb2.line_to(13.5, 18.4);
            if let Some(path) = pb2.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.7), tf, None);
            }
        }
        Icon::Wifi => {
            let st = stroke_style(2.1);
            for r in [11.2_f32, 7.6, 4.2] {
                let mut pb = PathBuilder::new();
                arc_path(&mut pb, 12.0, 18.2, r, -135.0_f32.to_radians(), -45.0_f32.to_radians(), 18);
                if let Some(path) = pb.finish() {
                    pixmap.stroke_path(&path, &paint, &st, tf, None);
                }
            }
            let mut pb = PathBuilder::new();
            pb.push_circle(12.0, 18.5, 1.55);
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
        }
        Icon::Bluetooth => {
            let mut pb = PathBuilder::new();
            pb.move_to(7.0, 7.5);
            pb.line_to(17.0, 16.5);
            pb.line_to(12.0, 21.0);
            pb.line_to(12.0, 3.0);
            pb.line_to(17.0, 7.5);
            pb.line_to(7.0, 16.5);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.9), tf, None);
            }
        }
        Icon::Brightness => {
            let mut pb = PathBuilder::new();
            pb.push_circle(12.0, 12.0, 4.2);
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
            let st = stroke_style(1.9);
            let mut pb = PathBuilder::new();
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                pb.move_to(12.0 + a.cos() * 6.8, 12.0 + a.sin() * 6.8);
                pb.line_to(12.0 + a.cos() * 9.8, 12.0 + a.sin() * 9.8);
            }
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &st, tf, None);
            }
        }
        Icon::Volume => {
            let mut pb = PathBuilder::new();
            pb.move_to(3.0, 9.2);
            pb.line_to(7.2, 9.2);
            pb.line_to(12.2, 4.8);
            pb.line_to(12.2, 19.2);
            pb.line_to(7.2, 14.8);
            pb.line_to(3.0, 14.8);
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
            let st = stroke_style(1.9);
            for r in [4.2_f32, 7.6] {
                let mut pb = PathBuilder::new();
                arc_path(&mut pb, 12.5, 12.0, r, -45.0_f32.to_radians(), 45.0_f32.to_radians(), 12);
                if let Some(path) = pb.finish() {
                    pixmap.stroke_path(&path, &paint, &st, tf, None);
                }
            }
        }
        Icon::VolumeMuted => {
            let mut pb = PathBuilder::new();
            pb.move_to(3.0, 9.2);
            pb.line_to(7.2, 9.2);
            pb.line_to(12.2, 4.8);
            pb.line_to(12.2, 19.2);
            pb.line_to(7.2, 14.8);
            pb.line_to(3.0, 14.8);
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
            let mut pb = PathBuilder::new();
            pb.move_to(15.5, 9.0);
            pb.line_to(21.0, 14.5);
            pb.move_to(21.0, 9.0);
            pb.line_to(15.5, 14.5);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.9), tf, None);
            }
        }
        Icon::DoNotDisturb => {
            // Crescent moon using even-odd overlap? Better: direct crescent polygon approximation
            let mut pb = PathBuilder::new();
            let outer_r = 8.4_f32;
            let cx = 11.4;
            let cy = 12.6;
            let start = -68.0_f32.to_radians();
            let end = 200.0_f32.to_radians();
            let steps = 28;
            for i in 0..=steps {
                let a = start + (end - start) * (i as f32 / steps as f32);
                let px = cx + a.cos() * outer_r;
                let py = cy + a.sin() * outer_r;
                if i == 0 {
                    pb.move_to(px, py);
                } else {
                    pb.line_to(px, py);
                }
            }
            // Inner curve back
            let icx = 14.4;
            let icy = 9.4;
            let ir = 6.6_f32;
            let istart = 152.0_f32.to_radians();
            let iend = -6.0_f32.to_radians();
            for i in 0..=steps {
                let a = istart + (iend - istart) * (i as f32 / steps as f32);
                pb.line_to(icx + a.cos() * ir, icy + a.sin() * ir);
            }
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
            // Small stars
            draw_diamond(pixmap, 18.2, 6.2, 2.0, &paint, tf);
            draw_diamond(pixmap, 14.8, 4.2, 1.3, &paint, tf);
        }
        Icon::DarkMode => {
            // Outer circle + filled left half
            let mut pb = PathBuilder::new();
            pb.push_circle(12.0, 12.0, 8.6);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.8), tf, None);
            }
            let mut pb = PathBuilder::new();
            arc_path(&mut pb, 12.0, 12.0, 8.6, 90.0_f32.to_radians(), 270.0_f32.to_radians(), 20);
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
        }
        Icon::KeepAwake => {
            // Cup body
            let mut pb = PathBuilder::new();
            pb.move_to(5.0, 9.5);
            pb.line_to(16.5, 9.5);
            pb.line_to(15.6, 15.8);
            pb.cubic_to(15.3, 17.6, 13.8, 18.5, 10.75, 18.5);
            pb.cubic_to(7.7, 18.5, 6.2, 17.6, 5.9, 15.8);
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
            // Handle
            let mut pb = PathBuilder::new();
            arc_path(&mut pb, 16.4, 12.8, 2.6, -75.0_f32.to_radians(), 80.0_f32.to_radians(), 10);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.8), tf, None);
            }
            // Saucer
            let mut pb = PathBuilder::new();
            pb.move_to(4.2, 20.5);
            pb.line_to(18.0, 20.5);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.9), tf, None);
            }
            // Steam lines
            let st = stroke_style(1.5);
            for sx in [8.2_f32, 11.2, 14.0] {
                let mut pb = PathBuilder::new();
                pb.move_to(sx, 7.2);
                pb.cubic_to(sx - 1.0, 5.6, sx + 1.0, 4.4, sx, 2.8);
                if let Some(path) = pb.finish() {
                    pixmap.stroke_path(&path, &paint, &st, tf, None);
                }
            }
        }
        Icon::Airplane => {
            let mut pb = PathBuilder::new();
            pb.move_to(21.2, 16.2);
            pb.line_to(21.2, 14.2);
            pb.line_to(13.6, 9.6);
            pb.line_to(13.6, 4.2);
            pb.cubic_to(13.6, 2.9, 12.8, 2.2, 12.0, 2.2);
            pb.cubic_to(11.2, 2.2, 10.4, 2.9, 10.4, 4.2);
            pb.line_to(10.4, 9.6);
            pb.line_to(2.8, 14.2);
            pb.line_to(2.8, 16.2);
            pb.line_to(10.4, 13.8);
            pb.line_to(10.4, 18.6);
            pb.line_to(8.0, 20.2);
            pb.line_to(8.0, 21.8);
            pb.line_to(12.0, 20.5);
            pb.line_to(16.0, 21.8);
            pb.line_to(16.0, 20.2);
            pb.line_to(13.6, 18.6);
            pb.line_to(13.6, 13.8);
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
        }
        Icon::Hotspot => {
            let st = stroke_style(1.8);
            let mut pb = PathBuilder::new();
            pb.push_circle(12.0, 10.2, 2.0);
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
            for r in [5.0_f32, 8.2] {
                let mut pb = PathBuilder::new();
                arc_path(&mut pb, 12.0, 10.2, r, 145.0_f32.to_radians(), 395.0_f32.to_radians(), 22);
                if let Some(path) = pb.finish() {
                    pixmap.stroke_path(&path, &paint, &st, tf, None);
                }
            }
            let mut pb = PathBuilder::new();
            pb.move_to(12.0, 12.2);
            pb.line_to(12.0, 21.0);
            pb.move_to(9.0, 21.0);
            pb.line_to(12.0, 13.5);
            pb.line_to(15.0, 21.0);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &st, tf, None);
            }
        }
        Icon::NightLight => {
            // Horizon line
            let st = stroke_style(1.9);
            let mut pb = PathBuilder::new();
            pb.move_to(2.8, 16.5);
            pb.line_to(21.2, 16.5);
            pb.move_to(6.0, 19.8);
            pb.line_to(18.0, 19.8);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &st, tf, None);
            }
            // Half sun
            let mut pb = PathBuilder::new();
            arc_path(&mut pb, 12.0, 16.2, 4.8, std::f32::consts::PI, std::f32::consts::TAU, 18);
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
            // Rays
            let mut pb = PathBuilder::new();
            for deg in [-150.0_f32, -120.0, -90.0, -60.0, -30.0] {
                let a = deg.to_radians();
                pb.move_to(12.0 + a.cos() * 6.8, 16.2 + a.sin() * 6.8);
                pb.line_to(12.0 + a.cos() * 9.5, 16.2 + a.sin() * 9.5);
            }
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.8), tf, None);
            }
        }
        Icon::Captions => {
            let mut pb = PathBuilder::new();
            rounded_rect_path(&mut pb, 2.5, 4.5, 19.0, 13.5, 3.0);
            // Tail
            pb.move_to(6.2, 17.6);
            pb.line_to(5.2, 21.0);
            pb.line_to(10.0, 17.6);
            pb.close();
            // Two transparent lines inside (cut out with even-odd)
            pb.push_rect(tiny_skia::Rect::from_xywh(6.2, 8.8, 11.6, 1.9).unwrap());
            pb.push_rect(tiny_skia::Rect::from_xywh(6.2, 12.4, 7.6, 1.9).unwrap());
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::EvenOdd, tf, None);
            }
        }
        Icon::Gamepad => {
            let mut pb = PathBuilder::new();
            rounded_rect_path(&mut pb, 2.5, 6.5, 19.0, 11.5, 5.2);
            // D-pad cutout
            pb.push_rect(tiny_skia::Rect::from_xywh(6.2, 11.3, 4.8, 1.8).unwrap());
            pb.push_rect(tiny_skia::Rect::from_xywh(7.7, 9.8, 1.8, 4.8).unwrap());
            // Action buttons cutout
            pb.push_circle(16.0, 10.6, 1.25);
            pb.push_circle(18.0, 12.8, 1.25);
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::EvenOdd, tf, None);
            }
        }
        Icon::ChevronRight => {
            let mut pb = PathBuilder::new();
            pb.move_to(9.0, 5.0);
            pb.line_to(16.0, 12.0);
            pb.line_to(9.0, 19.0);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.9), tf, None);
            }
        }
        Icon::ChevronLeft => {
            let mut pb = PathBuilder::new();
            pb.move_to(15.0, 5.0);
            pb.line_to(8.0, 12.0);
            pb.line_to(15.0, 19.0);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.9), tf, None);
            }
        }
        Icon::Lock => {
            let mut pb = PathBuilder::new();
            rounded_rect_path(&mut pb, 5.5, 10.5, 13.0, 10.2, 2.0);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.8), tf, None);
            }
            let mut pb = PathBuilder::new();
            pb.move_to(8.0, 10.5);
            pb.line_to(8.0, 7.2);
            arc_path(&mut pb, 12.0, 7.2, 4.0, std::f32::consts::PI, std::f32::consts::TAU, 12);
            pb.line_to(16.0, 10.5);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.8), tf, None);
            }
        }
        Icon::Check => {
            let mut pb = PathBuilder::new();
            pb.move_to(4.5, 12.2);
            pb.line_to(9.5, 17.2);
            pb.line_to(19.5, 6.2);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(2.3), tf, None);
            }
        }
        Icon::Refresh => {
            let mut pb = PathBuilder::new();
            arc_path(&mut pb, 12.0, 12.0, 7.6, -40.0_f32.to_radians(), 260.0_f32.to_radians(), 24);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.9), tf, None);
            }
            let mut pb = PathBuilder::new();
            pb.move_to(15.2, 4.2);
            pb.line_to(19.4, 7.2);
            pb.line_to(14.8, 9.2);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.8), tf, None);
            }
        }
        Icon::Mic => {
            let mut pb = PathBuilder::new();
            rounded_rect_path(&mut pb, 8.8, 3.0, 6.4, 10.5, 3.2);
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
            let mut pb = PathBuilder::new();
            arc_path(&mut pb, 12.0, 11.2, 6.2, 0.0, std::f32::consts::PI, 16);
            pb.move_to(12.0, 17.4);
            pb.line_to(12.0, 21.0);
            pb.move_to(8.2, 21.0);
            pb.line_to(15.8, 21.0);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.8), tf, None);
            }
        }
        Icon::Drives => {
            let mut pb = PathBuilder::new();
            rounded_rect_path(&mut pb, 2.5, 6.8, 19.0, 10.4, 2.4);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.8), tf, None);
            }
            let mut pb = PathBuilder::new();
            pb.move_to(5.5, 12.0);
            pb.line_to(10.5, 12.0);
            pb.move_to(17.8, 12.0);
            pb.line_to(18.2, 12.0);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.9), tf, None);
            }
        }
        Icon::MediaPrev => {
            let mut pb = PathBuilder::new();
            pb.move_to(5.5, 6.0);
            pb.line_to(7.5, 6.0);
            pb.line_to(7.5, 18.0);
            pb.line_to(5.5, 18.0);
            pb.close();
            pb.move_to(18.0, 6.0);
            pb.line_to(9.5, 12.0);
            pb.line_to(18.0, 18.0);
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
        }
        Icon::MediaPlayPause => {
            let mut pb = PathBuilder::new();
            pb.move_to(5.0, 5.5);
            pb.line_to(12.5, 12.0);
            pb.line_to(5.0, 18.5);
            pb.close();
            pb.push_rect(tiny_skia::Rect::from_xywh(14.5, 6.0, 2.4, 12.0).unwrap());
            pb.push_rect(tiny_skia::Rect::from_xywh(18.4, 6.0, 2.4, 12.0).unwrap());
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
        }
        Icon::MediaNext => {
            let mut pb = PathBuilder::new();
            pb.move_to(6.0, 6.0);
            pb.line_to(14.5, 12.0);
            pb.line_to(6.0, 18.0);
            pb.close();
            pb.move_to(16.5, 6.0);
            pb.line_to(18.5, 6.0);
            pb.line_to(18.5, 18.0);
            pb.line_to(16.5, 18.0);
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
        }
        Icon::Project => {
            let mut pb = PathBuilder::new();
            rounded_rect_path(&mut pb, 3.0, 5.5, 13.0, 9.5, 2.0);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.8), tf, None);
            }
            let mut pb = PathBuilder::new();
            rounded_rect_path(&mut pb, 9.5, 10.0, 11.5, 8.5, 2.0);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.8), tf, None);
            }
        }
        Icon::Accessibility => {
            let mut pb = PathBuilder::new();
            pb.push_circle(12.0, 5.2, 2.1);
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
            let mut pb = PathBuilder::new();
            pb.move_to(5.0, 9.4);
            pb.line_to(19.0, 9.4);
            pb.move_to(12.0, 9.4);
            pb.line_to(12.0, 14.5);
            pb.line_to(8.0, 20.5);
            pb.move_to(12.0, 14.5);
            pb.line_to(16.0, 20.5);
            if let Some(path) = pb.finish() {
                pixmap.stroke_path(&path, &paint, &stroke_style(1.9), tf, None);
            }
        }
    }
}

/// Draw Glassline's upright battery cell with animated liquid fill.
pub fn draw_battery_cell(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    level: f32,
    border_color: Color,
    fill_top: Color,
    fill_bot: Color,
    radius: f32,
) {
    let nub_w = w * 0.36;
    let nub_h = (h * 0.07).max(2.5);
    let body_y = y + nub_h + 1.0;
    let body_h = h - nub_h - 1.0;

    // Top nub
    let mut pb = PathBuilder::new();
    rounded_rect_path(&mut pb, x + (w - nub_w) * 0.5, y, nub_w, nub_h + 1.5, 1.5);
    if let Some(path) = pb.finish() {
        pixmap.fill_path(&path, &fill_paint(border_color), FillRule::Winding, Transform::identity(), None);
    }

    // Outer glass cell background
    let mut pb = PathBuilder::new();
    rounded_rect_path(&mut pb, x, body_y, w, body_h, radius);
    if let Some(path) = pb.finish() {
        let bg = Color::from_rgba(1.0, 1.0, 1.0, 0.14).unwrap();
        pixmap.fill_path(&path, &fill_paint(bg), FillRule::Winding, Transform::identity(), None);
    }

    // Liquid fill from bottom
    let pad = (w * 0.09).max(2.0);
    let inner_w = w - pad * 2.0;
    let inner_h = (body_h - pad * 2.0) * level.clamp(0.0, 1.0);
    if inner_h > 1.0 {
        let fy = body_y + body_h - pad - inner_h;
        let mut pb = PathBuilder::new();
        rounded_rect_path(&mut pb, x + pad, fy, inner_w, inner_h, (radius - pad * 0.6).max(2.0));
        if let Some(path) = pb.finish() {
            if let Some(shader) = LinearGradient::new(
                Point::from_xy(x, fy),
                Point::from_xy(x, body_y + body_h),
                vec![
                    GradientStop::new(0.0, fill_top),
                    GradientStop::new(1.0, fill_bot),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                let mut p = Paint::default();
                p.shader = shader;
                p.anti_alias = true;
                pixmap.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
            }
        }
    }

    // Outer crisp outline
    let mut pb = PathBuilder::new();
    rounded_rect_path(&mut pb, x, body_y, w, body_h, radius);
    if let Some(path) = pb.finish() {
        let st = Stroke {
            width: if w > 40.0 { 2.0 } else { 1.4 },
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &fill_paint(border_color), &st, Transform::identity(), None);
    }
}

fn draw_diamond(pixmap: &mut Pixmap, cx: f32, cy: f32, r: f32, paint: &Paint, tf: Transform) {
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - r);
    pb.line_to(cx + r * 0.55, cy);
    pb.line_to(cx, cy + r);
    pb.line_to(cx - r * 0.55, cy);
    pb.close();
    if let Some(path) = pb.finish() {
        pixmap.fill_path(&path, paint, FillRule::Winding, tf, None);
    }
}

pub fn rounded_rect_path(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let k = 0.552_284_8_f32 * r;
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
}

pub fn arc_path(
    pb: &mut PathBuilder,
    cx: f32,
    cy: f32,
    r: f32,
    start_rad: f32,
    end_rad: f32,
    steps: usize,
) {
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start_rad + (end_rad - start_rad) * t;
        let px = cx + a.cos() * r;
        let py = cy + a.sin() * r;
        if i == 0 {
            pb.move_to(px, py);
        } else {
            pb.line_to(px, py);
        }
    }
}
