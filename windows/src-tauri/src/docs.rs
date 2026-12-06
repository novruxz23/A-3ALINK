// Reading and writing documents without any other program installed.
//
// A file is read into a small neutral form (`Doc`: text pages, table sheets or slides)
// and written out from it in the wanted format. Formatting (fonts, colours, pictures
// inside a document) is not carried over — the text, the tables and the slide texts
// are. When Microsoft/LibreOffice is available, convert.rs prefers it for fidelity.

use std::collections::BTreeMap;

pub enum Doc {
    /// Pages of text; each page is its lines/paragraphs joined by \n.
    Text(Vec<String>),
    /// Sheets: a name and rows of cells.
    Table(Vec<(String, Vec<Vec<String>>)>),
    /// Slides: a title and the lines under it.
    Slides(Vec<(String, Vec<String>)>),
}

// ── Small XML helpers ─────────────────────────────────────────────────────────

pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some(j) = rest.find(';') {
            if j <= 10 {
                let ent = &rest[1..j];
                let rep = match ent {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some(' '),
                    e if e.starts_with("#x") || e.starts_with("#X") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32),
                    e if e.starts_with('#') => e[1..].parse::<u32>().ok().and_then(char::from_u32),
                    _ => None,
                };
                if let Some(c) = rep {
                    out.push(c);
                    rest = &rest[j + 1..];
                    continue;
                }
            }
        }
        out.push('&');
        rest = &rest[1..];
    }
    out.push_str(rest);
    out
}

pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' && c != '\r' => {}
            c => o.push(c),
        }
    }
    o
}

enum Ev<'a> {
    Open(&'a str, &'a str, bool),
    Close(&'a str),
    Text(&'a str),
}

fn events(xml: &str) -> Vec<Ev<'_>> {
    let mut out = Vec::new();
    let b = xml.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'<' {
            if xml[i..].starts_with("<!--") {
                i = xml[i..].find("-->").map(|j| i + j + 3).unwrap_or(b.len());
                continue;
            }
            if xml[i..].starts_with("<![CDATA[") {
                let end = xml[i..].find("]]>").map(|j| i + j).unwrap_or(b.len());
                out.push(Ev::Text(&xml[i + 9..end]));
                i = (end + 3).min(b.len());
                continue;
            }
            let Some(j) = xml[i..].find('>') else { break };
            let inner = &xml[i + 1..i + j];
            i += j + 1;
            if inner.starts_with('?') || inner.starts_with('!') {
                continue;
            }
            if let Some(name) = inner.strip_prefix('/') {
                out.push(Ev::Close(name.trim()));
            } else {
                let self_close = inner.ends_with('/');
                let inner = inner.trim_end_matches('/');
                let (name, attrs) = match inner.find(|c: char| c.is_whitespace()) {
                    Some(k) => (&inner[..k], &inner[k..]),
                    None => (inner, ""),
                };
                out.push(Ev::Open(name, attrs, self_close));
            }
        } else {
            let j = xml[i..].find('<').map(|j| i + j).unwrap_or(b.len());
            out.push(Ev::Text(&xml[i..j]));
            i = j;
        }
    }
    out
}

fn attr(attrs: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=\"");
    let i = attrs.find(&key)? + key.len();
    let j = attrs[i..].find('"')?;
    Some(unescape(&attrs[i..i + j]))
}

// ── Zip reading ───────────────────────────────────────────────────────────────

pub struct Zip<'a> {
    data: &'a [u8],
    entries: Vec<(String, u16, usize, usize)>, // name, method, local header offset, compressed size
}

fn u16le(b: &[u8], o: usize) -> usize {
    b.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize).unwrap_or(0)
}
fn u32le(b: &[u8], o: usize) -> usize {
    b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize).unwrap_or(0)
}

impl<'a> Zip<'a> {
    pub fn open(data: &'a [u8]) -> Option<Zip<'a>> {
        if data.len() < 22 {
            return None;
        }
        let mut eocd = None;
        let start = data.len().saturating_sub(65_557);
        let mut i = data.len() - 22;
        loop {
            if data[i..i + 4] == [0x50, 0x4b, 0x05, 0x06] {
                eocd = Some(i);
                break;
            }
            if i == start {
                break;
            }
            i -= 1;
        }
        let e = eocd?;
        let count = u16le(data, e + 10);
        let mut off = u32le(data, e + 16);
        let mut entries = Vec::new();
        for _ in 0..count {
            if data.get(off..off + 4)? != [0x50, 0x4b, 0x01, 0x02] {
                break;
            }
            let method = u16le(data, off + 10) as u16;
            let csize = u32le(data, off + 20);
            let nlen = u16le(data, off + 28);
            let elen = u16le(data, off + 30);
            let clen = u16le(data, off + 32);
            let lho = u32le(data, off + 42);
            let name = String::from_utf8_lossy(data.get(off + 46..off + 46 + nlen)?).to_string();
            entries.push((name, method, lho, csize));
            off += 46 + nlen + elen + clen;
        }
        Some(Zip { data, entries })
    }

    pub fn names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.0.clone()).collect()
    }

    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let (_, method, lho, csize) = self.entries.iter().find(|e| e.0 == name)?.clone();
        let nlen = u16le(self.data, lho + 26);
        let elen = u16le(self.data, lho + 28);
        let start = lho + 30 + nlen + elen;
        let raw = self.data.get(start..start + csize)?;
        match method {
            0 => Some(raw.to_vec()),
            8 => miniz_oxide::inflate::decompress_to_vec(raw).ok(),
            _ => None,
        }
    }

    pub fn read_string(&self, name: &str) -> Option<String> {
        self.read(name).map(|b| String::from_utf8_lossy(&b).to_string())
    }
}

// ── Readers ───────────────────────────────────────────────────────────────────

pub fn decode_text(data: &[u8]) -> String {
    if data.starts_with(&[0xFF, 0xFE]) || data.starts_with(&[0xFE, 0xFF]) {
        let le = data[0] == 0xFF;
        let units: Vec<u16> = data[2..]
            .chunks_exact(2)
            .map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
            .collect();
        return String::from_utf16_lossy(&units);
    }
    let d = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
    match std::str::from_utf8(d) {
        Ok(s) => s.to_string(),
        // not UTF-8: Windows-1252 style single bytes
        Err(_) => d.iter().map(|&b| b as char).collect(),
    }
}

fn split_pages(text: &str) -> Vec<String> {
    let pages: Vec<String> = text.split('\u{000C}').map(|p| p.replace("\r\n", "\n").replace('\r', "\n")).collect();
    if pages.iter().all(|p| p.trim().is_empty()) { vec![String::new()] } else { pages }
}

pub fn html_to_text(html: &str) -> String {
    let mut s = html.to_string();
    for tag in ["script", "style", "head"] {
        loop {
            let low = s.to_lowercase();
            let Some(a) = low.find(&format!("<{tag}")) else { break };
            let Some(b) = low[a..].find(&format!("</{tag}>")) else {
                s.truncate(a);
                break;
            };
            s.replace_range(a..a + b + tag.len() + 3, "");
        }
    }
    let mut out = String::new();
    for ev in events(&s) {
        match ev {
            Ev::Text(t) => out.push_str(&unescape(t).replace(['\r', '\n'], " ")),
            Ev::Open(n, _, _) | Ev::Close(n) => {
                let n = n.to_lowercase();
                if matches!(n.as_str(), "br" | "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "section" | "article" | "table" | "ul" | "ol" | "blockquote" | "pre") {
                    out.push('\n');
                } else if matches!(n.as_str(), "td" | "th") {
                    out.push('\t');
                }
            }
        }
    }
    tidy(&out)
}

