use std::io::{Cursor, Read};
use std::path::Path;

use base64::{engine::general_purpose::STANDARD, Engine};

use crate::error::AppError;
use crate::models::AttachmentContext;
use crate::scrape;

pub const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_TEXT_CHARS: usize = 12_000;

const TEXT_EXTENSIONS: [&str; 28] = [
    "txt", "md", "markdown", "json", "jsonl", "csv", "tsv", "log", "xml", "html", "htm",
    "css", "js", "jsx", "ts", "tsx", "rs", "py", "go", "java", "c", "cpp", "h", "sh", "yaml",
    "yml", "toml", "sql",
];

pub fn analyze(name: &str, mime: &str, data_base64: &str) -> Result<AttachmentContext, AppError> {
    let max_encoded = (MAX_FILE_BYTES / 3) * 4 + 8;
    if data_base64.len() > max_encoded {
        return Err(AppError::InvalidInput(format!(
            "The file is too large to analyze. The limit is {MAX_FILE_BYTES} bytes."
        )));
    }
    let bytes = STANDARD
        .decode(data_base64.trim())
        .map_err(|error| AppError::InvalidInput(format!("Invalid file data: {error}")))?;
    if bytes.is_empty() {
        return Err(AppError::InvalidInput("The file is empty.".to_string()));
    }
    if bytes.len() > MAX_FILE_BYTES {
        return Err(AppError::InvalidInput(format!(
            "The file is {} bytes; the limit is {} bytes.",
            bytes.len(),
            MAX_FILE_BYTES
        )));
    }

    let size = bytes.len();
    let lower_name = name.to_ascii_lowercase();
    let extension = Path::new(&lower_name)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    let kind = if extension == "pdf" || mime == "application/pdf" {
        "pdf"
    } else if extension == "docx"
        || mime == "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
    {
        "docx"
    } else if is_image(extension, mime) {
        "image"
    } else if TEXT_EXTENSIONS.contains(&extension) || mime.starts_with("text/") {
        "text"
    } else {
        return Err(AppError::InvalidInput(format!(
            "Unsupported file type \"{extension}\". Attach text, markdown, JSON, CSV, HTML, PDF, or DOCX files."
        )));
    };

    let (content, truncated) = match kind {
        "pdf" => {
            let text = pdf_extract::extract_text_from_mem(&bytes)
                .map_err(|error| AppError::Tool(format!("Could not read PDF: {error}")))?;
            cap(clean_text(&text))
        }
        "docx" => {
            let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
                .map_err(|error| AppError::Tool(format!("Could not read DOCX: {error}")))?;
            let mut document = archive
                .by_name("word/document.xml")
                .map_err(|_| AppError::Tool("DOCX has no word/document.xml".to_string()))?;
            let mut xml = String::new();
            document.read_to_string(&mut xml)?;
            let text = scrape::extract_text(&xml, MAX_TEXT_CHARS);
            let complete = xml_is_complete(&xml, &text);
            (text, !complete)
        }
        "image" => (
            format!(
                "[Attached image: {name} ({mime}, {} bytes). This text-only local model cannot inspect image pixels; use a vision-capable model for visual analysis.]",
                size
            ),
            false,
        ),
        _ => cap(clean_text(&bytes_to_text(&bytes))),
    };

    Ok(AttachmentContext {
        name: name.to_string(),
        kind: kind.to_string(),
        mime: mime.to_string(),
        size,
        chars: content.chars().count(),
        truncated,
        content,
    })
}

fn is_image(extension: &str, mime: &str) -> bool {
    mime.starts_with("image/")
        || matches!(extension, "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic")
}

fn bytes_to_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units = bytes[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect::<Vec<_>>();
        return String::from_utf16_lossy(&units);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let units = bytes[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect::<Vec<_>>();
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn clean_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

fn cap(text: String) -> (String, bool) {
    let mut output = String::new();
    let mut truncated = false;
    for (index, character) in text.chars().enumerate() {
        if index >= MAX_TEXT_CHARS {
            truncated = true;
            break;
        }
        output.push(character);
    }
    (output, truncated)
}

fn xml_is_complete(xml: &str, text: &str) -> bool {
    xml.chars().count() <= MAX_TEXT_CHARS || text.chars().count() < MAX_TEXT_CHARS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyzes_plain_text() {
        let encoded = STANDARD.encode("Hello, JARVIS.\nSecond line.");
        let result = analyze("notes.txt", "text/plain", &encoded).unwrap();
        assert_eq!(result.kind, "text");
        assert!(result.content.contains("Hello, JARVIS."));
        assert!(!result.truncated);
    }

    #[test]
    fn rejects_unsupported_formats() {
        let encoded = STANDARD.encode([0u8, 1, 2, 3]);
        assert!(analyze("mystery.bin", "application/octet-stream", &encoded).is_err());
    }

    #[test]
    fn caps_long_text() {
        let encoded = STANDARD.encode("x".repeat(MAX_TEXT_CHARS + 50));
        let result = analyze("long.txt", "text/plain", &encoded).unwrap();
        assert_eq!(result.chars, MAX_TEXT_CHARS);
        assert!(result.truncated);
    }
}
