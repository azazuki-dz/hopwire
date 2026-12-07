//! The app mark: a lime rounded square with an up arrow, generated at runtime so
//! the tray, taskbar and window all share one crisp source without asset files.

const ACCENT: [u8; 4] = [200, 242, 87, 255];
const INK: [u8; 4] = [11, 12, 14, 255];

pub fn rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let radius = s * 0.24;
    let mut data = vec![0u8; (size * size * 4) as usize];
    let samples = 4u32;

    for py in 0..size {
        for px in 0..size {
            let mut accent = 0u32;
            let mut ink = 0u32;

            for sy in 0..samples {
                for sx in 0..samples {
                    let x = px as f32 + (sx as f32 + 0.5) / samples as f32;
                    let y = py as f32 + (sy as f32 + 0.5) / samples as f32;

                    if inside_rounded_rect(x, y, s, radius) {
                        if is_arrow(x / s, y / s) {
                            ink += 1;
                        } else {
                            accent += 1;
                        }
                    }
                }
            }

            let covered = accent + ink;
            if covered == 0 {
                continue;
            }

            let total = (samples * samples) as f32;
            let source = if ink > accent {
                INK
            } else {
                ACCENT
            };
            let alpha = (covered as f32 / total) * 255.0;

            let index = ((py * size + px) * 4) as usize;
            data[index] = source[0];
            data[index + 1] = source[1];
            data[index + 2] = source[2];
            data[index + 3] = alpha as u8;
        }
    }

    data
}

/// Normalized arrow shape: a stem plus a filled chevron head.
fn is_arrow(x: f32, y: f32) -> bool {
    let stem = (0.455..0.545).contains(&x) && (0.42..0.72).contains(&y);
    let head = point_in_triangle(x, y, (0.29, 0.55), (0.50, 0.315), (0.71, 0.55));
    stem || head
}

fn point_in_triangle(px: f32, py: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let sign = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| {
        (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1)
    };

    let d1 = sign((px, py), a, b);
    let d2 = sign((px, py), b, c);
    let d3 = sign((px, py), c, a);

    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;

    !(has_neg && has_pos)
}

fn inside_rounded_rect(x: f32, y: f32, size: f32, radius: f32) -> bool {
    if x < 0.0 || y < 0.0 || x > size || y > size {
        return false;
    }

    let cx = x.clamp(radius, size - radius);
    let cy = y.clamp(radius, size - radius);
    let dx = x - cx;
    let dy = y - cy;

    dx * dx + dy * dy <= radius * radius
}
