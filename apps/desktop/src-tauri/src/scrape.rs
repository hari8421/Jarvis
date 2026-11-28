use std::net::{IpAddr, SocketAddr};

use regex::Regex;
use reqwest::header::LOCATION;
use reqwest::{Client, Url};
use tokio::net::lookup_host;

use crate::error::AppError;

pub const MAX_CHARS: usize = 12_000;
const MAX_REDIRECTS: usize = 5;

/// SSRF boundary for every model-triggered page fetch. Only public web
/// addresses are allowed: loopback, private LAN, link-local (cloud metadata),
/// CGNAT, documentation, multicast, and reserved ranges are rejected.
fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, d] = ip.octets();
            !(ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_multicast()
                || ip.is_documentation()
                // 0.0.0.0/8 covers "this network" addresses (and mapped ::1).
                || a == 0
                // Carrier-grade NAT and benchmark ranges are not public web hosts.
                || (a == 100 && (64..=127).contains(&b))
                || (a == 198 && (18..=19).contains(&b))
                // 240.0.0.0/4 is reserved, including the metadata-style 240.x hosts.
                || a >= 240
                // Common cloud metadata endpoints that are not covered above.
                || (a == 169 && b == 254 && c == 169 && d == 254))
        }
        IpAddr::V6(ip) => {
            if let Some(mapped) = ip.to_ipv4() {
                return is_public_ip(IpAddr::V4(mapped));
            }
            let segments = ip.segments();
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
                // Documentation prefix 2001:db8::/32.
                || (segments[0] == 0x2001 && segments[1] == 0x0db8)
                // NAT64 well-known (64:ff9b::/96) and local-use (64:ff9b:1::/48)
                // prefixes encode an IPv4 destination.
                || (segments[0] == 0x0064 && segments[1] == 0xff9b && segments[2] == 0)
                || (segments[0] == 0x0064 && segments[1] == 0xff9b && segments[2] == 1))
        }
    }
}

fn parse_public_url(input: &str) -> Result<Url, AppError> {
    let url = Url::parse(input.trim()).map_err(|error| {
        AppError::InvalidInput(format!(
            "only valid http:// and https:// URLs are supported: {error}"
        ))
    })?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(AppError::InvalidInput(
            "only http:// and https:// URLs are supported".into(),
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::InvalidInput(
            "URLs with embedded credentials are not supported".into(),
        ));
    }
    let Some(host) = url.host_str() else {
        return Err(AppError::InvalidInput("URL must include a host".into()));
    };
    let literal = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or(host);
    if let Ok(ip) = literal.parse::<IpAddr>() {
        if !is_public_ip(ip) {
            return Err(AppError::InvalidInput(
                "private or non-public network addresses are not allowed".into(),
            ));
        }
    }
    Ok(url)
}

/// A URL whose hostname has already been resolved. The addresses are pinned
/// into the HTTP client so a later DNS answer cannot rebind the host to a
/// private address between validation and connection.
#[derive(Clone, Debug)]
struct ValidatedUrl {
    url: Url,
    addresses: Option<Vec<SocketAddr>>,
}

/// Resolve hostnames before connecting so domains that point at localhost or
/// a private address cannot bypass the literal-IP check.
async fn validate_public_url(input: &str) -> Result<ValidatedUrl, AppError> {
    let url = parse_public_url(input)?;
    let Some(host) = url.host_str() else {
        return Err(AppError::InvalidInput("URL must include a host".into()));
    };
    let literal = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or(host);
    if literal.parse::<IpAddr>().is_ok() {
        return Ok(ValidatedUrl {
            url,
            addresses: None,
        });
    }
    let port = url
        .port_or_known_default()
        .unwrap_or(if url.scheme() == "https" { 443 } else { 80 });
    let addresses = lookup_host((literal, port))
        .await
        .map_err(|error| AppError::InvalidInput(format!("could not resolve URL host: {error}")))?
        .collect::<Vec<_>>();
    if addresses.is_empty() {
        return Err(AppError::InvalidInput(
            "URL host did not resolve to a public address".into(),
        ));
    }
    if addresses.iter().any(|address| !is_public_ip(address.ip())) {
        return Err(AppError::InvalidInput(
            "private or non-public network addresses are not allowed".into(),
        ));
    }
    Ok(ValidatedUrl {
        url,
        addresses: Some(addresses),
    })
}

fn client_for(validated: &ValidatedUrl) -> Result<Client, AppError> {
    let mut builder = Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("JARVIS/0.1 (+local-first assistant)");
    if let (Some(host), Some(addresses)) = (validated.url.host_str(), &validated.addresses) {
        builder = builder.resolve_to_addrs(host, addresses);
    }
    builder
        .build()
        .map_err(|error| AppError::Tool(error.to_string()))
}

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
/// Redirects are followed manually so every hop is checked against the SSRF
/// boundary, including redirects returned by untrusted search results.
pub async fn fetch_document(url: &str, max_chars: usize) -> Result<ScrapeDocument, AppError> {
    let mut current = validate_public_url(url).await?;

    for _ in 0..=MAX_REDIRECTS {
        // A fresh client per hop pins that hop's validated DNS answer.
        let client = client_for(&current)?;
        let response = client.get(current.url.clone()).send().await?;
        if response.status().is_redirection() {
            let location = response
                .headers()
                .get(LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| AppError::InvalidInput("redirect without a location".into()))?;
            let next = current.url.join(location).map_err(|error| {
                AppError::InvalidInput(format!("invalid redirect URL: {error}"))
            })?;
            current = validate_public_url(next.as_str()).await?;
            continue;
        }
        let final_url = response.url().to_string();
        let html = response.error_for_status()?.text().await?;
        let mut document = document(&html, max_chars);
        document.url = final_url;
        return Ok(document);
    }
    Err(AppError::InvalidInput("too many redirects".into()))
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
    use super::{document, excerpt, extract_text, is_public_ip, parse_public_url, ScrapeDocument};
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    #[test]
    fn blocks_private_and_special_network_addresses() {
        for address in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "240.0.0.1",
        ] {
            let ip: IpAddr = address.parse().expect("IP address");
            assert!(!is_public_ip(ip), "{address} must be blocked");
        }
        for address in [
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "2001:db8::1",
            "64:ff9b::a9fe:a9fe",
            "64:ff9b:1::1",
        ] {
            let ip: IpAddr = address.parse().expect("IPv6 address");
            assert!(!is_public_ip(ip), "{address} must be blocked");
        }
        let public: IpAddr = "93.184.215.14".parse().expect("public IP");
        assert!(is_public_ip(public));
        assert!(is_public_ip(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))));
        assert!(is_public_ip(IpAddr::V6("2606:4700:4700::1111".parse::<Ipv6Addr>().unwrap())));
    }

    #[test]
    fn rejects_non_web_and_credentialed_urls() {
        assert!(parse_public_url("http://127.0.0.1:17890/api").is_err());
        assert!(parse_public_url("http://[::1]/").is_err());
        assert!(parse_public_url("file:///etc/passwd").is_err());
        assert!(parse_public_url("https://user:pass@example.com").is_err());
        assert!(parse_public_url("https://example.com/page").is_ok());
    }

    #[tokio::test]
    async fn rejects_hostnames_that_resolve_to_private_addresses() {
        assert!(
            super::validate_public_url("http://localhost:17890")
                .await
                .is_err()
        );
    }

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
