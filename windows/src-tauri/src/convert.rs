// File converters. Every conversion here really converts: the result is written to
// Downloads → DeX → Çevrilmiş and opens in the program it is meant for.
//
// Who does the work:
//   built in    text, tables and slide texts between txt/html/rtf/docx/odt/epub/pdf,
//               xlsx/ods/csv, pptx/ppsx/odp (formatting is not carried over); PDF text;
//               pictures between jpg/png/gif/bmp/tiff/svg and picture → PDF
//   LibreOffice when it is installed, office files keep their formatting, and the old
//               .doc / .xls / .ppt formats become possible
//   FFmpeg      mp3 wav mp4 mov avi, when ffmpeg.exe is on the PC
//   tar.exe     zip ⇄ tar ⇄ 7z (and reading rar) — Windows has it
//   WinRAR      writing .rar only
//
// A conversion that cannot be done is not offered: `options` says why, in words, so
// the screen can grey it out and explain it on hover.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;

use crate::docs::{self, Doc};
use crate::extract::hide_window;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvOpt {
    pub target: String,
    pub label: String,
    pub available: bool,
    pub reason: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvResult {
    pub path: String,
    pub name: String,
    pub bytes: u64,
}

/// Every format the screen shows, in the order of its cards.
const TARGETS: &[&str] = &[
    "docx", "doc", "pdf", "txt", "rtf", "odt", "html", "htm", "epub",
    "xlsx", "xls", "csv", "ods",
    "pptx", "ppt", "odp", "ppsx",
    "jpg", "jpeg", "png", "gif", "tif", "tiff", "bmp", "svg",
    "mp3", "wav", "mp4", "mov", "avi",
    "zip", "rar", "7z", "tar",
    "exe", "iso", "dmg", "apk",
];

pub fn out_dir() -> PathBuf {
    let base = std::env::var_os(crate::platform::HOME_VAR).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Downloads").join("DeX").join("Çevrilmiş")
}

// ── What kind of file is it ───────────────────────────────────────────────────

fn cat(ext: &str) -> &'static str {
    match ext {
        "docx" | "doc" | "pdf" | "txt" | "rtf" | "odt" | "html" | "htm" | "epub" => "doc",
        "xlsx" | "xls" | "csv" | "ods" => "sheet",
        "pptx" | "ppt" | "odp" | "ppsx" => "slides",
        "jpg" | "jpeg" | "png" | "gif" | "tif" | "tiff" | "bmp" | "svg" => "image",
        "mp3" | "wav" => "audio",
        "mp4" | "mov" | "avi" => "video",
        "zip" | "rar" | "7z" | "tar" => "archive",
        "exe" | "iso" | "dmg" | "apk" => "other",
        _ => "",
    }
}

fn cat_word(c: &str) -> &'static str {
    match c {
        "doc" => "sənəd",
        "sheet" => "cədvəl",
        "slides" => "təqdimat",
        "image" => "şəkil",
        "audio" => "səs",
        "video" => "video",
        "archive" => "arxiv",
        _ => "fayl",
    }
}

fn norm(ext: &str) -> String {
    ext.trim_start_matches('.').to_lowercase()
}

const BUILTIN_READ: &[&str] = &["txt", "csv", "html", "htm", "rtf", "docx", "odt", "epub", "pdf", "xlsx", "ods", "pptx", "ppsx", "odp"];
const BUILTIN_WRITE: &[&str] = &["txt", "html", "htm", "rtf", "docx", "odt", "epub", "pdf", "xlsx", "ods", "csv", "pptx", "ppsx", "odp"];

// ── Other programs ────────────────────────────────────────────────────────────

fn program_files() -> Vec<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"].iter().filter_map(|v| std::env::var_os(v)).map(PathBuf::from).collect()
}

