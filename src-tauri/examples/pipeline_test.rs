//! 端到端管线自测：GDI 渲染英文文本 → Windows OCR → 翻译
//! 运行: cargo run --example pipeline_test

use image::RgbaImage;
use tranilation_lib::{capture, ocr, translate};
use windows::Win32::Foundation::COLORREF;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, DeleteDC, DeleteObject, GetDC,
    GetDIBits, ReleaseDC, SelectObject, SetBkColor, SetTextColor, TextOutW, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, FW_BOLD, RGBQUAD,
};

const W: i32 = 900;
const H: i32 = 140;
const TEXT: &str = "The quick brown fox jumps over the lazy dog.";

/// 用 GDI 在白底上渲染黑色粗体英文
fn render_text_image() -> Result<RgbaImage, String> {
    unsafe {
        let hdc_screen = GetDC(None);
        let hdc_mem = CreateCompatibleDC(Some(hdc_screen));
        let hbmp = CreateCompatibleBitmap(hdc_screen, W, H);
        let old = SelectObject(hdc_mem, hbmp.into());

        // 白色背景
        let brush = windows::Win32::Graphics::Gdi::CreateSolidBrush(COLORREF(0xFFFFFF));
        let rect = windows::Win32::Foundation::RECT {
            left: 0,
            top: 0,
            right: W,
            bottom: H,
        };
        let _ = windows::Win32::Graphics::Gdi::FillRect(hdc_mem, &rect, brush);
        let _ = DeleteObject(brush.into());

        // 48px 粗体 Arial
        let font = CreateFontW(
            48,
            0,
            0,
            0,
            FW_BOLD.0 as i32,
            0,
            0,
            0,
            windows::Win32::Graphics::Gdi::DEFAULT_CHARSET,
            windows::Win32::Graphics::Gdi::OUT_DEFAULT_PRECIS,
            windows::Win32::Graphics::Gdi::CLIP_DEFAULT_PRECIS,
            windows::Win32::Graphics::Gdi::CLEARTYPE_QUALITY,
            windows::Win32::Graphics::Gdi::DEFAULT_PITCH.0 as u32,
            windows::core::w!("Arial"),
        );
        let old_font = SelectObject(hdc_mem, font.into());
        let _ = SetBkColor(hdc_mem, COLORREF(0xFFFFFF));
        let _ = SetTextColor(hdc_mem, COLORREF(0x000000));

        let wide: Vec<u16> = TEXT.encode_utf16().collect();
        let _ = TextOutW(hdc_mem, 16, 40, &wide);

        // 读取像素（自底向上 BGRA）
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: W,
                biHeight: H,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [RGBQUAD::default(); 1],
        };
        let mut bgra = vec![0u8; (W * H * 4) as usize];
        let lines = GetDIBits(
            hdc_mem,
            hbmp,
            0,
            H as u32,
            Some(bgra.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        let _ = SelectObject(hdc_mem, old);
        let _ = SelectObject(hdc_mem, old_font);
        let _ = DeleteObject(hbmp.into());
        let _ = DeleteObject(font.into());
        let _ = DeleteDC(hdc_mem);
        let _ = ReleaseDC(None, hdc_screen);

        if lines == 0 {
            return Err("GetDIBits 失败".into());
        }

        // 翻转 + BGRA→RGBA
        let mut rgba = vec![0u8; (W * H * 4) as usize];
        for row in 0..H as usize {
            let src_row = H as usize - 1 - row;
            for col in 0..W as usize {
                let s = (src_row * W as usize + col) * 4;
                let d = (row * W as usize + col) * 4;
                rgba[d] = bgra[s + 2];
                rgba[d + 1] = bgra[s + 1];
                rgba[d + 2] = bgra[s];
                rgba[d + 3] = 255;
            }
        }
        RgbaImage::from_raw(W as u32, H as u32, rgba).ok_or("构造图像失败".into())
    }
}

#[tokio::main]
async fn main() {
    println!("=== 1. GDI 渲染英文测试图像 ===");
    let img = match render_text_image() {
        Ok(i) => {
            println!("OK: {}x{}", i.width(), i.height());
            i
        }
        Err(e) => {
            println!("FAIL: {e}");
            return;
        }
    };

    println!("=== 2. Windows OCR ===");
    let ocr_text = match ocr::ocr_image(&img) {
        Ok(t) => {
            println!("OK: 识别到 {} 个字符", t.chars().count());
            t
        }
        Err(e) => {
            println!("FAIL: {e}");
            return;
        }
    };
    println!("--- OCR 结果 ---");
    println!("{ocr_text}");
    let expected: Vec<&str> = TEXT.split_whitespace().collect();
    let hit = expected
        .iter()
        .filter(|w| ocr_text.to_lowercase().contains(&w.to_lowercase()))
        .count();
    println!("词命中: {hit}/{}", expected.len());

    println!("=== 3. 翻译 (google → 自动降级 MyMemory) ===");
    match translate::translate(&ocr_text, "auto", "zh-CN", "google", &Default::default()).await {
        Ok((text, detected)) => {
            println!("OK: 源语言 {detected}");
            println!("--- 译文 ---");
            println!("{text}");
        }
        Err(e) => println!("FAIL: {e}"),
    }

    // 顺便验证物理像素截图采集
    println!("=== 4. 全屏采集自检 ===");
    match capture::capture_virtual_screen() {
        Ok(c) => println!(
            "OK: 虚拟屏幕 {}x{} (原点 {}, {})",
            c.image.width(),
            c.image.height(),
            c.x,
            c.y
        ),
        Err(e) => println!("FAIL: {e}"),
    }
}
