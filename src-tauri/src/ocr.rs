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

    // 仅调整识别用的副本，历史记录保留原始选区的像素。
    let limit = OcrEngine::MaxImageDimension().map_err(|e| e.to_string())?;
    let largest = img.width().max(img.height());
    let resized = if largest > limit && limit > 0 {
        let scale = |n: u32| ((n as f64 * limit as f64 / largest as f64).round() as u32).max(1);
        Some(image::imageops::thumbnail(img, scale(img.width()), scale(img.height())))
    } else if img.height() < 48 && largest <= limit / 2 {
        Some(image::imageops::resize(img, img.width() * 2, img.height() * 2, image::imageops::FilterType::CatmullRom))
    } else {
        None
    };
    let bitmap = decode_to_software_bitmap(resized.as_ref().unwrap_or(img))?;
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
        text.push_str(&join_han_words(&t.to_string_lossy()));
    }
    Ok(text.trim().to_string())
}

// Windows OCR 往往在每个汉字之间加一个空格。保留英文分词、数字和列间距。
fn join_han_words(line: &str) -> String {
    fn is_han_or_punctuation(c: char) -> bool {
        matches!(c, '㐀'..='鿿' | '、' | '。' | '，' | '：' | '；' | '？' | '！' | '（' | '）' | '《' | '》')
    }
    let mut iter = line.chars().peekable();
    let mut result = String::with_capacity(line.len());
    let mut prev_han = false;
    while let Some(c) = iter.next() {
        if c != ' ' || !prev_han || !iter.peek().is_some_and(|&next| is_han_or_punctuation(next)) {
            result.push(c);
        }
        prev_han = is_han_or_punctuation(c);
    }
    result
}

#[test]
fn cleans_ocr_spacing_without_merging_english_or_columns() {
    assert_eq!(join_han_words("第 04 行 ： 我 今 天 正 在 测 试 翻 译 软 件 。"), "第 04 行：我今天正在测试翻译软件。");
    assert_eq!(join_han_words("学 习 Rust and Go  程 序  设 计"), "学习 Rust and Go  程序  设计");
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
