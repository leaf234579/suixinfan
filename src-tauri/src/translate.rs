/// 自定义 AI 大模型（OpenAI 兼容接口）配置
#[derive(Clone, Default)]
pub struct AiConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

/// 翻译引擎调度
/// - google: 免费接口（需网络；自动使用 Windows 系统代理/环境变量代理）
/// - mymemory: 免费直连备用引擎
/// - custom: 用户自备的 OpenAI 兼容大模型接口
/// Google 请求失败时切换至 MyMemory。
pub async fn translate(
    text: &str,
    source: &str,
    target: &str,
    engine: &str,
    ai: &AiConfig,
) -> Result<(String, String), String> {
    let sl = if source.is_empty() { "auto" } else { source };
    match engine {
        "google" => match google_translate(text, sl, target).await {
            Ok(r) => Ok(r),
            Err(e1) => match mymemory_translate(text, sl, target).await {
                Ok(r) => Ok(r),
                Err(e2) => Err(format!("Google 失败：{e1}；MyMemory 失败：{e2}")),
            },
        },
        "mymemory" => mymemory_translate(text, sl, target).await,
        "custom" => custom_ai_translate(text, sl, target, ai).await,
        "deepl" => Err("DeepL 引擎即将推出".into()),
        other => Err(format!("未知翻译引擎: {other}")),
    }
}

/// 调用 OpenAI 兼容的 chat/completions 接口
async fn custom_ai_translate(
    text: &str,
    source: &str,
    target: &str,
    ai: &AiConfig,
) -> Result<(String, String), String> {
    if ai.api_key.trim().is_empty() {
        return Err("未配置 API Key（设置 → AI 大模型接口）".into());
    }
    let base = ai.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("未配置接口地址（设置 → AI 大模型接口）".into());
    }
    let model = if ai.model.trim().is_empty() {
        "gpt-4o-mini"
    } else {
        ai.model.trim()
    };
    let client = build_client()?;
    let source_instruction = if source == "auto" {
        "Detect the source language.".to_string()
    } else {
        format!("The source language code is {source}.")
    };
    let system = format!(
        "You are a professional translator. {source_instruction} Translate the user's text into {target}. \
         Preserve meaning, names, numbers, and paragraph breaks. Reply with only the translation."
    );
    let body = serde_json::json!({
        "model": model,
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": text }
        ],
        "temperature": 0.2
    });
    let url = format!("{base}/chat/completions");
    let resp = client
        .post(&url)
        .bearer_auth(ai.api_key.trim())
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("AI 请求失败: {e}"))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let detail = resp.text().await.unwrap_or_default();
        return Err(format!("AI 响应异常: {status} {detail}"));
    }
    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("AI 响应解析失败: {e}"))?;
    let out = json
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .ok_or("AI 返回内容为空")?
        .trim()
        .to_string();
    if out.is_empty() {
        return Err("AI 返回内容为空".into());
    }
    let detected = if source.is_empty() || source == "auto" {
        "auto".to_string()
    } else {
        source.to_string()
    };
    Ok((out, detected))
}

/// 文本中 CJK 字符占比 > 30% 视为中文内容
pub fn is_mostly_cjk(text: &str) -> bool {
    let total = text.chars().filter(|c| !c.is_whitespace()).count();
    if total == 0 {
        return false;
    }
    let cjk = text
        .chars()
        .filter(|c| {
            let cp = *c as u32;
            (0x3400..=0x4DBF).contains(&cp) || (0x4E00..=0x9FFF).contains(&cp)
        })
        .count();
    cjk as f32 / total as f32 > 0.3
}

pub(crate) fn build_client() -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)");
    let proxy = std::env::var("HTTPS_PROXY")
        .or_else(|_| std::env::var("https_proxy"))
        .ok()
        .or_else(system_proxy);
    if let Some(p) = proxy {
        let p = if p.contains("://") { p } else { format!("http://{p}") };
        if let Ok(px) = reqwest::Proxy::all(&p) {
            builder = builder.proxy(px);
        }
    }
    builder.build().map_err(|e| format!("HTTP 客户端初始化失败: {e}"))
}

async fn google_translate(
    text: &str,
    source: &str,
    target: &str,
) -> Result<(String, String), String> {
    let client = build_client()?;
    let sl = if source.is_empty() { "auto" } else { source };
    let mut last_err = String::from("无可用翻译服务");
    for host in ["https://translate.googleapis.com"] {
        let url = format!("{host}/translate_a/single");
        let resp = match client
            .get(&url)
            .query(&[
                ("client", "gtx"),
                ("sl", sl),
                ("tl", target),
                ("dt", "t"),
                ("q", text),
            ])
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                last_err = format!("请求失败: {e}");
                continue;
            }
        };
        if !resp.status().is_success() {
            last_err = format!("服务响应异常: {}", resp.status());
            continue;
        }
        let json: serde_json::Value = match resp.json().await {
            Ok(j) => j,
            Err(e) => {
                last_err = format!("响应解析失败: {e}");
                continue;
            }
        };
        let mut out = String::new();
        if let Some(segs) = json.get(0).and_then(|v| v.as_array()) {
            for seg in segs {
                if let Some(s) = seg.get(0).and_then(|v| v.as_str()) {
                    out.push_str(s);
                }
            }
        }
        if out.is_empty() {
            last_err = "翻译结果为空".into();
            continue;
        }
        let detected = json
            .get(2)
            .and_then(|v| v.as_str())
            .unwrap_or(sl)
            .to_string();
        return Ok((out, detected));
    }
    Err(format!("翻译失败：{last_err}（请检查网络或开启系统代理）"))
}

async fn mymemory_translate(
    text: &str,
    source: &str,
    target: &str,
) -> Result<(String, String), String> {
    let client = build_client()?;
    let sl = if source.is_empty() || source == "auto" {
        "Autodetect"
    } else {
        source
    };
    let url = "https://api.mymemory.translated.net/get";
    let resp = client
        .get(url)
        .query(&[("q", text), ("langpair", &format!("{sl}|{target}"))])
        .send()
        .await
        .map_err(|e| format!("MyMemory 请求失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("MyMemory 响应异常: {}", resp.status()));
    }
    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("MyMemory 响应解析失败: {e}"))?;
    let status_ok = json
        .get("responseStatus")
        .map(|v| v.as_str() == Some("200") || v.as_i64() == Some(200))
        .unwrap_or(false);
    if !status_ok {
        let detail = json
            .get("responseDetails")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("未知错误");
        if detail.contains("TWO DISTINCT LANGUAGES") {
            return Err("检测到内容已是目标语言，无需翻译".into());
        }
        return Err(format!("MyMemory: {detail}"));
    }
    let out = json
        .pointer("/responseData/translatedText")
        .and_then(|v| v.as_str())
        .ok_or("MyMemory 返回结果为空")?
        .to_string();
    if out.is_empty() {
        return Err("MyMemory 返回结果为空".into());
    }
    let detected = json
        .pointer("/responseData/detectedLanguage")
        .and_then(|v| v.as_str())
        .unwrap_or(sl)
        .to_string();
    Ok((out, detected))
}

/// 读取 Windows 系统代理设置（注册表）
#[cfg(target_os = "macos")]
fn system_proxy() -> Option<String> {
    None
}

#[cfg(windows)]
fn system_proxy() -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
        .ok()?;
    let enabled: u32 = key.get_value("ProxyEnable").unwrap_or(0);
    if enabled == 0 {
        return None;
    }
    key.get_value("ProxyServer").ok()
}