/// Collapses runs of spaces and blank lines.
fn tidy(s: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for l in s.lines() {
        let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if l.is_empty() && lines.last().map(|x| x.is_empty()).unwrap_or(true) {
            continue;
        }
        lines.push(l);
    }
    while lines.last().map(|x| x.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    lines.join("\n")
}

fn rtf_to_text(rtf: &str) -> String {
    let b: Vec<char> = rtf.chars().collect();
    let mut out = String::new();
    let mut depth = 0usize;
    let mut skip_depth: Option<usize> = None;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match c {
            '{' => {
                depth += 1;
                i += 1;
                // destinations that carry no body text
                let rest: String = b[i..(i + 14).min(b.len())].iter().collect();
                if ["\\fonttbl", "\\colortbl", "\\stylesheet", "\\info", "\\pict", "\\*"].iter().any(|d| rest.starts_with(d)) && skip_depth.is_none() {
                    skip_depth = Some(depth);
                }
            }
            '}' => {
                if skip_depth == Some(depth) {
                    skip_depth = None;
                }
                depth = depth.saturating_sub(1);
                i += 1;
            }
            '\\' => {
                i += 1;
                if i >= b.len() {
                    break;
                }
                let n = b[i];
                if n == '\\' || n == '{' || n == '}' {
                    if skip_depth.is_none() {
                        out.push(n);
                    }
                    i += 1;
                } else if n == '\'' {
                    let hex: String = b[i + 1..(i + 3).min(b.len())].iter().collect();
                    if let Ok(v) = u8::from_str_radix(&hex, 16) {
                        if skip_depth.is_none() {
                            out.push(v as char);
                        }
                    }
                    i += 3;
                } else if n.is_ascii_alphabetic() {
                    let mut word = String::new();
                    while i < b.len() && b[i].is_ascii_alphabetic() {
                        word.push(b[i]);
                        i += 1;
                    }
                    let mut num = String::new();
                    if i < b.len() && (b[i] == '-' || b[i].is_ascii_digit()) {
                        num.push(b[i]);
                        i += 1;
                        while i < b.len() && b[i].is_ascii_digit() {
                            num.push(b[i]);
                            i += 1;
                        }
                    }
                    if i < b.len() && b[i] == ' ' {
                        i += 1;
                    }
                    if skip_depth.is_some() {
                        continue;
                    }
                    match word.as_str() {
                        "par" | "line" | "sect" | "page" => out.push('\n'),
                        "tab" => out.push('\t'),
                        "u" => {
                            if let Ok(v) = num.parse::<i32>() {
                                let cp = if v < 0 { (v + 65536) as u32 } else { v as u32 };
                                if let Some(ch) = char::from_u32(cp) {
                                    out.push(ch);
                                }
                                // the fallback character after \uN
                                if i < b.len() && b[i] == '?' {
                                    i += 1;
                                }
                            }
                        }
                        _ => {}
                    }
                } else {
                    i += 1;
                }
            }
            '\r' | '\n' => i += 1,
            _ => {
                if skip_depth.is_none() {
                    out.push(c);
                }
                i += 1;
            }
        }
    }
    tidy(&out)
}

fn docx_text(z: &Zip) -> Result<String, String> {
    let xml = z.read_string("word/document.xml").ok_or("Bu .docx faylı oxuna bilmədi")?;
    let mut paras: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_t = false;
    for ev in events(&xml) {
        match ev {
            Ev::Open("w:p", _, false) => cur.clear(),
            Ev::Open("w:t", _, false) => in_t = true,
            Ev::Open("w:tab", _, _) => cur.push('\t'),
            Ev::Open("w:br", _, _) | Ev::Open("w:cr", _, _) => cur.push('\n'),
            Ev::Close("w:t") => in_t = false,
            Ev::Close("w:p") => paras.push(std::mem::take(&mut cur)),
            Ev::Text(t) if in_t => cur.push_str(&unescape(t)),
            _ => {}
        }
    }
    Ok(paras.join("\n"))
}

fn odf_text(z: &Zip) -> Result<String, String> {
    let xml = z.read_string("content.xml").ok_or("Bu OpenDocument faylı oxuna bilmədi")?;
    let mut paras: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut depth = 0;
    for ev in events(&xml) {
        match ev {
            Ev::Open("text:p", _, sc) | Ev::Open("text:h", _, sc) => {
                if sc {
                    paras.push(String::new());
                } else {
                    depth += 1;
                    cur.clear();
                }
            }
            Ev::Open("text:s", a, _) if depth > 0 => cur.push_str(&" ".repeat(attr(a, "text:c").and_then(|v| v.parse().ok()).unwrap_or(1))),
            Ev::Open("text:tab", _, _) if depth > 0 => cur.push('\t'),
            Ev::Open("text:line-break", _, _) if depth > 0 => cur.push('\n'),
            Ev::Close("text:p") | Ev::Close("text:h") => {
                if depth > 0 {
                    depth -= 1;
                    paras.push(std::mem::take(&mut cur));
                }
            }
            Ev::Text(t) if depth > 0 => cur.push_str(&unescape(t)),
            _ => {}
        }
    }
    Ok(paras.join("\n"))
}

fn epub_pages(z: &Zip) -> Result<Vec<String>, String> {
    let container = z.read_string("META-INF/container.xml").ok_or("Bu .epub faylı oxuna bilmədi")?;
    let mut opf_path = String::new();
    for ev in events(&container) {
        if let Ev::Open("rootfile", a, _) = ev {
            if let Some(p) = attr(a, "full-path") {
                opf_path = p;
            }
        }
    }
    let base = opf_path.rsplit_once('/').map(|(d, _)| format!("{d}/")).unwrap_or_default();
    let opf = z.read_string(&opf_path).unwrap_or_default();
    let mut manifest: BTreeMap<String, String> = BTreeMap::new();
    let mut spine: Vec<String> = Vec::new();
    for ev in events(&opf) {
        match ev {
            Ev::Open("item", a, _) => {
                if let (Some(id), Some(href)) = (attr(a, "id"), attr(a, "href")) {
                    manifest.insert(id, href);
                }
            }
            Ev::Open("itemref", a, _) => {
                if let Some(r) = attr(a, "idref") {
                    spine.push(r);
                }
            }
            _ => {}
        }
    }
    let mut pages = Vec::new();
    for id in spine {
        if let Some(href) = manifest.get(&id) {
            let path = format!("{base}{}", href.split('#').next().unwrap_or(href));
            if let Some(h) = z.read_string(&path) {
                let t = html_to_text(&h);
                if !t.trim().is_empty() {
                    pages.push(t);
                }
            }
        }
    }
    if pages.is_empty() {
        let mut names: Vec<String> = z.names().into_iter().filter(|n| n.ends_with(".xhtml") || n.ends_with(".html")).collect();
        names.sort();
        for n in names {
            if let Some(h) = z.read_string(&n) {
                pages.push(html_to_text(&h));
            }
        }
    }
    if pages.is_empty() { Err("Bu .epub faylında mətn tapılmadı".into()) } else { Ok(pages) }
}

