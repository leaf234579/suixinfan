use base64::Engine;
use image::RgbaImage;
use serde::Serialize;
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, RGBQUAD, SRCCOPY,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN,
};

/// 捕获的虚拟屏幕（物理像素坐标系，原点为虚拟屏幕左上角）
pub struct VirtualScreenCapture {
    pub image: RgbaImage,
    pub x: i32,
    pub y: i32,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CapturePayload {
    pub image: String, // base64 jpeg
    pub virtual_x: i32,
    pub virtual_y: i32,
    pub virtual_width: i32,
    pub virtual_height: i32,
}

/// 用 GDI BitBlt 一次性捕获整个虚拟屏幕（含多显示器，物理像素）
#[cfg(target_os = "macos")]
pub use crate::ocr::capture_virtual_screen;

#[cfg(windows)]
pub fn capture_virtual_screen() -> Result<VirtualScreenCapture, String> {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw <= 0 || vh <= 0 {
            return Err("无法获取屏幕尺寸".into());
        }

        let hdc_screen = GetDC(None);
        if hdc_screen.is_invalid() {
            return Err("GetDC 失败".into());
        }
        let hdc_mem = CreateCompatibleDC(Some(hdc_screen));
        let hbitmap = CreateCompatibleBitmap(hdc_screen, vw, vh);
        if hbitmap.is_invalid() {
            let _ = ReleaseDC(None, hdc_screen);
            let _ = DeleteDC(hdc_mem);
            return Err("创建位图失败".into());
        }
        let old = SelectObject(hdc_mem, hbitmap.into());

        let ok = BitBlt(hdc_mem, 0, 0, vw, vh, Some(hdc_screen), vx, vy, SRCCOPY).is_ok();
        if ok {
            // 自底向上的 32 位 BGRA 数据
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: vw,
                    biHeight: vh, // 正数 = 自底向上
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
            let mut bgra = vec![0u8; (vw * vh * 4) as usize];
            let lines = GetDIBits(
                hdc_mem,
                hbitmap,
                0,
                vh as u32,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            let _ = SelectObject(hdc_mem, old);
            let _ = DeleteObject(hbitmap.into());
            let _ = DeleteDC(hdc_mem);
            let _ = ReleaseDC(None, hdc_screen);

            if lines == 0 {
                return Err("GetDIBits 失败".into());
            }

            // 翻转为自顶向下 + BGRA → RGBA
            let w = vw as usize;
            let h = vh as usize;
            let mut rgba = vec![0u8; w * h * 4];
            for row in 0..h {
                let src_row = h - 1 - row;
                for col in 0..w {
                    let s = (src_row * w + col) * 4;
                    let d = (row * w + col) * 4;
                    rgba[d] = bgra[s + 2];
                    rgba[d + 1] = bgra[s + 1];
                    rgba[d + 2] = bgra[s];
                    rgba[d + 3] = 255;
                }
            }
            let image = RgbaImage::from_raw(vw as u32, vh as u32, rgba)
                .ok_or("构造图像失败")?;
            Ok(VirtualScreenCapture { image, x: vx, y: vy })
        } else {
            let _ = SelectObject(hdc_mem, old);
            let _ = DeleteObject(hbitmap.into());
            let _ = DeleteDC(hdc_mem);
            let _ = ReleaseDC(None, hdc_screen);
            Err("BitBlt 失败".into())
        }
    }
}

pub fn to_payload(cap: &VirtualScreenCapture) -> Result<CapturePayload, String> {
    let mut jpeg_buf = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, 85);
    encoder
        .encode_image(&cap.image)
        .map_err(|e| format!("JPEG 编码失败: {e}"))?;
    Ok(CapturePayload {
        image: base64::engine::general_purpose::STANDARD.encode(&jpeg_buf),
        virtual_x: cap.x,
        virtual_y: cap.y,
        virtual_width: cap.image.width() as i32,
        virtual_height: cap.image.height() as i32,
    })
}

/// 从虚拟屏幕图像中按物理像素矩形裁剪
pub fn crop_rect(img: &RgbaImage, x: i32, y: i32, width: u32, height: u32) -> RgbaImage {
    let left = i64::from(x).clamp(0, i64::from(img.width())) as u32;
    let top = i64::from(y).clamp(0, i64::from(img.height())) as u32;
    let right = (i64::from(x) + i64::from(width)).clamp(0, i64::from(img.width())) as u32;
    let bottom = (i64::from(y) + i64::from(height)).clamp(0, i64::from(img.height())) as u32;
    image::imageops::crop_imm(img, left, top, right - left, bottom - top).to_image()
}

pub fn to_jpeg_base64(img: &RgbaImage, max_width: u32) -> Result<String, String> {
    let thumb = if img.width() > max_width {
        let scale = max_width as f32 / img.width() as f32;
        let nh = (img.height() as f32 * scale) as u32;
        image::imageops::resize(img, max_width, nh.max(1), image::imageops::FilterType::Lanczos3)
    } else {
        img.clone()
    };
    let mut buf = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 82);
    enc.encode_image(&thumb)
        .map_err(|e| format!("JPEG 编码失败: {e}"))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(&buf))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn crops_the_selected_pixels_and_clips_to_image_bounds() {
        let image = RgbaImage::from_fn(8, 6, |x, y| Rgba([x as u8, y as u8, 0, 255]));

        let selected = crop_rect(&image, 3, 2, 4, 3);
        assert_eq!(selected.dimensions(), (4, 3));
        assert_eq!(selected.get_pixel(0, 0), image.get_pixel(3, 2));
        assert_eq!(selected.get_pixel(3, 2), image.get_pixel(6, 4));

        assert_eq!(crop_rect(&image, -2, 4, 5, 6).dimensions(), (3, 2));
        assert_eq!(crop_rect(&image, 9, 8, 2, 2).dimensions(), (0, 0));
    }
}
