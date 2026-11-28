use regex::Regex;
use reqwest::Client;

use crate::error::AppError;

pub const MAX_CHARS: usize = 12_000;

#[derive(Clone, Debug, Default)]
pub struct ScrapeDocument {
    pub url: String,
    pub title: String,
    pub description: String,
    pub published: String,
    pub text: String,
}

impl ScrapeDocument {
    /// Model-facing rendering. Metadata first, then clean article text with a
    /// word/reading-time hint so the local model knows how much content it has.
    pub fn format(&self) -> String {
        let words = self.text.split_whitespace().count();
        let minutes = (words + 199) / 200;
        let mut output = String::new();
        if !self.url.is_empty() {
            output.push_str(&format!("Source: {}\n", self.url));
        }
        if !self.title.is_empty() {
            output.push_str(&format!("Title: {}\n", self.title));
        }
        if !self.published.is_empty() {
            output.push_str(&format!("Published: {}\n", self.published));
        }
        if !self.description.is_empty() {
            output.push_str(&format!("Description: {}\n", self.description));
        }
        if words > 0 {
            output.push_str(&format!("Length: ~{minutes} min read ({words} words)\n"));
        }
        if !self.text.is_empty() {
            output.push_str("\nReadable page text:\n");
            output.push_str(&self.text);
        }
        if output.is_empty() {
            output.push_str("No readable content found on the page.");
        }
        output
    }
}

/// Backwards-compatible plain-text scraper used by the local bridge.
pub async fn scrape(url: &str) -> Result<String, AppError> {
    Ok(fetch_document(url, MAX_CHARS).await?.text)
}

/// Fetch a page and return title, description, and cleaned readable text.
pub async fn fetch_document(url: &str, max_chars: usize) -> Result<ScrapeDocument, AppError> {
    let url = url.trim().to_string();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(AppError::InvalidInput(
            "only http:// and https:// URLs are supported".into(),
        ));
    }
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("JARVIS/0.1 (+local-first assistant)")
        .build()
        .unwrap_or_else(|_| Client::new());
    let html = client
        .get(&url)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let mut document = document(&html, max_chars);
    document.url = url;
    Ok(document)
}

/// Fetch just the readable text, used for search result excerpts.
pub async fn fetch_text(url: &str, max_chars: usize) -> Result<String, AppError> {
    Ok(fetch_document(url, max_chars).await?.text)
}

pub fn document(html: &str, max_chars: usize) -> ScrapeDocument {
    ScrapeDocument {
        title: meta_content(html, &[
            r#"(?is)<meta[^>]+property=["']og:title["'][^>]+content=["']([^"']+)["']"#,
            r#"(?is)<meta[^>]+name=["']twitter:title["'][^>]+content=["']([^"']+)["']"#,
        ])
        .or_else(|| tag_content(html, "title"))
        .map(|value| clean_fragment(&value, 180))
        .unwrap_or_default(),
        description: meta_content(html, &[
            r#"(?is)<meta[^>]+name=["']description["'][^>]+content=["']([^"']+)["']"#,
            r#"(?is)<meta[^>]+property=["']og:description["'][^>]+content=["']([^"']+)["']"#,
            r#"(?is)<meta[^>]+name=["']twitter:description["'][^>]+content=["']([^"']+)["']"#,
        ])
        .map(|value| clean_fragment(&value, 320))
        .unwrap_or_default(),
        published: meta_content(html, &[
            r#"(?is)<meta[^>]+property=["']article:published_time["'][^>]+content=["']([^"']+)["']"#,
            r#"(?is)<meta[^>]+name=["']date["'][^>]+content=["']([^"']+)["']"#,
            r#"(?is)<time[^>]+datetime=["']([^"']+)["']"#,
        ])
        .map(|value| clean_fragment(&value, 60))
        .unwrap_or_default(),
        text: extract_text(&main_content(html), max_chars),
        url: String::new(),
    }
}

/// Prefer `<article>` or `<main>` so sidebars and cookie banners do not drown
/// out the actual content. Fall back to the whole document when they are thin.
fn main_content(html: &str) -> String {
    for tag in ["article", "main"] {
        if let Some(content) = tag_content(html, tag) {
            if content.chars().count() > 40 {
                return content;
            }
        }
    }
    html.to_string()
}