/// WinRAR's console tool, when it is on this PC.
pub fn find_rar() -> Option<PathBuf> {
    for root in program_files() {
        let p = root.join("WinRAR").join("Rar.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    crate::platform::find_on_path("rar")
}

pub fn find_soffice() -> Option<PathBuf> {
    for root in program_files() {
        let p = root.join("LibreOffice").join("program").join("soffice.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    crate::platform::find_on_path("soffice")
}

pub fn find_ffmpeg() -> Option<PathBuf> {
    let own = crate::platform::local_dir().join("bin").join(if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" });
    if own.is_file() {
        return Some(own);
    }
    for root in program_files() {
        let p = root.join("ffmpeg").join("bin").join("ffmpeg.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    let c = PathBuf::from("C:\\ffmpeg\\bin\\ffmpeg.exe");
    if c.is_file() {
        return Some(c);
    }
    crate::platform::find_on_path("ffmpeg")
}

fn tar_path() -> String {
    if cfg!(windows) {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
        let tar = format!("{root}\\System32\\tar.exe");
        if Path::new(&tar).exists() { tar } else { "tar".to_string() }
    } else {
        "bsdtar".to_string()
    }
}

fn tar_available() -> bool {
    if cfg!(windows) { true } else { crate::platform::find_on_path("bsdtar").is_some() }
}

// ── Routes ────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Debug)]
enum Route {
    Builtin,
    Soffice,
    Image,
    Ffmpeg,
    Tar,
    Rar,
}

const SOFFICE_DOC_IN: &[&str] = &["docx", "doc", "odt", "rtf", "html", "htm"];
const SOFFICE_DOC_OUT: &[&str] = &["docx", "doc", "odt", "rtf", "txt", "html", "htm", "pdf", "epub"];
const SOFFICE_SHEET: &[&str] = &["xlsx", "xls", "ods", "csv"];
const SOFFICE_SHEET_OUT: &[&str] = &["xlsx", "xls", "ods", "csv", "pdf", "html", "htm"];
const SOFFICE_SLIDES: &[&str] = &["pptx", "ppt", "odp", "ppsx"];
const SOFFICE_SLIDES_OUT: &[&str] = &["pptx", "ppt", "odp", "ppsx", "pdf"];

fn soffice_supports(src: &str, target: &str) -> bool {
    (SOFFICE_DOC_IN.contains(&src) && SOFFICE_DOC_OUT.contains(&target))
        || (SOFFICE_SHEET.contains(&src) && SOFFICE_SHEET_OUT.contains(&target))
        || (SOFFICE_SLIDES.contains(&src) && SOFFICE_SLIDES_OUT.contains(&target))
}

fn legacy(e: &str) -> bool {
    matches!(e, "doc" | "xls" | "ppt")
}

/// Which way a conversion goes, or why it cannot.
fn route(src: &str, target: &str) -> Result<Route, String> {
    let (s, t) = (src.to_uppercase(), target.to_uppercase());
    if src == target {
        return Err(format!("Fayl artıq {s} formatındadır"));
    }
    let (cs, ct) = (cat(src), cat(target));
    if cs.is_empty() {
        return Err("Bu fayl növü tanınmadı".into());
    }
    if cs == "other" {
        return Err(format!("{s} proqram və ya disk faylıdır, başqa formata çevrilmir"));
    }
    if ct == "other" {
        return Err(format!("{s} faylından {t} düzəltmək olmur: {t} proqram və ya disk formatıdır"));
    }
    let office = |c: &str| matches!(c, "doc" | "sheet" | "slides");
    if office(cs) && office(ct) {
        let builtin = BUILTIN_READ.contains(&src) && BUILTIN_WRITE.contains(&target);
        let lo = soffice_supports(src, target) && find_soffice().is_some();
        let simple_src = matches!(src, "txt" | "csv");
        if builtin && (simple_src || !lo) {
            return Ok(Route::Builtin);
        }
        if lo {
            return Ok(Route::Soffice);
        }
        if builtin {
            return Ok(Route::Builtin);
        }
        if legacy(src) {
            return Err(format!("{s} köhnə Microsoft formatıdır; onu oxumaq üçün LibreOffice lazımdır (bu kompüterdə tapılmadı)"));
        }
        if legacy(target) {
            return Err(format!("{t} köhnə Microsoft formatıdır; yazmaq üçün LibreOffice lazımdır (bu kompüterdə tapılmadı)"));
        }
        return Err(format!("{s} faylını {t} formatına çevirmək üçün LibreOffice lazımdır (bu kompüterdə tapılmadı)"));
    }
    if cs == "image" && ct == "image" {
        return Ok(Route::Image);
    }
    if cs == "image" && target == "pdf" {
        return Ok(Route::Image);
    }
    if src == "pdf" && ct == "image" {
        return Err("PDF səhifələrini şəkilə çevirmək üçün PDF göstərici lazımdır, DeX-də yoxdur".into());
    }
    if matches!(cs, "audio" | "video") && matches!(ct, "audio" | "video") {
        if cs == "audio" && ct == "video" {
            return Err(format!("{s} səs faylıdır, ondan video düzəltmək olmur"));
        }
        return if find_ffmpeg().is_some() {
            Ok(Route::Ffmpeg)
        } else {
            Err("Səs və video çevirmək üçün FFmpeg lazımdır; bu kompüterdə tapılmadı (ffmpeg.exe faylını DeX\\bin qovluğuna qoy)".into())
        };
    }
    if cs == "archive" && ct == "archive" {
        if target == "rar" {
            return if find_rar().is_some() && tar_available() { Ok(Route::Rar) } else { Err("RAR yazmaq üçün WinRAR lazımdır; bu kompüterdə tapılmadı".into()) };
        }
        return if tar_available() { Ok(Route::Tar) } else { Err("Arxivləri çevirmək üçün tar proqramı tapılmadı".into()) };
    }
    Err(format!("{s} {} faylıdır, {t} isə {} formatıdır: belə çevirmək mümkün deyil", cat_word(cs), cat_word(ct)))
}

pub fn options(ext: &str) -> Vec<ConvOpt> {
    let ext = norm(ext);
    TARGETS
        .iter()
        .map(|t| {
            let (available, reason) = match route(&ext, t) {
                Ok(_) => (true, String::new()),
                Err(r) => (false, r),
            };
            ConvOpt { target: t.to_string(), label: t.to_uppercase(), available, reason }
        })
        .collect()
}

/// The one-line reason a conversion cannot be done (or empty when it can). For the chat.
pub fn why_not(src: &str, target: &str) -> String {
    route(&norm(src), &norm(target)).err().unwrap_or_default()
}

// ── Doing it ──────────────────────────────────────────────────────────────────

fn safe_stem(name: &str) -> String {
    let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "fayl".to_string());
    let cleaned: String = stem.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')') { c } else { '_' }).collect();
    let t = cleaned.trim().trim_matches('.').to_string();
    if t.is_empty() { "fayl".into() } else { t.chars().take(80).collect() }
}

fn free_name(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut p = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    p
}

fn result_of(path: &Path) -> Result<ConvResult, String> {
    let meta = std::fs::metadata(path).map_err(|_| "Nəticə faylı yaradılmadı".to_string())?;
    Ok(ConvResult {
        path: path.to_string_lossy().to_string(),
        name: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        bytes: meta.len(),
    })
}

enum Input<'a> {
    Bytes(&'a [u8]),
    File(&'a Path),
}

impl Input<'_> {
    fn bytes(&self) -> Result<Vec<u8>, String> {
        match self {
            Input::Bytes(b) => Ok(b.to_vec()),
            Input::File(p) => std::fs::read(p).map_err(|e| format!("Fayl oxuna bilmədi: {e}")),
        }
    }

    /// A path the other programs can read: the file itself, or the bytes put in `tmp`.
    fn path(&self, tmp: &Path, ext: &str) -> Result<PathBuf, String> {
        match self {
            Input::File(p) => Ok(p.to_path_buf()),
            Input::Bytes(b) => {
                std::fs::create_dir_all(tmp).map_err(|e| e.to_string())?;
                let p = tmp.join(format!("input.{ext}"));
                std::fs::write(&p, b).map_err(|e| e.to_string())?;
                Ok(p)
            }
        }
    }
}

fn convert_core(name: &str, input: Input, target: &str) -> Result<ConvResult, String> {
    let src = norm(&Path::new(name).extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default());
    let target = norm(target);
    let r = route(&src, &target)?;
    let dir = out_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Qovluq yaradıla bilmədi: {e}"))?;
    let stem = safe_stem(name);
    let out = free_name(&dir, &stem, &target);
    let tmp = std::env::temp_dir().join(format!("dex-conv-{}-{}", std::process::id(), docs::crc32(name.as_bytes())));

    let done = match r {
        Route::Builtin => builtin(&src, &input.bytes()?, &target, &out),
        Route::Image => image_route(&src, &input.bytes()?, &target, &out),
        Route::Soffice => match soffice_route(&input, &src, &target, &out, &tmp) {
            Ok(()) => Ok(()),
            // LibreOffice failed (or is busy): the built-in path still gives the text
            Err(e) => {
                if BUILTIN_READ.contains(&src.as_str()) && BUILTIN_WRITE.contains(&target.as_str()) {
                    builtin(&src, &input.bytes()?, &target, &out)
                } else {
                    Err(e)
                }
            }
        },
        Route::Ffmpeg => ffmpeg_route(&input, &src, &target, &out, &tmp),
        Route::Tar | Route::Rar => archive_route(&input, &src, &out, &tmp, r == Route::Rar),
    };
    let _ = std::fs::remove_dir_all(&tmp);
    if let Err(e) = done {
        let _ = std::fs::remove_file(&out);
        return Err(e);
    }
    result_of(&out)
}

pub fn convert(name: &str, data: &[u8], target: &str) -> Result<ConvResult, String> {
    if data.is_empty() {
        return Err("Fayl boşdur".into());
    }
    convert_core(name, Input::Bytes(data), target)
}

pub fn convert_path(path: &str, target: &str) -> Result<ConvResult, String> {
    let p = Path::new(path);
    if !p.is_file() {
        return Err("Fayl tapılmadı".into());
    }
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    convert_core(&name, Input::File(p), target)
}

// ── Built in: documents ───────────────────────────────────────────────────────

fn builtin(src: &str, data: &[u8], target: &str, out: &Path) -> Result<(), String> {
    let doc: Doc = docs::read_doc(src, data)?;
    let bytes = match target {
        "txt" => docs::write_txt(&doc),
        "html" | "htm" => docs::write_html(&doc),
        "rtf" => docs::write_rtf(&doc),
        "docx" => docs::write_docx(&doc),
        "odt" => docs::write_odt(&doc),
        "epub" => docs::write_epub(&doc),
        "pdf" => docs::write_pdf(&doc)?,
        "xlsx" => docs::write_xlsx(&doc),
        "ods" => docs::write_ods(&doc),
        "csv" => docs::write_csv(&doc),
        "pptx" => docs::write_pptx(&doc, false),
        "ppsx" => docs::write_pptx(&doc, true),
        "odp" => docs::write_odp(&doc),
        _ => return Err("Bu çevirmə mövcud deyil".into()),
    };
    std::fs::write(out, bytes).map_err(|e| format!("Fayl yazıla bilmədi: {e}"))
}

// ── Built in: pictures ────────────────────────────────────────────────────────

fn load_image(src: &str, data: &[u8]) -> Result<image::DynamicImage, String> {
    if src == "svg" {
        let tree = resvg::usvg::Tree::from_data(data, &resvg::usvg::Options::default()).map_err(|_| "SVG faylı oxuna bilmədi".to_string())?;
        let size = tree.size();
        let k = (2048.0 / size.width().max(1.0)).clamp(0.25, 4.0);
        let (w, h) = ((size.width() * k).ceil().max(1.0) as u32, (size.height() * k).ceil().max(1.0) as u32);
        let mut pix = resvg::tiny_skia::Pixmap::new(w, h).ok_or("SVG şəkli çox böyükdür")?;
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(k, k), &mut pix.as_mut());
        // tiny-skia keeps premultiplied colour; pictures want it straight
        let mut raw = pix.data().to_vec();
        for p in raw.chunks_exact_mut(4) {
            let a = p[3] as u32;
            if a > 0 && a < 255 {
                for c in &mut p[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        let img = image::RgbaImage::from_raw(w, h, raw).ok_or("SVG çevrilmədi")?;
        return Ok(image::DynamicImage::ImageRgba8(img));
    }
    let fmt = image::ImageFormat::from_extension(src).ok_or("Şəkil formatı tanınmadı")?;
    image::load_from_memory_with_format(data, fmt).map_err(|e| format!("Şəkil oxuna bilmədi: {e}"))
}

/// Pictures with transparency go onto white where the format has none.
fn flatten(img: &image::DynamicImage) -> image::RgbImage {
    let rgba = img.to_rgba8();
    let mut out = image::RgbImage::new(rgba.width(), rgba.height());
    for (x, y, p) in rgba.enumerate_pixels() {
        let a = p[3] as f32 / 255.0;
        let mix = |c: u8| (c as f32 * a + 255.0 * (1.0 - a)).round() as u8;
        out.put_pixel(x, y, image::Rgb([mix(p[0]), mix(p[1]), mix(p[2])]));
    }
    out
}

fn encode_jpeg(img: &image::DynamicImage) -> Result<Vec<u8>, String> {
    let rgb = flatten(img);
    let mut buf = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 90).encode_image(&rgb).map_err(|e| e.to_string())?;
    Ok(buf)
}

fn encode_as(img: &image::DynamicImage, fmt: image::ImageFormat) -> Result<Vec<u8>, String> {
    let mut cur = std::io::Cursor::new(Vec::new());
    img.write_to(&mut cur, fmt).map_err(|e| e.to_string())?;
    Ok(cur.into_inner())
}

fn image_route(src: &str, data: &[u8], target: &str, out: &Path) -> Result<(), String> {
    let img = load_image(src, data)?;
    let bytes = match target {
        "jpg" | "jpeg" => encode_jpeg(&img)?,
        "png" => encode_as(&img, image::ImageFormat::Png)?,
        "gif" => encode_as(&image::DynamicImage::ImageRgba8(img.to_rgba8()), image::ImageFormat::Gif)?,
        "bmp" => encode_as(&image::DynamicImage::ImageRgb8(flatten(&img)), image::ImageFormat::Bmp)?,
        "tif" | "tiff" => encode_as(&image::DynamicImage::ImageRgba8(img.to_rgba8()), image::ImageFormat::Tiff)?,
        "svg" => {
            let png = encode_as(&img, image::ImageFormat::Png)?;
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><image width=\"{w}\" height=\"{h}\" xlink:href=\"data:image/png;base64,{}\"/></svg>\n",
                docs::base64(&png),
                w = img.width(),
                h = img.height()
            )
            .into_bytes()
        }
        "pdf" => docs::pdf_from_jpeg(&encode_jpeg(&img)?, img.width(), img.height()),
        _ => return Err("Bu çevirmə mövcud deyil".into()),
    };
    std::fs::write(out, bytes).map_err(|e| format!("Fayl yazıla bilmədi: {e}"))
}

// ── Other programs ────────────────────────────────────────────────────────────

fn run(cmd: &mut Command) -> Result<(), String> {
    hide_window(cmd);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    let out = cmd.output().map_err(|e| format!("Proqram işə düşmədi: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr);
        Err(format!("Çevirmə alınmadı: {}", msg.trim().chars().take(200).collect::<String>()))
    }
}

fn soffice_filter(target: &str) -> &'static str {
    match target {
        "pdf" => "pdf",
        "docx" => "docx",
        "doc" => "doc",
        "odt" => "odt",
        "rtf" => "rtf",
        "txt" => "txt:Text (encoded):UTF8",
        "html" | "htm" => "html",
        "epub" => "epub",
        "xlsx" => "xlsx",
        "xls" => "xls",
        "ods" => "ods",
        "csv" => "csv:Text - txt - csv (StarCalc):44,34,76,1",
        "pptx" => "pptx",
        "ppt" => "ppt",
        "odp" => "odp",
        _ => "ppsx:Impress MS PowerPoint 2007 XML AutoPlay",
    }
}

fn soffice_route(input: &Input, src: &str, target: &str, out: &Path, tmp: &Path) -> Result<(), String> {
    let soffice = find_soffice().ok_or("LibreOffice tapılmadı")?;
    let file = input.path(tmp, src)?;
    let outdir = tmp.join("lo-out");
    std::fs::create_dir_all(&outdir).map_err(|e| e.to_string())?;
    let profile = tmp.join("lo-profile");
    let p = profile.to_string_lossy().replace('\\', "/");
    let uri = if p.starts_with('/') { format!("file://{p}") } else { format!("file:///{p}") };
    let mut cmd = Command::new(soffice);
    cmd.arg(format!("-env:UserInstallation={uri}")).args(["--headless", "--norestore", "--convert-to", soffice_filter(target), "--outdir"]).arg(&outdir).arg(&file);
    run(&mut cmd)?;
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let produced_ext = soffice_filter(target).split(':').next().unwrap_or(target);
    let produced = outdir.join(format!("{stem}.{produced_ext}"));
    if !produced.is_file() {
        return Err("LibreOffice nəticə yaratmadı".into());
    }
    std::fs::copy(&produced, out).map_err(|e| e.to_string())?;
    Ok(())
}

fn ffmpeg_route(input: &Input, src: &str, target: &str, out: &Path, tmp: &Path) -> Result<(), String> {
    let ffmpeg = find_ffmpeg().ok_or("FFmpeg tapılmadı")?;
    let file = input.path(tmp, src)?;
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-y", "-hide_banner", "-loglevel", "error", "-i"]).arg(&file);
    match target {
        "mp3" => cmd.args(["-vn", "-codec:a", "libmp3lame", "-q:a", "2"]),
        "wav" => cmd.args(["-vn", "-codec:a", "pcm_s16le"]),
        "mp4" => cmd.args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "23", "-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart"]),
        "mov" => cmd.args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "23", "-pix_fmt", "yuv420p", "-c:a", "aac"]),
        _ => cmd.args(["-c:v", "mpeg4", "-q:v", "4", "-c:a", "libmp3lame"]), // avi
    };
    cmd.arg(out);
    run(&mut cmd)
}

