use regex::Regex;
use reqwest::Client;

use crate::error::AppError;

const MAX_CHARS: usize = 12_000;

pub async fn scrape(url: &str) -> Result<String, AppError> {
    let url = url.trim();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(AppError::InvalidInput(
            "only http:// and https:// URLs are supported".into(),
        ));
    }
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("JARVIS/0.1")
        .build()
        .unwrap_or_else(|_| Client::new());
    let html = client
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    Ok(extract_text(&html, MAX_CHARS))
}

pub fn extract_text(html: &str, max_chars: usize) -> String {
    let cleaned = Regex::new(r"(?is)<(script|style|noscript|svg)\b[^>]*>.*?</\1>")
        .map(|re| re.replace_all(html, " ").to_string())
        .unwrap_or_else(|_| html.to_string());
    let with_breaks = Regex::new(r"(?i)<br\s*/?>|</(p|div|li|h[1-6])>")
        .map(|re| re.replace_all(&cleaned, "\n").to_string())
        .unwrap_or(cleaned);
    let stripped = Regex::new(r"(?s)<[^>]+>")
        .map(|re| re.replace_all(&with_breaks, " ").to_string())
        .unwrap_or(with_breaks);
    let named = stripped
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    let decoded = match Regex::new(r"&#(x[0-9a-fA-F]+|[0-9]+);") {
        Ok(re) => re
            .replace_all(&named, |caps: &regex::Captures| {
                let raw = &caps[1];
                let code = raw
                    .strip_prefix('x')
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| raw.parse::<u32>().ok());
                code.and_then(char::from_u32)
                    .map(|character| character.to_string())
                    .unwrap_or_else(|| caps[0].to_string())
            })
            .to_string(),
        Err(_) => named,
    };
    let collapsed = Regex::new(r"[ \t]{2,}")
        .map(|re| re.replace_all(&decoded, " ").to_string())
        .unwrap_or(decoded);
    let trimmed = collapsed
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if trimmed.chars().count() <= max_chars {
        return trimmed;
    }
    let prefix: String = trimmed.chars().take(max_chars).collect();
    format!("{prefix}\n\n[truncated at {max_chars} characters]")
}

#[cfg(test)]
mod tests {
    use super::extract_text;

    #[test]
    fn strips_markup_and_caps_length() {
        let html = "<html><head><style>x{}</style></head><body><h1>Hello</h1><p>World &amp; JARVIS</p></body></html>";
        let text = extract_text(html, 120);
        assert!(text.contains("Hello"));
        assert!(text.contains("World & JARVIS"));
        assert!(!text.contains("<h1>"));
    }

    #[test]
    fn decodes_numeric_html_entities() {
        let text = extract_text("<p>Releases &#183; Rust &#x2192; 1.100</p>", 120);
        assert!(text.contains("Releases · Rust → 1.100"));
    }
}