fn col_index(r: &str) -> usize {
    let mut n = 0usize;
    for c in r.chars().take_while(|c| c.is_ascii_alphabetic()) {
        n = n * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1);
    }
    n.saturating_sub(1)
}

fn xlsx_table(z: &Zip) -> Result<Vec<(String, Vec<Vec<String>>)>, String> {
    let mut shared: Vec<String> = Vec::new();
    if let Some(x) = z.read_string("xl/sharedStrings.xml") {
        let mut cur = String::new();
        let mut in_t = false;
        for ev in events(&x) {
            match ev {
                Ev::Open("si", _, _) => cur.clear(),
                Ev::Open("t", _, false) => in_t = true,
                Ev::Close("t") => in_t = false,
                Ev::Close("si") => shared.push(std::mem::take(&mut cur)),
                Ev::Text(t) if in_t => cur.push_str(&unescape(t)),
                _ => {}
            }
        }
    }
    let wb = z.read_string("xl/workbook.xml").ok_or("Bu .xlsx faylı oxuna bilmədi")?;
    let rels = z.read_string("xl/_rels/workbook.xml.rels").unwrap_or_default();
    let mut targets: BTreeMap<String, String> = BTreeMap::new();
    for ev in events(&rels) {
        if let Ev::Open("Relationship", a, _) = ev {
            if let (Some(id), Some(t)) = (attr(a, "Id"), attr(a, "Target")) {
                targets.insert(id, if let Some(abs) = t.strip_prefix('/') { abs.to_string() } else { format!("xl/{t}") });
            }
        }
    }
    let mut sheets = Vec::new();
    for ev in events(&wb) {
        if let Ev::Open("sheet", a, _) = ev {
            let name = attr(a, "name").unwrap_or_else(|| "Cədvəl".into());
            let rid = attr(a, "r:id").unwrap_or_default();
            if let Some(path) = targets.get(&rid) {
                if let Some(xml) = z.read_string(path) {
                    sheets.push((name, parse_sheet(&xml, &shared)));
                }
            }
        }
    }
    if sheets.is_empty() { Err("Bu .xlsx faylında cədvəl tapılmadı".into()) } else { Ok(sheets) }
}

fn parse_sheet(xml: &str, shared: &[String]) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut col = 0usize;
    let mut kind = String::new();
    let mut val = String::new();
    let mut in_v = false;
    let mut in_t = false;
    for ev in events(xml) {
        match ev {
            Ev::Open("row", _, sc) => {
                row = Vec::new();
                if sc {
                    rows.push(Vec::new());
                }
            }
            Ev::Close("row") => rows.push(std::mem::take(&mut row)),
            Ev::Open("c", a, sc) => {
                col = attr(a, "r").map(|r| col_index(&r)).unwrap_or(row.len());
                kind = attr(a, "t").unwrap_or_default();
                val.clear();
                if sc {
                    continue;
                }
            }
            Ev::Open("v", _, false) => in_v = true,
            Ev::Open("t", _, false) => in_t = true,
            Ev::Close("v") => in_v = false,
            Ev::Close("t") => in_t = false,
            Ev::Close("c") => {
                let text = if kind == "s" { val.trim().parse::<usize>().ok().and_then(|i| shared.get(i).cloned()).unwrap_or_default() } else { val.clone() };
                if row.len() <= col {
                    row.resize(col + 1, String::new());
                }
                row[col] = text;
            }
            Ev::Text(t) if in_v || in_t => val.push_str(&unescape(t)),
            _ => {}
        }
    }
    while rows.last().map(|r| r.iter().all(|c| c.is_empty())).unwrap_or(false) {
        rows.pop();
    }
    rows
}

fn ods_table(z: &Zip) -> Result<Vec<(String, Vec<Vec<String>>)>, String> {
    let xml = z.read_string("content.xml").ok_or("Bu .ods faylı oxuna bilmədi")?;
    let mut sheets: Vec<(String, Vec<Vec<String>>)> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut rep = 1usize;
    let mut in_cell = false;
    let mut in_p = false;
    let mut p_count = 0;
    for ev in events(&xml) {
        match ev {
            Ev::Open("table:table", a, _) => sheets.push((attr(a, "table:name").unwrap_or_else(|| "Cədvəl".into()), Vec::new())),
            Ev::Open("table:table-row", _, _) => row = Vec::new(),
            Ev::Open("table:table-cell", a, sc) | Ev::Open("table:covered-table-cell", a, sc) => {
                rep = attr(a, "table:number-columns-repeated").and_then(|v| v.parse().ok()).unwrap_or(1).min(40);
                cell.clear();
                p_count = 0;
                in_cell = !sc;
                if sc {
                    for _ in 0..rep {
                        row.push(String::new());
                    }
                }
            }
            Ev::Open("text:p", _, false) if in_cell => {
                if p_count > 0 {
                    cell.push('\n');
                }
                p_count += 1;
                in_p = true;
            }
            Ev::Close("text:p") => in_p = false,
            Ev::Text(t) if in_cell && in_p => cell.push_str(&unescape(t)),
            Ev::Close("table:table-cell") | Ev::Close("table:covered-table-cell") => {
                in_cell = false;
                for _ in 0..rep {
                    row.push(cell.clone());
                }
            }
            Ev::Close("table:table-row") => {
                while row.last().map(|c| c.is_empty()).unwrap_or(false) {
                    row.pop();
                }
                if let Some(s) = sheets.last_mut() {
                    if !row.is_empty() {
                        s.1.push(std::mem::take(&mut row));
                    }
                }
            }
            _ => {}
        }
    }
    if sheets.is_empty() { Err("Bu .ods faylında cədvəl tapılmadı".into()) } else { Ok(sheets) }
}

fn slide_no(name: &str) -> Option<usize> {
    name.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?.parse().ok()
}

fn pptx_slides(z: &Zip) -> Result<Vec<(String, Vec<String>)>, String> {
    let mut names: Vec<(usize, String)> = z.names().into_iter().filter_map(|n| slide_no(&n).map(|k| (k, n))).collect();
    names.sort();
    let mut slides = Vec::new();
    for (k, n) in names {
        let xml = z.read_string(&n).unwrap_or_default();
        let mut paras: Vec<String> = Vec::new();
        let mut cur = String::new();
        let mut in_t = false;
        for ev in events(&xml) {
            match ev {
                Ev::Open("a:p", _, false) => cur.clear(),
                Ev::Open("a:t", _, false) => in_t = true,
                Ev::Close("a:t") => in_t = false,
                Ev::Close("a:p") => {
                    if !cur.trim().is_empty() {
                        paras.push(std::mem::take(&mut cur));
                    }
                }
                Ev::Text(t) if in_t => cur.push_str(&unescape(t)),
                _ => {}
            }
        }
        let title = if paras.is_empty() { format!("Slayd {k}") } else { paras.remove(0) };
        slides.push((title, paras));
    }
    if slides.is_empty() { Err("Bu təqdimatda mətn tapılmadı".into()) } else { Ok(slides) }
}

