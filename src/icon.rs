//! The app icon (rounded square, coral-to-violet gradient, white play mark),
//! drawn in code so the exe carries no image files.

pub fn rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let r = s * 0.22;
    let from = [255.0, 94.0, 98.0];
    let to = [124.0, 77.0, 255.0];
    let (ax, ay, bx, by, cx, cy) = (s * 0.39, s * 0.3, s * 0.39, s * 0.7, s * 0.72, s * 0.5);
    let edge = |x0: f32, y0: f32, x1: f32, y1: f32, x: f32, y: f32| (x1 - x0) * (y - y0) - (y1 - y0) * (x - x0);
    let mut buf = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let dx = (r - fx).max(0.0).max(fx - (s - r));
            let dy = (r - fy).max(0.0).max(fy - (s - r));
            let alpha = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            if alpha == 0.0 {
                continue;
            }
            let t = (fx + fy) / (2.0 * s);
            let mut c = [0.0; 3];
            for i in 0..3 {
                c[i] = from[i] + (to[i] - from[i]) * t;
            }
            let inside = edge(ax, ay, bx, by, fx, fy) <= 0.0 && edge(bx, by, cx, cy, fx, fy) <= 0.0 && edge(cx, cy, ax, ay, fx, fy) <= 0.0;
            if inside {
                c = [255.0; 3];
            }
            let o = ((y * size + x) * 4) as usize;
            buf[o] = c[0] as u8;
            buf[o + 1] = c[1] as u8;
            buf[o + 2] = c[2] as u8;
            buf[o + 3] = (alpha * 255.0) as u8;
        }
    }
    buf
}
