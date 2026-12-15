// The app icon, drawn in code. Shared by the app (which hands it to the window system at
// launch, so the Dock keeps showing it instead of the GUI framework's default icon) and by
// `cargo app` (xtask, via `include!`), which renders it into the bundle's .icns.
// No inner doc comments here: this file is also `include!`d.

/// RGBA pixels of the app icon at `size`×`size`: a rounded navy tile with a faint grid,
/// a dashed flat line and a warm EQ curve. 4×4 supersampled.
pub fn icon(size: usize) -> Vec<u8> {
    const SS: usize = 4;
    let mut px = vec![0u8; size * size * 4];
    let s = size as f64;
    // macOS icon grid: the tile occupies ~80% of the canvas.
    let (inset, tile) = (0.1 * s, 0.8 * s);
    let radius = 0.225 * tile;
    let curve = |x: f64| -> f64 {
        // x in 0..1 across the tile, returns y in 0..1 (0 = top)
        let bass = 0.16 * (-((x - 0.12) / 0.16).powi(2)).exp();
        let dip = -0.11 * (-((x - 0.62) / 0.07).powi(2)).exp();
        let air = 0.07 * (-((x - 0.88) / 0.08).powi(2)).exp();
        0.56 - (bass + dip + air)
    };
    for py in 0..size {
        for pxi in 0..size {
            let mut acc = [0f64; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = pxi as f64 + (sx as f64 + 0.5) / SS as f64;
                    let y = py as f64 + (sy as f64 + 0.5) / SS as f64;
                    // Rounded-rect coverage.
                    let (lx, ly) = (x - inset, y - inset);
                    let cx = lx.clamp(radius, tile - radius);
                    let cy = ly.clamp(radius, tile - radius);
                    let inside = lx >= 0.0
                        && ly >= 0.0
                        && lx <= tile
                        && ly <= tile
                        && (lx - cx).powi(2) + (ly - cy).powi(2) <= radius * radius;
                    if !inside {
                        continue;
                    }
                    let (u, v) = (lx / tile, ly / tile);
                    // Background: vertical gradient.
                    let mut c = [
                        0.10 + 0.08 * v,
                        0.13 + 0.10 * v,
                        0.24 + 0.18 * v,
                    ];
                    // Faint grid.
                    let grid = |t: f64| ((t * 6.0).fract() - 0.5).abs() > 0.49;
                    if size >= 128 && (grid(u) || grid(v)) && (0.08..0.92).contains(&u) && (0.08..0.92).contains(&v) {
                        c = [c[0] + 0.04, c[1] + 0.05, c[2] + 0.07];
                    }
                    // Dashed flat reference line.
                    if (v - 0.56).abs() < 0.008 && (u * 20.0).fract() < 0.55 && (0.08..0.92).contains(&u) {
                        c = [0.55, 0.62, 0.78];
                    }
                    // EQ curve, thickness ~3.5% of the tile.
                    if (0.07..0.93).contains(&u) {
                        let h = 1e-3;
                        let slope = (curve(u + h) - curve(u - h)) / (2.0 * h);
                        let d = (v - curve(u)).abs() / (1.0 + slope * slope).sqrt();
                        if d < 0.018 {
                            c = [1.0, 0.70, 0.28];
                        }
                    }
                    acc[0] += c[0];
                    acc[1] += c[1];
                    acc[2] += c[2];
                    acc[3] += 1.0;
                }
            }
            let n = (SS * SS) as f64;
            let i = (py * size + pxi) * 4;
            if acc[3] > 0.0 {
                for k in 0..3 {
                    px[i + k] = ((acc[k] / acc[3]).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                px[i + 3] = (acc[3] / n * 255.0).round() as u8;
            }
        }
    }
    px
}