fn odp_slides(z: &Zip) -> Result<Vec<(String, Vec<String>)>, String> {
    let xml = z.read_string("content.xml").ok_or("Bu .odp faylı oxuna bilmədi")?;
    let mut slides: Vec<Vec<String>> = Vec::new();
    let mut cur = String::new();
    let mut in_p = false;
    for ev in events(&xml) {
        match ev {
            Ev::Open("draw:page", _, _) => slides.push(Vec::new()),
            Ev::Open("text:p", _, false) => {
                in_p = true;
                cur.clear();
            }
            Ev::Close("text:p") => {
                in_p = false;
                if !cur.trim().is_empty() {
                    if let Some(s) = slides.last_mut() {
                        s.push(std::mem::take(&mut cur));
                    }
                }
            }
            Ev::Text(t) if in_p => cur.push_str(&unescape(t)),
            _ => {}
        }
    }
    let out: Vec<(String, Vec<String>)> = slides
        .into_iter()
        .enumerate()
        .map(|(i, mut l)| {
            let t = if l.is_empty() { format!("Slayd {}", i + 1) } else { l.remove(0) };
            (t, l)
        })
        .collect();
    if out.is_empty() { Err("Bu təqdimatda mətn tapılmadı".into()) } else { Ok(out) }
}

pub fn read_doc(ext: &str, data: &[u8]) -> Result<Doc, String> {
    let open = || Zip::open(data).ok_or_else(|| "Fayl zədələnib və ya bu formatda deyil".to_string());
    Ok(match ext {
        "txt" => Doc::Text(split_pages(&decode_text(data))),
        "csv" => Doc::Table(vec![("Cədvəl".into(), csv_rows(&decode_text(data)))]),
        "html" | "htm" => Doc::Text(vec![html_to_text(&decode_text(data))]),
        "rtf" => Doc::Text(vec![rtf_to_text(&decode_text(data))]),
        "docx" => Doc::Text(vec![docx_text(&open()?)?]),
        "odt" => Doc::Text(vec![odf_text(&open()?)?]),
        "epub" => Doc::Text(epub_pages(&open()?)?),
        "pdf" => Doc::Text(pdf_pages(data)?),
        "xlsx" => Doc::Table(xlsx_table(&open()?)?),
        "ods" => Doc::Table(ods_table(&open()?)?),
        "pptx" | "ppsx" => Doc::Slides(pptx_slides(&open()?)?),
        "odp" => Doc::Slides(odp_slides(&open()?)?),
        _ => return Err("Bu formatı DeX özü oxuya bilmir".into()),
    })
}

pub fn pdf_pages(data: &[u8]) -> Result<Vec<String>, String> {
    let owned = data.to_vec();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pdf_extract::extract_text_from_mem_by_pages(&owned)));
    match result {
        Ok(Ok(pages)) => {
            if pages.iter().all(|p| p.trim().is_empty()) {
                Err("Bu PDF-də mətn yoxdur (skan və ya yalnız şəkillər)".into())
            } else {
                Ok(pages)
            }
        }
        Ok(Err(e)) => Err(format!("PDF oxuna bilmədi: {e}")),
        Err(_) => Err("PDF oxuna bilmədi".into()),
    }
}

/// Splits a line into cells where there are two or more spaces (or a tab).
pub fn split_cells(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut spaces = 0;
    for ch in line.chars() {
        if ch == '\t' {
            cells.push(cur.trim().to_string());
            cur.clear();
            spaces = 0;
        } else if ch == ' ' {
            spaces += 1;
            cur.push(ch);
        } else {
            if spaces >= 2 && !cur.trim().is_empty() {
                cells.push(cur.trim().to_string());
                cur.clear();
            }
            spaces = 0;
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        cells.push(cur.trim().to_string());
    }
    cells
}

pub fn text_rows(text: &str) -> Vec<Vec<String>> {
    text.lines().map(|l| l.trim_end()).filter(|l| !l.trim().is_empty()).map(split_cells).collect()
}

pub fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or("");
    let delim = if first.matches(';').count() > first.matches(',').count() {
        ';'
    } else if first.contains('\t') {
        '\t'
    } else {
        ','
    };
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            quoted = true;
        } else if c == delim {
            row.push(std::mem::take(&mut cur));
        } else if c == '\n' {
            row.push(std::mem::take(&mut cur));
            rows.push(std::mem::take(&mut row));
        } else if c != '\r' {
            cur.push(c);
        }
    }
    if !cur.is_empty() || !row.is_empty() {
        row.push(cur);
        rows.push(row);
    }
    rows
}

pub fn rows_to_csv(rows: &[Vec<String>]) -> String {
    let mut out = String::from("\u{feff}");
    for r in rows {
        let line: Vec<String> = r
            .iter()
            .map(|c| if c.contains([',', '"', '\n', ';']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() })
            .collect();
        out.push_str(&line.join(","));
        out.push_str("\r\n");
    }
    out
}

// ── Views of a Doc ────────────────────────────────────────────────────────────

impl Doc {
    pub fn pages(&self) -> Vec<String> {
        match self {
            Doc::Text(p) => p.clone(),
            Doc::Table(sheets) => sheets
                .iter()
                .map(|(name, rows)| {
                    let mut s = format!("{name}\n");
                    for r in rows {
                        s.push_str(&r.join("\t"));
                        s.push('\n');
                    }
                    s
                })
                .collect(),
            Doc::Slides(sl) => sl
                .iter()
                .map(|(t, lines)| {
                    let mut s = format!("{t}\n");
                    for l in lines {
                        s.push_str(l);
                        s.push('\n');
                    }
                    s
                })
                .collect(),
        }
    }

    pub fn sheets(&self) -> Vec<(String, Vec<Vec<String>>)> {
        match self {
            Doc::Table(s) => s.clone(),
            Doc::Text(pages) => pages
                .iter()
                .enumerate()
                .filter(|(_, p)| !p.trim().is_empty())
                .take(120)
                .map(|(i, p)| (if pages.len() > 1 { format!("Səhifə {}", i + 1) } else { "Mətn".to_string() }, text_rows(p)))
                .collect(),
            Doc::Slides(sl) => sl
                .iter()
                .enumerate()
                .take(120)
                .map(|(i, (t, lines))| {
                    let mut rows = vec![vec![t.clone()]];
                    rows.extend(lines.iter().map(|l| split_cells(l)));
                    (format!("Slayd {}", i + 1), rows)
                })
                .collect(),
        }
    }

    pub fn slides(&self) -> Vec<(String, Vec<String>)> {
        match self {
            Doc::Slides(s) => s.clone(),
            other => {
                let mut out = Vec::new();
                for (i, p) in other.pages().iter().enumerate() {
                    let lines: Vec<String> = p.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect();
                    if lines.is_empty() {
                        continue;
                    }
                    for (k, chunk) in lines.chunks(14).enumerate() {
                        let title = if k == 0 { format!("Səhifə {}", i + 1) } else { format!("Səhifə {} ({})", i + 1, k + 1) };
                        out.push((title, chunk.to_vec()));
                    }
                }
                if out.is_empty() {
                    out.push(("Boş".into(), vec![]));
                }
                out
            }
        }
    }
}

// ── Stored-zip writer ─────────────────────────────────────────────────────────

pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        table[i as usize] = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

#[derive(Default)]
pub struct ZipOut {
    buf: Vec<u8>,
    central: Vec<u8>,
    count: u16,
}

