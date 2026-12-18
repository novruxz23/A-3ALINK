// Turns a file into plain text the model can read: text and code files as they
// are, PDF through pdf-extract, Word / PowerPoint / Excel / OpenDocument by
// unzipping them with the tar.exe that ships with Windows 10 and 11 and
// stripping the XML. Images are not text; the caller says so.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

/// Keeps a PowerShell / tar window from flashing up.
#[cfg(windows)]
pub fn hide_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}

#[cfg(not(windows))]
pub fn hide_window(_cmd: &mut Command) {}

/// Reads `path` as text, cut to `max_chars` characters.
pub fn read_any(path: &str, max_chars: usize) -> Result<String, String> {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let text = match ext.as_str() {
        "pdf" => pdf_text(path)?,
        "docx" => zip_text(path, &["word/document.xml"])?,
        "pptx" => zip_text(path, &["ppt/slides/slide*.xml"])?,
        "xlsx" => zip_text(path, &["xl/sharedStrings.xml"])?,
        "odt" | "ods" | "odp" => zip_text(path, &["content.xml"])?,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" => {
            return Err("this is an image, and this model can only read text (a Gemini key can see images)".into());
        }
        _ => plain_text(path)?,
    };

    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("the file has no readable text".into());
    }
    let total = text.chars().count();
    if total > max_chars {
        let mut cut: String = text.chars().take(max_chars).collect();
        cut.push_str(&format!("\n[... cut here, {total} characters in total]"));
        return Ok(cut);
    }
    Ok(text)
}

fn plain_text(path: &str) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("cannot open: {e}"))?;
    let mut bytes = Vec::new();
    file.take(5_000_000)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("cannot read: {e}"))?;
    let head = &bytes[..bytes.len().min(4096)];
    if head.contains(&0u8) {
        return Err("this is a binary file, not text".into());
    }
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

fn pdf_text(path: &str) -> Result<String, String> {
    let owned = path.to_string();
    // pdf-extract can panic on odd files; the release build unwinds so that
    // costs one failed read instead of the whole app.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pdf_extract::extract_text(&owned)));
    match result {
        Ok(Ok(text)) => {
            if text.trim().is_empty() {
                Err("no text in this PDF (a scan or images only)".into())
            } else {
                Ok(text)
            }
        }
        Ok(Err(e)) => Err(format!("cannot read this PDF: {e}")),
        Err(_) => Err("cannot read this PDF".into()),
    }
}

/// Prints the given members of a zip-based document with tar.exe and turns the XML into text.
fn zip_text(path: &str, members: &[&str]) -> Result<String, String> {
    // The full path matters: a GNU tar earlier in PATH (Git for Windows) cannot read zip.
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    let tar = format!("{root}\\System32\\tar.exe");
    let program = if Path::new(&tar).exists() { tar } else { "tar".to_string() };

    let mut cmd = Command::new(program);
    cmd.arg("-xOf").arg(path);
    for m in members {
        cmd.arg(m);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    hide_window(&mut cmd);
    let out = cmd.output().map_err(|e| format!("cannot open this document: {e}"))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("cannot read this document".into());
    }
    Ok(xml_to_text(&String::from_utf8_lossy(&out.stdout)))
}

fn xml_to_text(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len() / 3);
    let mut chars = xml.chars();
    while let Some(c) = chars.next() {
        if c != '<' {
            out.push(c);
            continue;
        }
        let mut tag = String::new();
        for t in chars.by_ref() {
            if t == '>' {
                break;
            }
            tag.push(t);
        }
        let closing = tag.starts_with('/');
        let name = tag
            .trim_start_matches('/')
            .split(|ch: char| ch.is_whitespace() || ch == '/')
            .next()
            .unwrap_or("");
        let newline = if closing {
            matches!(name, "w:p" | "a:p" | "text:p" | "text:h" | "row" | "si" | "table:table-row")
        } else {
            matches!(name, "w:br" | "text:line-break")
        };
        if newline {
            out.push('\n');
        } else if matches!(name, "w:tab" | "text:tab") || (closing && matches!(name, "w:tc" | "table:table-cell")) {
            out.push(' ');
        }
    }

    let out = out
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&");

    // Trim lines and squeeze runs of blank lines.
    let mut cleaned = String::with_capacity(out.len());
    let mut blank = 0;
    for line in out.lines() {
        let line = line.trim();
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        cleaned.push_str(line);
        cleaned.push('\n');
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use super::xml_to_text;

    #[test]
    fn word_xml_becomes_lines() {
        let xml = "<w:p><w:r><w:t>Merhaba &amp; hos geldin</w:t></w:r></w:p><w:p><w:r><w:t>Ikinci</w:t></w:r></w:p>";
        assert_eq!(xml_to_text(xml).trim(), "Merhaba & hos geldin\nIkinci");
    }
}
