//! Local documents are explicitly opened by the user, never by a remote page IPC.
use std::{fs, io::{Read, self}, path::{Path, PathBuf}};
use url::Url;

pub const NATIVE: &[&str] = &[
    "html", "htm", "xhtml", "pdf", "xml", "svg", "png", "jpg", "jpeg", "jfif", "gif",
    "webp", "bmp", "ico", "avif", "apng", "mp3", "wav", "ogg", "oga", "opus", "flac",
    "m4a", "aac", "mp4", "m4v", "webm", "ogv",
];
pub const TEXT: &[&str] = &[
    "txt", "log", "md", "markdown", "csv", "tsv", "json", "jsonl", "yaml", "yml", "ini",
    "toml", "conf", "css", "js", "rs",
];
// Register only common non-source-code document/media types as Windows candidates.
pub const ASSOCIATIONS: &[&str] = &[
    "html", "htm", "xhtml", "pdf", "xml", "svg", "png", "jpg", "jpeg", "gif", "webp",
    "bmp", "ico", "avif", "txt", "log", "md", "csv", "tsv", "json", "mp3", "wav", "ogg",
    "flac", "mp4", "webm",
];

fn ext(path: &Path) -> Option<String> { Some(path.extension()?.to_str()?.to_ascii_lowercase()) }
fn local_drive(path: &Path) -> bool {
    let Some(s) = path.to_str() else { return false };
    let b = s.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/')
        && !s[3..].contains(':') && !s.chars().any(|c| c.is_control())
}
fn supported(path: &Path) -> bool {
    local_drive(path) && ext(path).map(|e| NATIVE.contains(&e.as_str()) || TEXT.contains(&e.as_str())).unwrap_or(false)
}
pub fn path_from_url(s: &str) -> Option<PathBuf> {
    if s.len() > 8192 || s.chars().any(|c| c.is_control()) { return None }
    let u = Url::parse(s).ok()?;
    if u.scheme() != "file" || u.host_str().map(|h| !h.is_empty() && h != "localhost").unwrap_or(false) { return None }
    let p = u.to_file_path().ok()?;
    supported(&p).then_some(p)
}
pub fn is_url(s: &str) -> bool { path_from_url(s).is_some() }
pub fn native_url(s: &str) -> bool {
    path_from_url(s).and_then(|p| ext(&p)).map(|e| NATIVE.contains(&e.as_str())).unwrap_or(false)
}
pub fn text_url(s: &str) -> bool {
    path_from_url(s).and_then(|p| ext(&p)).map(|e| TEXT.contains(&e.as_str())).unwrap_or(false)
}
pub fn title(s: &str) -> Option<String> { Some(path_from_url(s)?.file_name()?.to_string_lossy().into_owned()) }

pub fn from_path(p: &Path) -> Result<String, String> {
    let p = if p.is_absolute() { p.to_owned() } else { std::env::current_dir().map_err(|e| e.to_string())?.join(p) };
    if !supported(&p) { return Err("Формат файла или путь не поддерживается (нужен локальный диск).".into()) }
    if !p.is_file() { return Err(format!("Файл не найден или недоступен: {}", p.display())) }
    let u = Url::from_file_path(&p).map_err(|_| "Не удалось преобразовать путь в file URL".to_string())?.to_string();
    if !is_url(&u) { return Err("Некорректный или слишком длинный путь.".into()) }
    Ok(u)
}