impl ZipOut {
    pub fn add(&mut self, name: &str, data: &[u8]) {
        let crc = crc32(data);
        let offset = self.buf.len() as u32;
        let n = name.as_bytes();
        let size = data.len() as u32;
        self.buf.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        self.buf.extend_from_slice(&20u16.to_le_bytes());
        self.buf.extend_from_slice(&0x0800u16.to_le_bytes());
        self.buf.extend_from_slice(&0u16.to_le_bytes());
        self.buf.extend_from_slice(&0u16.to_le_bytes());
        self.buf.extend_from_slice(&0x0021u16.to_le_bytes());
        self.buf.extend_from_slice(&crc.to_le_bytes());
        self.buf.extend_from_slice(&size.to_le_bytes());
        self.buf.extend_from_slice(&size.to_le_bytes());
        self.buf.extend_from_slice(&(n.len() as u16).to_le_bytes());
        self.buf.extend_from_slice(&0u16.to_le_bytes());
        self.buf.extend_from_slice(n);
        self.buf.extend_from_slice(data);
        self.central.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        self.central.extend_from_slice(&20u16.to_le_bytes());
        self.central.extend_from_slice(&20u16.to_le_bytes());
        self.central.extend_from_slice(&0x0800u16.to_le_bytes());
        self.central.extend_from_slice(&0u16.to_le_bytes());
        self.central.extend_from_slice(&0u16.to_le_bytes());
        self.central.extend_from_slice(&0x0021u16.to_le_bytes());
        self.central.extend_from_slice(&crc.to_le_bytes());
        self.central.extend_from_slice(&size.to_le_bytes());
        self.central.extend_from_slice(&size.to_le_bytes());
        self.central.extend_from_slice(&(n.len() as u16).to_le_bytes());
        self.central.extend_from_slice(&[0; 12]);
        self.central.extend_from_slice(&offset.to_le_bytes());
        self.central.extend_from_slice(n);
        self.count += 1;
    }

    pub fn finish(mut self) -> Vec<u8> {
        let start = self.buf.len() as u32;
        let size = self.central.len() as u32;
        self.buf.extend_from_slice(&self.central);
        self.buf.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0]);
        self.buf.extend_from_slice(&self.count.to_le_bytes());
        self.buf.extend_from_slice(&self.count.to_le_bytes());
        self.buf.extend_from_slice(&size.to_le_bytes());
        self.buf.extend_from_slice(&start.to_le_bytes());
        self.buf.extend_from_slice(&0u16.to_le_bytes());
        self.buf
    }
}

pub const XML_HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

// ── Writers: text family ──────────────────────────────────────────────────────

fn paragraphs(doc: &Doc) -> Vec<String> {
    let mut out = Vec::new();
    for (i, p) in doc.pages().iter().enumerate() {
        if i > 0 {
            out.push(String::new());
        }
        out.extend(p.lines().map(|l| l.to_string()));
    }
    out
}

pub fn write_txt(doc: &Doc) -> Vec<u8> {
    let mut s = String::from("\u{feff}");
    s.push_str(&doc.pages().join("\n\u{000C}\n").replace('\n', "\r\n"));
    s.into_bytes()
}

pub fn write_html(doc: &Doc) -> Vec<u8> {
    let mut s = String::from("<!DOCTYPE html>\n<html lang=\"az\"><head><meta charset=\"utf-8\"><title>DeX</title><style>body{font-family:Segoe UI,Arial,sans-serif;max-width:820px;margin:32px auto;line-height:1.55}table{border-collapse:collapse}td,th{border:1px solid #bbb;padding:4px 8px}</style></head><body>\n");
    match doc {
        Doc::Table(sheets) => {
            for (name, rows) in sheets {
                s.push_str(&format!("<h2>{}</h2>\n<table>\n", escape(name)));
                for r in rows {
                    s.push_str("<tr>");
                    for c in r {
                        s.push_str(&format!("<td>{}</td>", escape(c)));
                    }
                    s.push_str("</tr>\n");
                }
                s.push_str("</table>\n");
            }
        }
        other => {
            for l in paragraphs(other) {
                if l.is_empty() {
                    s.push_str("<hr>\n");
                } else {
                    s.push_str(&format!("<p>{}</p>\n", escape(&l)));
                }
            }
        }
    }
    s.push_str("</body></html>\n");
    s.into_bytes()
}

pub fn write_rtf(doc: &Doc) -> Vec<u8> {
    let mut s = String::from("{\\rtf1\\ansi\\ansicpg1252\\deff0{\\fonttbl{\\f0\\fswiss Calibri;}}\\f0\\fs22\n");
    for l in paragraphs(doc) {
        for c in l.chars() {
            match c {
                '\\' => s.push_str("\\\\"),
                '{' => s.push_str("\\{"),
                '}' => s.push_str("\\}"),
                '\t' => s.push_str("\\tab "),
                c if (c as u32) < 128 => s.push(c),
                c => {
                    let mut buf = [0u16; 2];
                    for u in c.encode_utf16(&mut buf) {
                        s.push_str(&format!("\\u{}?", *u as i16));
                    }
                }
            }
        }
        s.push_str("\\par\n");
    }
    s.push('}');
    s.into_bytes()
}

pub fn write_docx(doc: &Doc) -> Vec<u8> {
    let mut z = ZipOut::default();
    z.add("[Content_Types].xml", format!("{XML_HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/></Types>").as_bytes());
    z.add("_rels/.rels", format!("{XML_HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>").as_bytes());
    let mut body = String::new();
    for l in paragraphs(doc) {
        if l.is_empty() {
            body.push_str("<w:p/>");
            continue;
        }
        body.push_str("<w:p><w:r><w:t xml:space=\"preserve\">");
        let parts: Vec<&str> = l.split('\t').collect();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                body.push_str("</w:t><w:tab/><w:t xml:space=\"preserve\">");
            }
            body.push_str(&escape(part));
        }
        body.push_str("</w:t></w:r></w:p>");
    }
    z.add("word/document.xml", format!("{XML_HEAD}<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>").as_bytes());
    z.finish()
}

const ODF_NS: &str = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:draw=\"urn:oasis:names:tc:opendocument:xmlns:drawing:1.0\" xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" office:version=\"1.2\"";

fn odf_package(mime: &str, content: &str) -> Vec<u8> {
    let mut z = ZipOut::default();
    z.add("mimetype", mime.as_bytes()); // must be first and stored
    z.add("META-INF/manifest.xml", format!("{XML_HEAD}<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.2\"><manifest:file-entry manifest:full-path=\"/\" manifest:media-type=\"{mime}\"/><manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/></manifest:manifest>").as_bytes());
    z.add("content.xml", content.as_bytes());
    z.finish()
}

fn odf_text_runs(s: &str) -> String {
    escape(s).replace('\t', "<text:tab/>")
}

pub fn write_odt(doc: &Doc) -> Vec<u8> {
    let mut body = String::new();
    for l in paragraphs(doc) {
        body.push_str(&format!("<text:p>{}</text:p>", odf_text_runs(&l)));
    }
    let content = format!("{XML_HEAD}<office:document-content {ODF_NS}><office:body><office:text>{body}</office:text></office:body></office:document-content>");
    odf_package("application/vnd.oasis.opendocument.text", &content)
}

pub fn write_ods(doc: &Doc) -> Vec<u8> {
    let mut body = String::new();
    for (name, rows) in doc.sheets() {
        body.push_str(&format!("<table:table table:name=\"{}\">", escape(&name.chars().take(31).collect::<String>())));
        for r in rows {
            body.push_str("<table:table-row>");
            for c in r {
                if let Some(n) = plain_number(&c) {
                    body.push_str(&format!("<table:table-cell office:value-type=\"float\" office:value=\"{n}\"><text:p>{}</text:p></table:table-cell>", escape(&c)));
                } else {
                    body.push_str(&format!("<table:table-cell office:value-type=\"string\"><text:p>{}</text:p></table:table-cell>", escape(&c)));
                }
            }
            body.push_str("</table:table-row>");
        }
        body.push_str("</table:table>");
    }
    let content = format!("{XML_HEAD}<office:document-content {ODF_NS}><office:body><office:spreadsheet>{body}</office:spreadsheet></office:body></office:document-content>");
    odf_package("application/vnd.oasis.opendocument.spreadsheet", &content)
}

