use image::{ImageEncoder, RgbaImage};
use windows::core::HSTRING;
use windows::Graphics::Imaging::{BitmapDecoder, SoftwareBitmap};
use windows::Globalization::Language;
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

/// Windows 内置 OCR（Windows.Media.Ocr），离线可用，支持中英文
pub fn ocr_image(img: &RgbaImage) -> Result<String, String> {
    ocr_image_for_language(img, "auto")
}

pub fn ocr_image_for_language(img: &RgbaImage, source: &str) -> Result<String, String> {
    // WinRT 激活需要 MTA（每线程幂等；S_OK/RPC_E_CHANGED_MODE 均可接受）
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }

    let bitmap = decode_to_software_bitmap(img)?;
    let result = recognize_for_language(&bitmap, source);
    let _ = bitmap.Close();
    result
}

fn recognize(engine: &OcrEngine, bitmap: &SoftwareBitmap) -> Result<String, String> {
    let op = engine
        .RecognizeAsync(bitmap)
        .map_err(|e| format!("OCR 启动失败: {e}"))?;
    let result = futures::executor::block_on(op.into_future())
        .map_err(|e| format!("OCR 执行失败: {e}"))?;

    let lines = result.Lines().map_err(|e| format!("读取 OCR 结果失败: {e}"))?;
    let mut text = String::new();
    for line in lines.into_iter() {
        let t = line.Text().map_err(|e| format!("读取 OCR 行失败: {e}"))?;
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&t.to_string_lossy());
    }
    Ok(text.trim().to_string())
}

fn recognize_for_language(bitmap: &SoftwareBitmap, source: &str) -> Result<String, String> {
    if !matches!(source, "" | "auto") {
        let lang = match source {
            "en" => "en-US",
            "ja" => "ja-JP",
            "ko" => "ko-KR",
            "fr" => "fr-FR",
            "de" => "de-DE",
            "es" => "es-ES",
            "ru" => "ru-RU",
            other => other,
        };
        let engine = engine_for(lang).ok_or_else(|| format!("请安装 Windows OCR 语言包：{lang}"))?;
        return recognize(&engine, bitmap);
    }

    if let Some(chinese) = engine_for("zh-CN") {
        let text = recognize(&chinese, bitmap)?;
        if text.chars().any(|c| c.is_ascii_alphabetic()) && !crate::translate::is_mostly_cjk(&text) {
            if let Some(english) = engine_for("en-US") {
                let english = recognize(&english, bitmap)?;
                if !english.is_empty() {
                    return Ok(english);
                }
            }
        }
        return Ok(text);
    }

    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .ok()
        .or_else(|| engine_for("en-US"))
        .ok_or("本机没有可用的 Windows OCR 语言包")?;
    recognize(&engine, bitmap)
}

fn engine_for(tag: &str) -> Option<OcrEngine> {
    let language = Language::CreateLanguage(&HSTRING::from(tag)).ok()?;
    OcrEngine::TryCreateFromLanguage(&language).ok()
}

/// PNG 字节 → InMemoryRandomAccessStream → BitmapDecoder → SoftwareBitmap(Bgra8)
fn decode_to_software_bitmap(img: &RgbaImage) -> Result<SoftwareBitmap, String> {
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| format!("PNG 编码失败: {e}"))?;

    let stream = InMemoryRandomAccessStream::new().map_err(|e| format!("创建内存流失败: {e}"))?;
    let writer = DataWriter::CreateDataWriter(&stream).map_err(|e| format!("创建写入器失败: {e}"))?;
    writer
        .WriteBytes(&png)
        .map_err(|e| format!("写入图像数据失败: {e}"))?;
    let store = writer.StoreAsync().map_err(|e| format!("存储图像数据失败: {e}"))?;
    futures::executor::block_on(store.into_future())
        .map_err(|e| format!("存储图像数据失败: {e}"))?;
    let _ = writer.DetachStream().map_err(|e| format!("分离流失败: {e}"))?;

    stream.Seek(0).map_err(|e| format!("定位流失败: {e}"))?;
    let create = BitmapDecoder::CreateAsync(&stream).map_err(|e| format!("创建图像解码器失败: {e}"))?;
    let decoder = futures::executor::block_on(create.into_future())
        .map_err(|e| format!("创建图像解码器失败: {e}"))?;
    let get = decoder
        .GetSoftwareBitmapAsync()
        .map_err(|e| format!("生成位图失败: {e}"))?;
    futures::executor::block_on(get.into_future())
        .map_err(|e| format!("生成位图失败: {e}"))
}