/// None means ordinary browser input; Err means an explicit local target failed.
pub fn input(s: &str, from_shell: bool) -> Option<Result<String, String>> {
    let s = s.trim().trim_matches('"');
    if s.is_empty() || s.starts_with("--") { return None }
    if s.get(..5).map(|p| p.eq_ignore_ascii_case("file:")).unwrap_or(false) {
        return Some((|| {
            let p = path_from_url(s).ok_or_else(|| "Неподдерживаемый file URL".to_string())?;
            let canonical = from_path(&p)?;
            let source = Url::parse(s).map_err(|e| e.to_string())?;
            let mut u = Url::parse(&canonical).map_err(|e| e.to_string())?;
            u.set_query(source.query()); u.set_fragment(source.fragment());
            Ok(u.to_string())
        })());
    }
    let p = Path::new(s);
    let bytes = s.as_bytes();
    let explicit = (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        || s.starts_with('\\') || s.starts_with("./") || s.starts_with("../")
        || s.starts_with(".\\") || s.starts_with("..\\");
    if explicit || (from_shell && !s.contains("://") && (p.is_file() || ext(p).map(|e| NATIVE.contains(&e.as_str()) || TEXT.contains(&e.as_str())).unwrap_or(false))) {
        Some(from_path(p))
    } else { None }
}
fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() { match c { '&' => out.push_str("&amp;"), '<' => out.push_str("&lt;"), '>' => out.push_str("&gt;"), '"' => out.push_str("&quot;"), '\'' => out.push_str("&#39;"), '\0' => out.push('�'), _ => out.push(c) } }
    out
}
fn decode(bytes: &[u8]) -> String {
    if let Some(b) = bytes.strip_prefix(&[0xff, 0xfe]) {
        String::from_utf16_lossy(&b.chunks_exact(2).map(|x| u16::from_le_bytes([x[0],x[1]])).collect::<Vec<_>>())
    } else if let Some(b) = bytes.strip_prefix(&[0xfe, 0xff]) {
        String::from_utf16_lossy(&b.chunks_exact(2).map(|x| u16::from_be_bytes([x[0],x[1]])).collect::<Vec<_>>())
    } else { String::from_utf8_lossy(bytes.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(bytes)).into_owned() }
}
fn read_preview(path: &Path) -> io::Result<(String,bool)> {
    const LIMIT: usize = 256 * 1024;
    let mut data = Vec::new();
    fs::File::open(path)?.take((LIMIT + 1) as u64).read_to_end(&mut data)?;
    let truncated = data.len() > LIMIT; data.truncate(LIMIT);
    Ok((decode(&data), truncated))
}
/// Native formats use the Chromium file URL. Text formats use a small escaped,
/// offline document; no scripts, file uploads, or temporary copies.
/// Missing native files also receive an error page rather than a blank window.
pub fn preview_html(s: &str) -> Option<String> {
    let p = path_from_url(s)?;
    let name = title(s).unwrap_or_else(|| "Local file".into());
    let (body, note) = if text_url(s) {
        match read_preview(&p) {
            Ok((body, true)) => (body, "Предпросмотр первых 256 КиБ. Файл не изменён."),
            Ok((body, false)) => (body, "Локальный текстовый файл"),
            Err(e) => (format!("Не удалось прочитать файл: {e}"), "Ошибка открытия"),
        }
    } else if !p.is_file() { (format!("Файл не найден: {}", p.display()), "Ошибка открытия") } else { return None };
    Some(format!(r#"<!doctype html><html lang="ru"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{}</title><style>:root{{color-scheme:light dark}}body{{margin:24px;font:14px system-ui}}header{{padding:0 0 16px;border-bottom:1px solid #8886}}h1{{font-size:18px;overflow-wrap:anywhere}}pre{{font:13px/1.6 monospace;white-space:pre-wrap;overflow-wrap:anywhere}}small{{opacity:.75}}</style></head><body><header><h1>{}</h1><small>{}</small></header><pre>{}</pre></body></html>"#, escape(&name), escape(&name), escape(note), escape(&body)))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn escaping_is_inert() { assert_eq!(escape("<script>&\"'"), "&lt;script&gt;&amp;&quot;&#39;"); }
    #[test] fn utf16_and_bom() { assert_eq!(decode(&[0xff,0xfe,65,0]), "A"); assert_eq!(decode(&[0xef,0xbb,0xbf,65]), "A"); }
    #[test] fn formats() { assert!(NATIVE.contains(&"pdf")); assert!(TEXT.contains(&"json")); assert!(!NATIVE.contains(&"exe")); assert!(ASSOCIATIONS.iter().all(|e| NATIVE.contains(e) || TEXT.contains(e))); }
    #[cfg(windows)]
    #[test] fn windows_urls() {
        let dir = std::env::temp_dir().join(format!("z-file-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("Пример # 100%.HTML"); fs::write(&p, "<h1>OK</h1>").unwrap();
        let u = from_path(&p).unwrap(); assert!(u.contains("%23") && u.contains("%25") && u.contains("%20"));
        assert_eq!(path_from_url(&u).unwrap(), p); assert!(native_url(&u));
        assert_eq!(input(&u, false).unwrap().unwrap(), u);
        assert!(!is_url("https://example.com/a.pdf")); assert!(!is_url("file://server/share/a.pdf"));
        assert!(!is_url("file:///C:/Windows/a.exe")); assert!(from_path(&dir.join("missing.pdf")).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
