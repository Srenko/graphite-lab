use eframe::egui::{emath, pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy)]
pub enum Icon {
    Headphones,
    Speaker,
    Mic,
    Surround,
    Wave,
    Info,
    Refresh(f32),
    Arrow,
    Minimize,
    Maximize,
    Restore,
    Cross,
}

pub fn mark(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    // One open hexagonal G. A single stroked path keeps the joins antialiased.
    let scale = size / 28.;
    let points = [
        (10., -5.75),
        (0., -11.5),
        (-10., -5.75),
        (-10., 5.75),
        (0., 11.5),
        (10., 5.75),
        (10., 0.75),
        (-0.5, 0.75),
    ]
    .map(|(x, y)| center + vec2(x, y) * scale);
    painter.add(Shape::line(
        points.to_vec(),
        Stroke::new(4.2 * scale, color),
    ));
}

fn refresh(painter: &Painter, center: Pos2, size: f32, color: Color32, rotation: f32) {
    let k = size / 24.;
    let turn = emath::Rot2::from_angle(rotation.to_radians());
    let point = |x, y| center + turn * vec2(x, y) * k;
    let stroke = Stroke::new(2.1 * k, color);
    // End the arc on a 45° tangent. Extend that tangent to the corner
    // of the arrowhead, leaving a gap below it even at small sizes.
    let mut curve = Vec::with_capacity(42);
    for step in 0..=40 {
        let angle = (12.0_f32 + 303. * step as f32 / 40.).to_radians();
        curve.push(point(8.75 * angle.cos(), 8.75 * angle.sin()));
    }
    let tip = point(9., 9. - 8.75 * std::f32::consts::SQRT_2);
    curve.push(tip);
    let start = curve[0];
    painter.add(Shape::line(curve, stroke));
    let up = tip + turn * vec2(0., -6.) * k;
    let left = tip + turn * vec2(-6., 0.) * k;
    painter.add(Shape::line(vec![up, tip, left], stroke));
    for cap in [up, left, start] {
        painter.circle_filled(cap, stroke.width / 2., color);
    }
}

pub fn draw(painter: &Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    let k = size / 24.;
    let pt = |x: f32, y: f32| center + vec2(x - 12., y - 12.) * k;
    let stroke = Stroke::new(1.85 * k, color);
    let path = |pts: &[(f32, f32)]| {
        painter.add(Shape::line(
            pts.iter().map(|&(x, y)| pt(x, y)).collect(),
            stroke,
        ));
    };
    let arc = |x: f32, y: f32, r: f32, start: f32, range: f32| {
        let points = (0..=32)
            .map(|i| {
                let a = (start + range * i as f32 / 32.).to_radians();
                pt(x + r * a.cos(), y + r * a.sin())
            })
            .collect();
        painter.add(Shape::line(points, stroke));
    };
    let rect = |x, y, w, h, r: f32| {
        painter.rect_stroke(
            Rect::from_min_size(pt(x, y), vec2(w, h) * k),
            r * k,
            stroke,
            StrokeKind::Middle,
        );
    };
    match icon {
        Icon::Headphones => {
            arc(12., 12., 9., 180., 180.);
            path(&[(3., 12.), (3., 16.)]);
            path(&[(21., 12.), (21., 16.)]);
            rect(3., 12., 5., 8., 1.8);
            rect(16., 12., 5., 8., 1.8);
        }
        Icon::Mic => {
            rect(8.5, 2., 7., 13., 3.5);
            arc(12., 11.5, 7., 0., 180.);
            path(&[(12., 18.5), (12., 22.)]);
            path(&[(9., 22.), (15., 22.)]);
        }
        Icon::Speaker => {
            path(&[
                (3., 9.),
                (7., 9.),
                (12., 5.),
                (12., 19.),
                (7., 15.),
                (3., 15.),
                (3., 9.),
            ]);
            arc(12., 12., 5., -43., 86.);
            arc(12., 12., 9., -43., 86.);
        }
        Icon::Surround => {
            for r in [5.5, 10.] {
                arc(12., 12., r, -44., 88.);
                arc(12., 12., r, 136., 88.);
            }
            painter.circle_filled(center, 2. * k, color);
        }
        Icon::Wave => {
            for (i, h) in [2., 6., 10., 5., 8., 2.].into_iter().enumerate() {
                let x = 2. + 4. * i as f32;
                path(&[(x, 12. - h), (x, 12. + h)]);
            }
        }
        Icon::Refresh(rot) => refresh(painter, center, size, color, rot),
        Icon::Info => {
            painter.circle_stroke(center, 9.5 * k, stroke);
            painter.circle_filled(pt(12., 7.6), 1.2 * k, color);
            path(&[(12., 11.), (12., 17.)]);
        }
        Icon::Arrow => path(&[(9., 5.), (16., 12.), (9., 19.)]),
        Icon::Minimize => path(&[(4., 12.), (20., 12.)]),
        Icon::Maximize => rect(5., 5., 14., 14., 1.),
        Icon::Restore => {
            rect(4., 8., 12., 12., 1.);
            path(&[(8., 6.), (8., 4.), (20., 4.), (20., 16.), (18., 16.)]);
        }
        Icon::Cross => {
            path(&[(4., 4.), (20., 20.)]);
            path(&[(20., 4.), (4., 20.)]);
        }
    }
}

pub fn battery(painter: &Painter, center: Pos2, k: f32, percent: Option<u8>, color: Color32) {
    let body = Rect::from_center_size(center - vec2(1.8 * k, 0.), vec2(29., 16.) * k);
    painter.rect_stroke(
        body,
        4. * k,
        Stroke::new(1.8 * k, color),
        StrokeKind::Inside,
    );
    let tip = pos2(body.right() + 2.3 * k, center.y);
    painter.rect_filled(
        Rect::from_center_size(tip, vec2(2.4, 6.5) * k),
        1.5 * k,
        color,
    );
    if let Some(percent) = percent {
        let mut charge = body.shrink(3.6 * k);
        charge.set_width(charge.width() * f32::from(percent) / 100.);
        painter.rect_filled(charge, 1.4 * k, color);
    }
}