pub fn write_odp(doc: &Doc) -> Vec<u8> {
    let mut body = String::new();
    for (i, (title, lines)) in doc.slides().iter().enumerate() {
        body.push_str(&format!("<draw:page draw:name=\"Slayd {}\">", i + 1));
        body.push_str(&format!("<draw:frame svg:x=\"1cm\" svg:y=\"1cm\" svg:width=\"25cm\" svg:height=\"2cm\"><draw:text-box><text:p>{}</text:p></draw:text-box></draw:frame>", escape(title)));
        body.push_str("<draw:frame svg:x=\"1cm\" svg:y=\"3.5cm\" svg:width=\"25cm\" svg:height=\"12cm\"><draw:text-box>");
        for l in lines {
            body.push_str(&format!("<text:p>{}</text:p>", escape(l)));
        }
        body.push_str("</draw:text-box></draw:frame></draw:page>");
    }
    let content = format!("{XML_HEAD}<office:document-content {ODF_NS}><office:body><office:presentation>{body}</office:presentation></office:body></office:document-content>");
    odf_package("application/vnd.oasis.opendocument.presentation", &content)
}

pub fn write_epub(doc: &Doc) -> Vec<u8> {
    let pages = doc.pages();
    let mut z = ZipOut::default();
    z.add("mimetype", b"application/epub+zip");
    z.add("META-INF/container.xml", format!("{XML_HEAD}<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>").as_bytes());
    let mut manifest = String::new();
    let mut spine = String::new();
    let mut nav = String::new();
    for (i, p) in pages.iter().enumerate() {
        let id = format!("p{}", i + 1);
        manifest.push_str(&format!("<item id=\"{id}\" href=\"{id}.xhtml\" media-type=\"application/xhtml+xml\"/>"));
        spine.push_str(&format!("<itemref idref=\"{id}\"/>"));
        nav.push_str(&format!("<li><a href=\"{id}.xhtml\">Səhifə {}</a></li>", i + 1));
        let mut xhtml = format!("{XML_HEAD}<html xmlns=\"http://www.w3.org/1999/xhtml\" xml:lang=\"az\"><head><title>Səhifə {}</title></head><body>", i + 1);
        for l in p.lines() {
            if l.trim().is_empty() {
                continue;
            }
            xhtml.push_str(&format!("<p>{}</p>", escape(l)));
        }
        xhtml.push_str("</body></html>");
        z.add(&format!("OEBPS/{id}.xhtml"), xhtml.as_bytes());
    }
    z.add("OEBPS/nav.xhtml", format!("{XML_HEAD}<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\"><head><title>Mündəricat</title></head><body><nav epub:type=\"toc\"><ol>{nav}</ol></nav></body></html>").as_bytes());
    z.add("OEBPS/content.opf", format!("{XML_HEAD}<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:identifier id=\"uid\">dex-{}</dc:identifier><dc:title>DeX</dc:title><dc:language>az</dc:language><meta property=\"dcterms:modified\">2026-01-01T00:00:00Z</meta></metadata><manifest><item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>{manifest}</manifest><spine>{spine}</spine></package>", crc32(pages.join("").as_bytes())).as_bytes());
    z.finish()
}

// ── Writers: tables and slides ────────────────────────────────────────────────

pub fn plain_number(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() || t.len() > 15 {
        return None;
    }
    let t2 = t.replace(',', ".");
    let body = t2.strip_prefix('-').unwrap_or(&t2);
    if body.is_empty() || body.matches('.').count() > 1 {
        return None;
    }
    if !body.chars().all(|c| c.is_ascii_digit() || c == '.') || body.starts_with('.') || body.ends_with('.') {
        return None;
    }
    let int_part = body.split('.').next().unwrap_or("");
    if int_part.len() > 1 && int_part.starts_with('0') {
        return None;
    }
    Some(t2)
}

fn col_name(mut i: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push((b'A' + (i % 26) as u8) as char);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s.iter().rev().collect()
}

