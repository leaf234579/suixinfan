//! 一次性生成薰衣草花图标（PNG + ICO）
//! 运行: cargo run --example gen_icons

use image::{ImageEncoder, Rgba, RgbaImage};

const LAV_500: [u8; 4] = [184, 169, 201, 255];
const LAV_400: [u8; 4] = [197, 180, 224, 255];
const LAV_800: [u8; 4] = [107, 91, 127, 255];

fn main() {
    let s = 512u32;
    let mut img = RgbaImage::new(s, s);
    let c = (s as f32) / 2.0;

    for y in 0..s {
        for x in 0..s {
            let px = (x as f32 - c) / c;
            let py = (y as f32 - c) / c;
            // 圆角方形背景（薰衣草渐变）
            let corner = 0.22;
            let rounded = rounded_square(px, py, 0.98, corner);
            if rounded < 1.0 {
                img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                continue;
            }
            let t = (py + 1.0) / 2.0;
            let bg = lerp(LAV_400, LAV_500, t);
            img.put_pixel(x, y, Rgba(bg));

            // 白色五瓣花
            let p = petal_dist(px, py);
            if p <= 1.0 {
                let alpha = edge_alpha(p);
                img.put_pixel(x, y, blend(bg, [255, 255, 255, 255], alpha));
            }
            // 花心
            let d = (px * px + py * py).sqrt();
            if d <= 0.16 {
                let alpha = edge_alpha(d / 0.16);
                img.put_pixel(x, y, blend(bg, LAV_800, alpha));
            }
        }
    }

    std::fs::create_dir_all("icons").unwrap();
    img.save("icons/icon.png").unwrap();

    let mk = |w: u32, name: &str| {
        let r = image::imageops::resize(&img, w, w, image::imageops::FilterType::Lanczos3);
        r.save(format!("icons/{name}")).unwrap();
    };
    mk(128, "128x128.png");
    mk(256, "128x128@2x.png");
    mk(32, "32x32.png");

    // ICO（256px PNG 条目）
    let sized = image::imageops::resize(&img, 256, 256, image::imageops::FilterType::Lanczos3);
    let mut png_buf = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png_buf)
        .write_image(sized.as_raw(), 256, 256, image::ExtendedColorType::Rgba8)
        .unwrap();
    let frame = image::codecs::ico::IcoFrame::with_encoded(
        png_buf,
        256,
        256,
        image::ExtendedColorType::Rgba8,
    )
    .unwrap();
    let f = std::fs::File::create("icons/icon.ico").unwrap();
    let enc = image::codecs::ico::IcoEncoder::new(f);
    enc.encode_images(&[frame]).unwrap();

    println!("icons generated");
}

fn rounded_square(px: f32, py: f32, half: f32, radius: f32) -> f32 {
    let qx = px.abs() - (half - radius);
    let qy = py.abs() - (half - radius);
    let dx = qx.max(0.0);
    let dy = qy.max(0.0);
    let d = (dx * dx + dy * dy).sqrt() - radius;
    d.min(qx.max(qy))
}

/// 五瓣花：花瓣为围绕中心的椭圆
fn petal_dist(px: f32, py: f32) -> f32 {
    let mut result = f32::MAX;
    for i in 0..5 {
        let a = i as f32 * std::f32::consts::TAU / 5.0 - std::f32::consts::FRAC_PI_2;
        let (ca, sa) = (a.cos(), a.sin());
        let ox = ca * 0.30;
        let oy = sa * 0.30;
        let dx = px - ox;
        let dy = py - oy;
        // 旋转到花瓣局部坐标
        let lx = dx * ca + dy * sa;
        let ly = -dx * sa + dy * ca;
        let e = (lx / 0.24).powi(2) + (ly / 0.15).powi(2);
        result = result.min(e);
    }
    result
}

fn edge_alpha(d: f32) -> f32 {
    ((1.0 - d) * 14.0).clamp(0.0, 1.0)
}

fn lerp(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as u8,
        255,
    ]
}

fn blend(bg: [u8; 4], fg: [u8; 4], alpha: f32) -> Rgba<u8> {
    Rgba([
        (bg[0] as f32 * (1.0 - alpha) + fg[0] as f32 * alpha) as u8,
        (bg[1] as f32 * (1.0 - alpha) + fg[1] as f32 * alpha) as u8,
        (bg[2] as f32 * (1.0 - alpha) + fg[2] as f32 * alpha) as u8,
        255,
    ])
}