fn tag_content(html: &str, tag: &str) -> Option<String> {
    let pattern = format!(r#"(?is)<{tag}[^>]*>(.*?)</{tag}>"#);
    Regex::new(&pattern)
        .ok()?
        .captures(html)
        .map(|caps| caps[1].to_string())
}

fn meta_content(html: &str, patterns: &[&str]) -> Option<String> {
    patterns.iter().find_map(|pattern| {
        Regex::new(pattern)
            .ok()?
            .captures(html)
            .map(|caps| caps[1].to_string())
    })
}

fn clean_fragment(fragment: &str, max_chars: usize) -> String {
    extract_text(fragment, max_chars)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

pub fn extract_text(html: &str, max_chars: usize) -> String {
    let cleaned = Regex::new(
        r"(?is)<(script|style|noscript|svg|header|nav|footer|aside|form|button)\b[^>]*>.*?</\1>",
    )
    .map(|re| re.replace_all(html, " ").to_string())
    .unwrap_or_else(|_| html.to_string());
    let with_breaks = Regex::new(
        r"(?i)<br\s*/?>|</(p|div|li|ul|ol|article|section|main|h[1-6]|tr|blockquote)>",
    )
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
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&rsquo;", "’")
        .replace("&lsquo;", "‘")
        .replace("&ldquo;", "“")
        .replace("&rdquo;", "”")
        .replace("&middot;", "·")
        .replace("&hellip;", "…")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–");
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
    let mut previous_blank = false;
    let mut lines = Vec::new();
    for line in collapsed.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if !previous_blank {
                lines.push(String::new());
            }
            previous_blank = true;
        } else {
            lines.push(trimmed.to_string());
            previous_blank = false;
        }
    }
    let trimmed = lines.join("\n").trim().to_string();
    if trimmed.chars().count() <= max_chars {
        return trimmed;
    }
    let prefix: String = trimmed.chars().take(max_chars).collect();
    format!("{prefix}\n\n[truncated at {max_chars} characters]")
}

/// Prefer a sentence boundary so excerpts read naturally in chat.
pub fn excerpt(text: &str, max_chars: usize) -> String {
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() <= max_chars {
        return compact;
    }
    let prefix: String = compact.chars().take(max_chars).collect();
    let boundary = prefix
        .char_indices()
        .rev()
        .find(|(_, character)| matches!(character, '.' | '!' | '?'))
        .map(|(index, character)| index + character.len_utf8())
        .filter(|index| *index >= max_chars / 2)
        .unwrap_or(prefix.len());
    let mut result = prefix[..boundary].trim().to_string();
    if result.chars().count() < max_chars {
        result.push('…');
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{document, excerpt, extract_text, ScrapeDocument};

    #[test]
    fn strips_markup_and_caps_length() {
        let html = "<html><head><style>x{}</style></head><body><h1>Hello</h1><p>World &amp; JARVIS</p></body></html>";
        let text = extract_text(html, 120);
        assert!(text.contains("Hello"));
        assert!(text.contains("World & JARVIS"));
        assert!(!text.contains("<h1>"));
    }

    #[test]
    fn decodes_html_entities() {
        let text = extract_text(
            "<p>Releases &#183; Rust &#x2192; 1.100 &middot; team&rsquo;s note</p>",
            120,
        );
        assert!(text.contains("Releases · Rust → 1.100 · team’s note"));
    }

    #[test]
    fn extracts_metadata_and_ignores_navigation() {
        let html = r#"<html><head><title>Rust News</title><meta name="description" content="Latest Rust news."><meta property="article:published_time" content="2026-11-28T10:00:00Z"></head><body><nav>Menu</nav><main><h1>Rust 1.100 released</h1><p>A new stable release is available.</p></main></body></html>"#;
        let doc = document(html, 500);
        assert_eq!(doc.title, "Rust News");
        assert_eq!(doc.description, "Latest Rust news.");
        assert_eq!(doc.published, "2026-11-28T10:00:00Z");
        assert!(doc.text.contains("Rust 1.100 released"));
        assert!(!doc.text.contains("Menu"));
    }

    #[test]
    fn format_includes_source_and_reading_length() {
        let doc = ScrapeDocument {
            url: "https://example.org/post".into(),
            title: "Example post".into(),
            description: "A short post.".into(),
            published: "2026-11-28".into(),
            text: "One two three four five six seven eight nine ten.".into(),
        };
        let formatted = doc.format();
        assert!(formatted.contains("Source: https://example.org/post"));
        assert!(formatted.contains("Title: Example post"));
        assert!(formatted.contains("Published: 2026-11-28"));
        assert!(formatted.contains("Length: ~1 min read (10 words)"));
    }

    #[test]
    fn excerpt_prefers_sentence_boundary() {
        let text = "First sentence is short enough. Second sentence has more detail about the release.";
        assert_eq!(excerpt(text, 31), "First sentence is short enough.");
    }
}