fn sheet_title(raw: &str, used: &[String]) -> String {
    let mut t: String = raw.chars().map(|c| if matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\') { ' ' } else { c }).collect();
    t = t.trim().chars().take(31).collect();
    if t.is_empty() {
        t = "Cədvəl".into();
    }
    let base = t.clone();
    let mut n = 2;
    while used.iter().any(|u| u.eq_ignore_ascii_case(&t)) {
        let suffix = format!(" {n}");
        t = format!("{}{}", base.chars().take(31 - suffix.chars().count()).collect::<String>(), suffix);
        n += 1;
    }
    t
}

pub fn write_xlsx(doc: &Doc) -> Vec<u8> {
    let mut sheets = doc.sheets();
    if sheets.is_empty() {
        sheets.push(("Cədvəl".to_string(), Vec::new()));
    }
    let mut z = ZipOut::default();
    let mut ct = String::from(XML_HEAD);
    ct.push_str("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>");
    for i in 0..sheets.len() {
        ct.push_str(&format!("<Override PartName=\"/xl/worksheets/sheet{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>", i + 1));
    }
    ct.push_str("</Types>");
    z.add("[Content_Types].xml", ct.as_bytes());
    z.add("_rels/.rels", format!("{XML_HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>").as_bytes());
    let mut wb = format!("{XML_HEAD}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>");
    let mut rels = format!("{XML_HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
    let mut used: Vec<String> = Vec::new();
    for (i, (title, rows)) in sheets.iter().enumerate() {
        let t = sheet_title(title, &used);
        used.push(t.clone());
        wb.push_str(&format!("<sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>", escape(&t), i + 1, i + 1));
        rels.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{}.xml\"/>", i + 1, i + 1));
        let mut sx = format!("{XML_HEAD}<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>");
        for (ri, row) in rows.iter().enumerate().take(1_000_000) {
            sx.push_str(&format!("<row r=\"{}\">", ri + 1));
            for (ci, cell) in row.iter().enumerate().take(16_000) {
                if cell.is_empty() {
                    continue;
                }
                let r = format!("{}{}", col_name(ci), ri + 1);
                if let Some(n) = plain_number(cell) {
                    sx.push_str(&format!("<c r=\"{r}\"><v>{n}</v></c>"));
                } else {
                    sx.push_str(&format!("<c r=\"{r}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", escape(cell)));
                }
            }
            sx.push_str("</row>");
        }
        sx.push_str("</sheetData></worksheet>");
        z.add(&format!("xl/worksheets/sheet{}.xml", i + 1), sx.as_bytes());
    }
    wb.push_str("</sheets></workbook>");
    rels.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>", sheets.len() + 1));
    z.add("xl/workbook.xml", wb.as_bytes());
    z.add("xl/_rels/workbook.xml.rels", rels.as_bytes());
    z.add("xl/styles.xml", format!("{XML_HEAD}<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"1\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/></cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>").as_bytes());
    z.finish()
}

pub fn write_csv(doc: &Doc) -> Vec<u8> {
    let rows: Vec<Vec<String>> = doc.sheets().into_iter().flat_map(|(_, r)| r).collect();
    rows_to_csv(&rows).into_bytes()
}

const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";

fn theme_xml() -> String {
    let fill = "<a:fillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:fillStyleLst>";
    let ln = "<a:lnStyleLst><a:ln w=\"6350\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln><a:ln w=\"12700\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln><a:ln w=\"19050\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln></a:lnStyleLst>";
    let eff = "<a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>";
    let bg = "<a:bgFillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:bgFillStyleLst>";
    format!("{XML_HEAD}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"DeX\"><a:themeElements><a:clrScheme name=\"DeX\"><a:dk1><a:srgbClr val=\"000000\"/></a:dk1><a:lt1><a:srgbClr val=\"FFFFFF\"/></a:lt1><a:dk2><a:srgbClr val=\"1F2A44\"/></a:dk2><a:lt2><a:srgbClr val=\"EEF2FF\"/></a:lt2><a:accent1><a:srgbClr val=\"2F6BFF\"/></a:accent1><a:accent2><a:srgbClr val=\"7C5CFF\"/></a:accent2><a:accent3><a:srgbClr val=\"22C55E\"/></a:accent3><a:accent4><a:srgbClr val=\"F5A524\"/></a:accent4><a:accent5><a:srgbClr val=\"F4505E\"/></a:accent5><a:accent6><a:srgbClr val=\"EC4899\"/></a:accent6><a:hlink><a:srgbClr val=\"2F6BFF\"/></a:hlink><a:folHlink><a:srgbClr val=\"7C5CFF\"/></a:folHlink></a:clrScheme><a:fontScheme name=\"DeX\"><a:majorFont><a:latin typeface=\"Calibri\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:majorFont><a:minorFont><a:latin typeface=\"Calibri\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:minorFont></a:fontScheme><a:fmtScheme name=\"DeX\">{fill}{ln}{eff}{bg}</a:fmtScheme></a:themeElements></a:theme>")
}

fn textbox(id: u32, name: &str, x: i64, y: i64, cx: i64, cy: i64, size: u32, bold: bool, lines: &[String]) -> String {
    let mut paras = String::new();
    for l in lines {
        paras.push_str(&format!("<a:p><a:r><a:rPr lang=\"az-Latn-AZ\" sz=\"{size}\"{} dirty=\"0\"/><a:t>{}</a:t></a:r></a:p>", if bold { " b=\"1\"" } else { "" }, escape(l)));
    }
    if paras.is_empty() {
        paras.push_str("<a:p><a:endParaRPr lang=\"az-Latn-AZ\"/></a:p>");
    }
    format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"square\" rtlCol=\"0\"><a:normAutofit/></a:bodyPr><a:lstStyle/>{paras}</p:txBody></p:sp>")
}

/// `show` = true writes a PowerPoint Show (.ppsx), false a presentation (.pptx).
pub fn write_pptx(doc: &Doc, show: bool) -> Vec<u8> {
    let slides = doc.slides();
    let n = slides.len();
    let main_ct = if show { "application/vnd.openxmlformats-officedocument.presentationml.slideshow.main+xml" } else { "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml" };
    let mut z = ZipOut::default();
    let mut ct = format!("{XML_HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/ppt/presentation.xml\" ContentType=\"{main_ct}\"/><Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/><Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>");
    for i in 1..=n {
        ct.push_str(&format!("<Override PartName=\"/ppt/slides/slide{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>"));
    }
    ct.push_str("</Types>");
    z.add("[Content_Types].xml", ct.as_bytes());
    z.add("_rels/.rels", format!("{XML_HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"ppt/presentation.xml\"/></Relationships>").as_bytes());
    let mut pres = format!("{XML_HEAD}<p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>");
    let mut prels = format!("{XML_HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/>");
    for i in 1..=n {
        pres.push_str(&format!("<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 255 + i, 1 + i));
        prels.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{}.xml\"/>", 1 + i, i));
    }
    pres.push_str("</p:sldIdLst><p:sldSz cx=\"12192000\" cy=\"6858000\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>");
    prels.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme\" Target=\"theme/theme1.xml\"/></Relationships>", n + 2));
    z.add("ppt/presentation.xml", pres.as_bytes());
    z.add("ppt/_rels/presentation.xml.rels", prels.as_bytes());
    let grp = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>";
    let lvl = |t: &str, sz: u32| format!("<p:{t}><a:lvl1pPr algn=\"l\" defTabSz=\"914400\" rtl=\"0\" eaLnBrk=\"1\" latinLnBrk=\"0\" hangingPunct=\"1\"><a:defRPr sz=\"{sz}\" kern=\"1200\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/><a:ea typeface=\"+mn-ea\"/><a:cs typeface=\"+mn-cs\"/></a:defRPr></a:lvl1pPr></p:{t}>");
    let master = format!("{XML_HEAD}<p:sldMaster {NS}><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree>{grp}</p:spTree></p:cSld><p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/><p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst><p:txStyles>{}{}{}</p:txStyles></p:sldMaster>", lvl("titleStyle", 4400), lvl("bodyStyle", 2000), lvl("otherStyle", 1800));
    z.add("ppt/slideMasters/slideMaster1.xml", master.as_bytes());
    z.add("ppt/slideMasters/_rels/slideMaster1.xml.rels", format!("{XML_HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme\" Target=\"../theme/theme1.xml\"/></Relationships>").as_bytes());
    z.add("ppt/slideLayouts/slideLayout1.xml", format!("{XML_HEAD}<p:sldLayout {NS} type=\"blank\" preserve=\"1\"><p:cSld name=\"Boş\"><p:spTree>{grp}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>").as_bytes());
    z.add("ppt/slideLayouts/_rels/slideLayout1.xml.rels", format!("{XML_HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster\" Target=\"../slideMasters/slideMaster1.xml\"/></Relationships>").as_bytes());
    z.add("ppt/theme/theme1.xml", theme_xml().as_bytes());
    for (i, (title, lines)) in slides.iter().enumerate() {
        let body = textbox(2, "Başlıq", 609_600, 304_800, 10_972_800, 838_200, 3200, true, &[title.clone()]) + &textbox(3, "Mətn", 609_600, 1_295_400, 10_972_800, 4_953_000, 1800, false, lines);
        let xml = format!("{XML_HEAD}<p:sld {NS}><p:cSld><p:spTree>{grp}{body}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>");
        z.add(&format!("ppt/slides/slide{}.xml", i + 1), xml.as_bytes());
        z.add(&format!("ppt/slides/_rels/slide{}.xml.rels", i + 1), format!("{XML_HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/></Relationships>").as_bytes());
    }
    z.finish()
}

// ── PDF writer (Unicode text with an embedded font) ───────────────────────────

const FONT: &[u8] = include_bytes!("../assets/DejaVuSans.ttf");