fn archive_route(input: &Input, src: &str, out: &Path, tmp: &Path, to_rar: bool) -> Result<(), String> {
    // tar.exe (Windows' bundled bsdtar) and WinRAR can both mishandle a path with
    // non-ASCII characters — like our own "Çevrilmiş" output folder — depending on the
    // system's active code page: it reads/writes the wrong file or errors out entirely.
    // So every path we actually hand to those external programs is a plain-ASCII one
    // inside `tmp`; only Rust's own (Unicode-safe) fs::copy/rename ever touches `out`
    // or the original, possibly non-ASCII, input file.
    let orig_file = input.path(tmp, src)?;
    let file = if orig_file.to_str().is_some_and(|s| s.is_ascii()) {
        orig_file.clone()
    } else {
        let ascii_in = tmp.join(format!("in.{src}"));
        std::fs::copy(&orig_file, &ascii_in).map_err(|e| format!("Fayl oxuna bilmədi: {e}"))?;
        ascii_in
    };
    let content = tmp.join("content");
    std::fs::create_dir_all(&content).map_err(|e| e.to_string())?;
    run(Command::new(tar_path()).arg("-xf").arg(&file).arg("-C").arg(&content))?;
    let out_ext = out.extension().and_then(|e| e.to_str()).unwrap_or("zip");
    let ascii_out = tmp.join(format!("out.{out_ext}"));
    if to_rar {
        let rar = find_rar().ok_or("WinRAR tapılmadı")?;
        let mut cmd = Command::new(rar);
        cmd.arg("a").arg("-r").arg("-ep1").arg("-y").arg("-idq").arg(&ascii_out).arg("*").current_dir(&content);
        run(&mut cmd)?;
    } else {
        // tar picks zip / 7zip / tar from the file name
        run(Command::new(tar_path()).arg("-a").arg("-cf").arg(&ascii_out).arg("-C").arg(&content).arg("."))?;
    }
    std::fs::rename(&ascii_out, out).or_else(|_| std::fs::copy(&ascii_out, out).map(|_| ())).map_err(|e| format!("Fayl köçürülə bilmədi: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conv(name: &str, data: &[u8], target: &str) -> ConvResult {
        convert(name, data, target).unwrap_or_else(|e| panic!("{name} → {target}: {e}"))
    }

    #[test]
    fn text_goes_round_the_office_formats() {
        let text = "Salam dünya\nƏli, Aylin və Çingiz: ı ş ğ ö ü\n\tgirinti";
        for t in ["docx", "odt", "rtf", "html", "epub", "pdf", "xlsx", "ods", "csv", "pptx", "ppsx", "odp"] {
            let r = conv("sinaq.txt", text.as_bytes(), t);
            let back = std::fs::read(&r.path).unwrap();
            let doc = docs::read_doc(t, &back).unwrap_or_else(|e| panic!("reading {t}: {e}"));
            let all = doc.pages().join("\n");
            assert!(all.contains("Çingiz"), "{t} lost the text: {all:?}");
            assert!(all.contains("ı ş ğ ö ü") || t == "csv" || t == "xlsx" || t == "ods", "{t} lost the letters: {all:?}");
        }
    }

    #[test]
    fn what_cannot_be_done_says_why() {
        let o = options("txt");
        let zip = o.iter().find(|x| x.target == "zip").unwrap();
        assert!(!zip.available && zip.reason.contains("sənəd"), "{}", zip.reason);
        let exe = o.iter().find(|x| x.target == "exe").unwrap();
        assert!(!exe.available);
        let pdf = o.iter().find(|x| x.target == "pdf").unwrap();
        assert!(pdf.available);
        assert!(options("exe").iter().all(|x| !x.available));
        assert!(!why_not("txt", "txt").is_empty());
    }

    #[test]
    fn pictures_convert_between_formats_and_to_pdf() {
        let mut img = image::RgbaImage::new(40, 30);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = image::Rgba([(x * 6) as u8, (y * 8) as u8, 120, 255]);
        }
        let mut cur = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img).write_to(&mut cur, image::ImageFormat::Png).unwrap();
        let png = cur.into_inner();
        for t in ["jpg", "gif", "bmp", "tiff", "svg", "pdf"] {
            let r = conv("sekil.png", &png, t);
            assert!(r.bytes > 100, "{t}");
        }
        let svg = conv("sekil.png", &png, "svg");
        let svg_bytes = std::fs::read(&svg.path).unwrap();
        let back = conv("sekil.svg", &svg_bytes, "png");
        assert!(back.bytes > 100);
    }

    #[test]
    fn pdf_has_real_unicode_text() {
        let doc = Doc::Text(vec!["Əhməd ışıq şəhər ğ çay öyrən üzüm\nikinci sətir".to_string()]);
        let pdf = docs::write_pdf(&doc).unwrap();
        let pages = docs::pdf_pages(&pdf).unwrap();
        assert!(pages[0].contains("Əhməd"), "{:?}", pages);
        assert!(pages[0].contains("ışıq şəhər"), "{:?}", pages);
    }

    #[test]
    fn archives_swap_with_tar() {
        if !tar_available() {
            return;
        }
        let dir = std::env::temp_dir().join("dex-arch-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "salam").unwrap();
        let zip = dir.join("t.zip");
        run(Command::new(tar_path()).arg("-a").arg("-cf").arg(&zip).arg("-C").arg(&dir).arg("a.txt")).unwrap();
        for t in ["tar", "7z"] {
            let r = convert_path(zip.to_str().unwrap(), t).unwrap_or_else(|e| panic!("zip → {t}: {e}"));
            assert!(r.bytes > 20);
        }
    }

    #[test]
    fn office_files_are_written_for_other_programs() {
        let dir = std::env::temp_dir().join("dex-office-test");
        let _ = std::fs::create_dir_all(&dir);
        let rows = Doc::Table(vec![("Sınaq".into(), vec![vec!["Ad".into(), "Bal".into()], vec!["Əli".into(), "95".into()]])]);
        std::fs::write(dir.join("t.xlsx"), docs::write_xlsx(&rows)).unwrap();
        std::fs::write(dir.join("t.ods"), docs::write_ods(&rows)).unwrap();
        let text = Doc::Text(vec!["Salam dünya\nİkinci sətir".to_string(), "Səhifə iki".to_string()]);
        std::fs::write(dir.join("t.docx"), docs::write_docx(&text)).unwrap();
        std::fs::write(dir.join("t.odt"), docs::write_odt(&text)).unwrap();
        std::fs::write(dir.join("t.epub"), docs::write_epub(&text)).unwrap();
        std::fs::write(dir.join("t.pptx"), docs::write_pptx(&text, false)).unwrap();
        std::fs::write(dir.join("t.ppsx"), docs::write_pptx(&text, true)).unwrap();
        std::fs::write(dir.join("t.odp"), docs::write_odp(&text)).unwrap();
        std::fs::write(dir.join("t.rtf"), docs::write_rtf(&text)).unwrap();
        std::fs::write(dir.join("t.pdf"), docs::write_pdf(&text).unwrap()).unwrap();
    }

    #[test]
    fn xlsx_numbers_and_columns_survive() {
        let doc = Doc::Table(vec![("A".into(), vec![vec!["Ad".into(), "".into(), "Bal".into()], vec!["Əli".into(), "".into(), "95".into()]])]);
        let back = docs::read_doc("xlsx", &docs::write_xlsx(&doc)).unwrap();
        let rows = back.sheets();
        assert_eq!(rows[0].1[1][2], "95");
        assert_eq!(rows[0].1[0][0], "Ad");
    }
}