fn zlib(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

struct PdfOut {
    buf: Vec<u8>,
    offs: Vec<usize>,
}

impl PdfOut {
    fn new() -> PdfOut {
        PdfOut { buf: b"%PDF-1.5\n%\xE2\xE3\xCF\xD3\n".to_vec(), offs: Vec::new() }
    }
    fn obj(&mut self, body: &[u8]) {
        self.offs.push(self.buf.len());
        self.buf.extend_from_slice(format!("{} 0 obj\n", self.offs.len()).as_bytes());
        self.buf.extend_from_slice(body);
        self.buf.extend_from_slice(b"\nendobj\n");
    }
    fn stream(&mut self, dict: &str, data: &[u8]) {
        let mut b = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
        b.extend_from_slice(data);
        b.extend_from_slice(b"\nendstream");
        self.obj(&b);
    }
    fn finish(mut self) -> Vec<u8> {
        let xref = self.buf.len();
        let n = self.offs.len() + 1;
        let mut x = format!("xref\n0 {n}\n0000000000 65535 f \n");
        for o in &self.offs {
            x.push_str(&format!("{o:010} 00000 n \n"));
        }
        x.push_str(&format!("trailer\n<< /Size {n} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"));
        self.buf.extend_from_slice(x.as_bytes());
        self.buf
    }
}

pub fn write_pdf(doc: &Doc) -> Result<Vec<u8>, String> {
    let face = ttf_parser::Face::parse(FONT, 0).map_err(|_| "Şrift oxuna bilmədi".to_string())?;
    let upem = face.units_per_em() as f32;
    let size = 11.0f32;
    let (pw, ph, margin, lead) = (595.0f32, 842.0f32, 56.0f32, 15.5f32);
    let maxw = pw - 2.0 * margin;
    let lines_per_page = ((ph - 2.0 * margin) / lead) as usize;
    let mut used: BTreeMap<u16, char> = BTreeMap::new();
    let gid_of = |c: char, used: &mut BTreeMap<u16, char>| -> (u16, f32) {
        let g = face.glyph_index(c).map(|g| g.0).unwrap_or(0);
        used.entry(g).or_insert(c);
        let adv = face.glyph_hor_advance(ttf_parser::GlyphId(g)).unwrap_or((upem * 0.6) as u16) as f32 / upem * size;
        (g, adv)
    };

    // pages of lines of glyph ids
    let mut pages: Vec<Vec<Vec<u16>>> = Vec::new();
    for text in doc.pages() {
        let mut page: Vec<Vec<u16>> = Vec::new();
        for para in text.replace('\t', "    ").lines() {
            let mut line: Vec<u16> = Vec::new();
            let mut w = 0.0f32;
            let mut word: Vec<(u16, f32)> = Vec::new();
            let mut word_w = 0.0f32;
            let flush = |line: &mut Vec<u16>, w: &mut f32, word: &mut Vec<(u16, f32)>, word_w: &mut f32, page: &mut Vec<Vec<u16>>| {
                if word.is_empty() {
                    return;
                }
                if *w + *word_w > maxw && !line.is_empty() {
                    page.push(std::mem::take(line));
                    *w = 0.0;
                }
                for (g, a) in word.drain(..) {
                    // a single very long word is broken where it no longer fits
                    if *w + a > maxw {
                        page.push(std::mem::take(line));
                        *w = 0.0;
                    }
                    line.push(g);
                    *w += a;
                }
                *word_w = 0.0;
            };
            for c in para.chars() {
                if c.is_control() {
                    continue;
                }
                let (g, a) = gid_of(c, &mut used);
                if c == ' ' {
                    flush(&mut line, &mut w, &mut word, &mut word_w, &mut page);
                    if w + a <= maxw {
                        line.push(g);
                        w += a;
                    }
                } else {
                    word.push((g, a));
                    word_w += a;
                }
            }
            flush(&mut line, &mut w, &mut word, &mut word_w, &mut page);
            page.push(line);
        }
        if page.is_empty() {
            page.push(Vec::new());
        }
        for chunk in page.chunks(lines_per_page) {
            pages.push(chunk.to_vec());
        }
    }
    if pages.is_empty() {
        pages.push(vec![Vec::new()]);
    }

    let mut out = PdfOut::new();
    let np = pages.len();
    out.obj(b"<< /Type /Catalog /Pages 2 0 R >>");
    let kids: Vec<String> = (0..np).map(|i| format!("{} 0 R", 8 + 2 * i)).collect();
    out.obj(format!("<< /Type /Pages /Kids [{}] /Count {np} >>", kids.join(" ")).into_bytes().as_slice());
    out.obj(b"<< /Type /Font /Subtype /Type0 /BaseFont /DejaVuSans /Encoding /Identity-H /DescendantFonts [4 0 R] /ToUnicode 7 0 R >>");
    let mut widths = String::new();
    for g in used.keys() {
        let a = face.glyph_hor_advance(ttf_parser::GlyphId(*g)).unwrap_or(600) as f32 / upem * 1000.0;
        widths.push_str(&format!("{g} [{}] ", a.round() as i32));
    }
    out.obj(format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /DejaVuSans /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 5 0 R /DW 600 /W [{widths}] /CIDToGIDMap /Identity >>").as_bytes());
    let bb = face.global_bounding_box();
    let sc = |v: i16| (v as f32 / upem * 1000.0).round() as i32;
    out.obj(format!("<< /Type /FontDescriptor /FontName /DejaVuSans /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 6 0 R >>", sc(bb.x_min), sc(bb.y_min), sc(bb.x_max), sc(bb.y_max), sc(face.ascender()), sc(face.descender()), sc(face.ascender())).as_bytes());
    out.stream(&format!("/Filter /FlateDecode /Length1 {}", FONT.len()), &zlib(FONT));
    // ToUnicode: so the text can be selected and searched
    let mut cmap = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /Adobe-Identity-UCS def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
    let entries: Vec<(&u16, &char)> = used.iter().filter(|(g, _)| **g != 0).collect();
    for chunk in entries.chunks(100) {
        cmap.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (g, c) in chunk {
            let mut u = [0u16; 2];
            let hex: String = c.encode_utf16(&mut u).iter().map(|x| format!("{x:04X}")).collect();
            cmap.push_str(&format!("<{g:04X}> <{hex}>\n"));
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap CMapName currentdict /CMap defineresource pop end end");
    out.stream("/Filter /FlateDecode", &zlib(cmap.as_bytes()));

    for (i, page) in pages.iter().enumerate() {
        let mut content = format!("BT /F1 {size} Tf {lead} TL {margin} {} Td\n", ph - margin - size);
        for (k, line) in page.iter().enumerate() {
            if k > 0 {
                content.push_str("T*\n");
            }
            if !line.is_empty() {
                let hex: String = line.iter().map(|g| format!("{g:04X}")).collect();
                content.push_str(&format!("<{hex}> Tj\n"));
            }
        }
        content.push_str("ET");
        out.obj(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw} {ph}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>", 9 + 2 * i).as_bytes());
        out.stream("/Filter /FlateDecode", &zlib(content.as_bytes()));
    }
    Ok(out.finish())
}

/// A one-page PDF around a JPEG (what "image → PDF" produces).
pub fn pdf_from_jpeg(jpeg: &[u8], w: u32, h: u32) -> Vec<u8> {
    let (pw, ph) = (w as f32 * 0.75, h as f32 * 0.75);
    let mut out = PdfOut::new();
    out.obj(b"<< /Type /Catalog /Pages 2 0 R >>");
    out.obj(b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    out.obj(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw} {ph}] /Resources << /XObject << /Im0 5 0 R >> >> /Contents 4 0 R >>").as_bytes());
    out.stream("", format!("q {pw} 0 0 {ph} 0 0 cm /Im0 Do Q").as_bytes());
    out.stream(&format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode"), jpeg);
    out.finish()
}

// ── base64 (for SVG that wraps a picture) ─────────────────────────────────────

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len() * 4 / 3 + 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}
