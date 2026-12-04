//! Markdown made into a page to read (the owner, 2026-12-04: "phai browser จะเปิด .md ได้ สวยๆ"),
//! written from CommonMark 0.31 (spec.commonmark.org) and GitHub Flavored Markdown's tables, task
//! lists and strikethrough (github.github.com/gfm), for what documents use: headings, paragraphs,
//! hard breaks, block quotes, nested lists, fenced and indented code, thematic breaks, tables;
//! the spans are in markdown_inline.rs. Raw HTML is shown as text, never run: a `.md` from the web
//! must not run script on this computer.

pub use crate::markdown_inline::inline;

/// `text` (Markdown) as HTML for a page's body.
pub fn to_html(text: &str) -> String {
    let lines: Vec<String> = text.replace("\r\n", "\n").replace('\r', "\n").replace('\t', "    ").lines().map(str::to_string).collect();
    blocks(&lines)
}

/// The page's title: its first heading, else `fallback`.
pub fn title(text: &str, fallback: &str) -> String {
    for l in text.lines() {
        if let Some((_, h)) = heading(l) {
            if !h.is_empty() {
                return h;
            }
        }
    }
    fallback.to_string()
}

pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn indent(l: &str) -> usize {
    l.len() - l.trim_start_matches(' ').len()
}

fn is_blank(l: &str) -> bool {
    l.trim().is_empty()
}

/// A fence's marker (``` or ~~~, three or more) and its info word, if `l` opens one.
fn fence(l: &str) -> Option<(String, String)> {
    if indent(l) > 3 {
        return None;
    }
    let t = l.trim_start();
    for c in ['`', '~'] {
        let n = t.chars().take_while(|x| *x == c).count();
        if n >= 3 {
            let info = t[n..].trim();
            if c == '`' && info.contains('`') {
                return None;
            }
            return Some((c.to_string().repeat(n), info.split_whitespace().next().unwrap_or("").to_string()));
        }
    }
    None
}

fn is_rule(l: &str) -> bool {
    if indent(l) > 3 {
        return false;
    }
    let t: String = l.chars().filter(|c| !c.is_whitespace()).collect();
    t.len() >= 3 && (t.chars().all(|c| c == '-') || t.chars().all(|c| c == '*') || t.chars().all(|c| c == '_'))
}

fn heading(l: &str) -> Option<(usize, String)> {
    if indent(l) > 3 {
        return None;
    }
    let t = l.trim_start();
    let n = t.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&n) && (t.len() == n || t[n..].starts_with(' ')) {
        let body = t[n..].trim();
        // a closing run of #s after a space is not the heading's
        let stripped = body.trim_end_matches('#');
        let body = if stripped.is_empty() || stripped.ends_with(' ') { stripped.trim_end() } else { body };
        return Some((n, body.to_string()));
    }
    None
}

/// A list item's marker: (ordered, start number, where its text begins).
fn item(l: &str) -> Option<(bool, u32, usize)> {
    let ind = indent(l);
    let t = &l[ind..];
    let b = t.as_bytes();
    if !b.is_empty() && matches!(b[0], b'-' | b'*' | b'+') && (t.len() == 1 || b[1] == b' ') && !is_rule(l) {
        return Some((false, 1, ind + if t.len() == 1 { 1 } else { 2 }));
    }
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if (1..=9).contains(&digits) && t.len() > digits && matches!(b[digits], b'.' | b')') && (t.len() == digits + 1 || b[digits + 1] == b' ') {
        let n = t[..digits].parse().unwrap_or(1);
        return Some((true, n, ind + digits + if t.len() == digits + 1 { 1 } else { 2 }));
    }
    None
}

/// A table's alignment row (`| :--- | :---: | ---: |`): each column's alignment.
fn table_align(l: &str) -> Option<Vec<&'static str>> {
    if !l.contains('-') {
        return None;
    }
    row_cells(l)
        .iter()
        .map(|c| {
            let c = c.trim();
            let body = c.trim_start_matches(':').trim_end_matches(':');
            if body.is_empty() || !body.chars().all(|x| x == '-') {
                return None;
            }
            Some(match (c.starts_with(':'), c.ends_with(':')) {
                (true, true) => "center",
                (false, true) => "right",
                (true, false) => "left",
                _ => "",
            })
        })
        .collect()
}

/// A table row's cells (outer pipes optional; `\|` is a pipe in a cell).
fn row_cells(l: &str) -> Vec<String> {
    let t = l.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').filter(|x| !x.ends_with('\\')).unwrap_or(t);
    let mut cells = vec![String::new()];
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cells.last_mut().unwrap().push('|');
                chars.next();
            }
            '|' => cells.push(String::new()),
            c => cells.last_mut().unwrap().push(c),
        }
    }
    cells
}

/// Whether `l` begins a block other than a paragraph (so it ends one).
fn starts_block(l: &str) -> bool {
    fence(l).is_some() || heading(l).is_some() || is_rule(l) || l.trim_start().starts_with('>') || item(l).is_some_and(|(o, n, _)| !o || n == 1)
}

/// A heading's anchor (`#การติดตั้ง`): letters and digits kept, spaces as `-`.
fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().to_lowercase().chars().filter(|c| !matches!(c, '*' | '_' | '`' | '[' | ']' | '~')) {
        if c.is_alphanumeric() || ('\u{0E00}'..='\u{0E7F}').contains(&c) {
            out.push(c);
        } else if (c == ' ' || c == '-') && !out.ends_with('-') {
            out.push('-');
        }
    }
    esc(out.trim_matches('-'))
}

fn blocks(lines: &[String]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < lines.len() {
        let l = &lines[i];
        if is_blank(l) {
            i += 1;
            continue;
        }
        if let Some((marker, info)) = fence(l) {
            let ind = indent(l);
            let mark = marker.chars().next().unwrap_or('`');
            let mut code = Vec::new();
            i += 1;
            while i < lines.len() {
                let t = lines[i].trim();
                if indent(&lines[i]) <= 3 && t.starts_with(&marker) && t.chars().all(|c| c == mark) {
                    i += 1;
                    break;
                }
                let s = &lines[i];
                code.push(s[indent(s).min(ind)..].to_string());
                i += 1;
            }
            let class = if info.is_empty() { String::new() } else { format!(" class=\"language-{}\"", esc(&info)) };
            out.push_str(&format!("<pre><code{class}>{}</code></pre>\n", esc(&code.join("\n"))));
            continue;
        }
        if indent(l) >= 4 {
            let mut code = Vec::new();
            while i < lines.len() && (indent(&lines[i]) >= 4 || is_blank(&lines[i])) {
                code.push(lines[i].get(4..).unwrap_or("").to_string());
                i += 1;
            }
            while code.last().is_some_and(|c| c.trim().is_empty()) {
                code.pop();
            }
            out.push_str(&format!("<pre><code>{}</code></pre>\n", esc(&code.join("\n"))));
            continue;
        }
        if let Some((n, body)) = heading(l) {
            out.push_str(&format!("<h{n} id=\"{}\">{}</h{n}>\n", slug(&body), inline(&body)));
            i += 1;
            continue;
        }
        if is_rule(l) {
            out.push_str("<hr>\n");
            i += 1;
            continue;
        }
        // a block quote: its lines without their `>`, read as blocks again
        if l.trim_start().starts_with('>') {
            let mut inner = Vec::new();
            while i < lines.len() && !is_blank(&lines[i]) {
                let t = lines[i].trim_start();
                match t.strip_prefix('>') {
                    Some(rest) => inner.push(rest.strip_prefix(' ').unwrap_or(rest).to_string()),
                    None if !starts_block(&lines[i]) => inner.push(lines[i].clone()),
                    None => break,
                }
                i += 1;
            }
            out.push_str(&format!("<blockquote>\n{}</blockquote>\n", blocks(&inner)));
            continue;
        }
        // a list: each item's lines, less the item's indent, read as blocks again
        if let Some((ordered, start, _)) = item(l) {
            let base = indent(l);
            let mut items: Vec<Vec<String>> = Vec::new();
            let mut loose = false;
            while i < lines.len() {
                let s = &lines[i];
                match item(s) {
                    Some((o, _, w)) if o == ordered && indent(s) <= base + 1 && indent(s) + 1 >= base => {
                        items.push(vec![s[w.min(s.len())..].to_string()]);
                        i += 1;
                    }
                    _ if is_blank(s) => {
                        let next = lines.get(i + 1);
                        if next.is_some_and(|n| indent(n) > base + 1 && !is_blank(n)) {
                            loose = true;
                            items.last_mut().unwrap().push(String::new());
                            i += 1;
                        } else if next.is_some_and(|n| item(n).is_some_and(|(o, _, _)| o == ordered) && indent(n) <= base + 1) {
                            loose = true;
                            i += 1;
                        } else {
                            break;
                        }
                    }
                    _ if indent(s) > base + 1 => {
                        let cut = (base + 2).min(indent(s));
                        items.last_mut().unwrap().push(s[cut..].to_string());
                        i += 1;
                    }
                    // a paragraph's lazy continuation line
                    _ if !starts_block(s) && items.last().is_some_and(|it| it.last().is_some_and(|x| !x.trim().is_empty())) => {
                        items.last_mut().unwrap().push(s.trim_start().to_string());
                        i += 1;
                    }
                    _ => break,
                }
            }
            let tag = if ordered { "ol" } else { "ul" };
            let start_attr = if ordered && start != 1 { format!(" start=\"{start}\"") } else { String::new() };
            out.push_str(&format!("<{tag}{start_attr}>\n"));
            for mut it in items {
                // a task box: [ ] or [x] at the start
                let task = match it.first().map(String::as_str) {
                    Some(f) if f.starts_with("[ ] ") || f.starts_with("[x] ") || f.starts_with("[X] ") => {
                        let done = !f.starts_with("[ ]");
                        it[0] = f[4..].to_string();
                        Some(done)
                    }
                    _ => None,
                };
                let mut body = blocks(&it);
                // a tight list's items are not paragraphs
                if !loose {
                    body = body.replace("<p>", "").replace("</p>\n", "\n").replace("</p>", "");
                }
                let (class, boxed) = match task {
                    Some(true) => (" class=\"task\"", "<input type=\"checkbox\" checked disabled> "),
                    Some(false) => (" class=\"task\"", "<input type=\"checkbox\" disabled> "),
                    None => ("", ""),
                };
                out.push_str(&format!("<li{class}>{boxed}{}</li>\n", body.trim_end()));
            }
            out.push_str(&format!("</{tag}>\n"));
            continue;
        }
        // a table: a row of cells, then its alignment row
        if l.contains('|') {
            if let Some(align) = lines.get(i + 1).and_then(|n| table_align(n)) {
                let head = row_cells(l);
                if head.len() == align.len() {
                    let cell = |tag: &str, c: &str, k: usize| {
                        let a = align.get(k).copied().unwrap_or("");
                        let style = if a.is_empty() { String::new() } else { format!(" style=\"text-align:{a}\"") };
                        format!("<{tag}{style}>{}</{tag}>", inline(c.trim()))
                    };
                    out.push_str("<table>\n<thead><tr>");
                    for (k, c) in head.iter().enumerate() {
                        out.push_str(&cell("th", c, k));
                    }
                    out.push_str("</tr></thead>\n<tbody>\n");
                    i += 2;
                    while i < lines.len() && !is_blank(&lines[i]) && !starts_block(&lines[i]) {
                        let cells = row_cells(&lines[i]);
                        out.push_str("<tr>");
                        for k in 0..align.len() {
                            out.push_str(&cell("td", cells.get(k).map(String::as_str).unwrap_or(""), k));
                        }
                        out.push_str("</tr>\n");
                        i += 1;
                    }
                    out.push_str("</tbody>\n</table>\n");
                    continue;
                }
            }
        }
        // a paragraph (a setext heading when underlined with = or -)
        let mut para: Vec<String> = Vec::new();
        while i < lines.len() && !is_blank(&lines[i]) && (para.is_empty() || !starts_block(&lines[i])) {
            let s = &lines[i];
            let t = s.trim();
            if !para.is_empty() && indent(s) <= 3 && (t.chars().all(|c| c == '=') || t.chars().all(|c| c == '-')) {
                let level = if t.starts_with('=') { 1 } else { 2 };
                let body = para.join(" ");
                out.push_str(&format!("<h{level} id=\"{}\">{}</h{level}>\n", slug(&body), inline(&body)));
                para.clear();
                i += 1;
                break;
            }
            para.push(s.clone());
            i += 1;
        }
        if !para.is_empty() {
            let mut html = String::new();
            for (k, p) in para.iter().enumerate() {
                // a line ending in two spaces or a backslash breaks
                let hard = p.ends_with("  ") || p.ends_with('\\');
                let text = p.trim_start().trim_end_matches(' ');
                let text = if hard && text.ends_with('\\') { &text[..text.len() - 1] } else { text };
                html.push_str(&inline(text));
                if k + 1 < para.len() {
                    html.push_str(if hard { "<br>\n" } else { "\n" });
                }
            }
            out.push_str(&format!("<p>{html}</p>\n"));
        }
    }
    out
}

/// A whole page to read: the Markdown as HTML in Phai's light look, its own address as the base
/// so its links and pictures are found next to it.
pub fn page(text: &str, source: &str, title_fallback: &str) -> String {
    let base = match source.rfind('/') {
        Some(i) => &source[..=i],
        None => source,
    };
    format!(
        "<!doctype html><html lang=\"th\"><head><meta charset=\"utf-8\"><base href=\"{}\"><title>{}</title><style>{STYLE}</style></head><body><article>\n{}</article></body></html>\n",
        esc(base),
        esc(&title(text, title_fallback)),
        to_html(text)
    )
}

const STYLE: &str = "html{background:#f6f8f7}body{margin:0;padding:32px 20px 64px;font:15px/1.75 'Noto Sans Thai','IBM Plex Sans Thai','Segoe UI',sans-serif;color:#1f2924}\
article{max-width:860px;margin:0 auto;background:#fff;border-radius:12px;box-shadow:0 1px 3px rgba(0,0,0,.10);padding:36px 48px}\
h1,h2,h3,h4,h5,h6{line-height:1.35;margin:1.6em 0 .6em;font-weight:600}h1{font-size:28px;margin-top:0;padding-bottom:.35em;border-bottom:1px solid #e3e9e6}\
h2{font-size:22px;padding-bottom:.3em;border-bottom:1px solid #eef1ef}h3{font-size:18px}h4{font-size:16px}h5,h6{font-size:14px;color:#5c6c64}\
p{margin:.7em 0}a{color:#05764f;text-decoration:none}strong{font-weight:600}\
code{font:13px/1.5 Consolas,'Cascadia Mono',monospace;background:#eef3f0;border-radius:5px;padding:2px 6px}\
pre{background:#f3f6f4;border:1px solid #e3e9e6;border-radius:8px;padding:14px 16px;overflow:auto}pre code{background:none;padding:0}\
blockquote{margin:1em 0;padding:4px 18px;border-left:4px solid #34d399;background:#f2fbf7;color:#3f4f47}\
ul,ol{padding-left:1.6em;margin:.6em 0}li{margin:.25em 0}li.task{list-style:none;margin-left:-1.3em}\
hr{border:0;height:1px;background:#e3e9e6;margin:2em 0}img{max-width:100%;border-radius:6px}\
table{border-collapse:collapse;margin:1em 0;font-size:14px}\
th,td{border:1px solid #e3e9e6;padding:7px 12px;text-align:left;vertical-align:top}th{background:#f3f6f4;font-weight:600}tr:nth-child(2n) td{background:#fafcfb}";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_as_commonmark_reads_them() {
        let md = "# หัวเรื่อง\n\nย่อหน้า **หนา** และ *เอียง*\n\n- หนึ่ง\n- สอง\n  - ซ้อน\n\n1. ก\n2. ข\n\n> อ้าง\n> ต่อ\n\n```rust\nfn main() {}\n```\n\n---\n\n| ชื่อ | ค่า |\n|:---|---:|\n| a | 1 |\n";
        let h = to_html(md);
        assert!(h.contains("<h1 id=\"หัวเรื่อง\">หัวเรื่อง</h1>"), "{h}");
        assert!(h.contains("<strong>หนา</strong>") && h.contains("<em>เอียง</em>"), "{h}");
        assert!(h.contains("<ul>\n<li>หนึ่ง</li>\n<li>สอง\n<ul>\n<li>ซ้อน</li>"), "a nested list: {h}");
        assert!(h.contains("<ol>\n<li>ก</li>\n<li>ข</li>\n</ol>"), "{h}");
        assert!(h.contains("<blockquote>\n<p>อ้าง\nต่อ</p>\n</blockquote>"), "{h}");
        assert!(h.contains("<pre><code class=\"language-rust\">fn main() {}</code></pre>"), "{h}");
        assert!(h.contains("<hr>"));
        assert!(h.contains("<th style=\"text-align:left\">ชื่อ</th><th style=\"text-align:right\">ค่า</th>"), "{h}");
    }

    #[test]
    fn tasks_breaks_setext_titles_and_the_page() {
        let h = to_html("- [x] เสร็จ\n- [ ] ยัง\n\nบรรทัด  \nใหม่\n\nใหญ่\n===\n");
        assert!(h.contains("<li class=\"task\"><input type=\"checkbox\" checked disabled> เสร็จ</li>"), "{h}");
        assert!(h.contains("บรรทัด<br>\nใหม่"), "{h}");
        assert!(h.contains("<h1 id=\"ใหญ่\">ใหญ่</h1>"), "{h}");
        assert_eq!(title("ข้อความ\n## ส่วนแรก ##\n", "x"), "ส่วนแรก");
        assert_eq!(title("ไม่มีหัวข้อ", "README.md"), "README.md");
        let p = page("# ไผ่", "file:///D:/x/README.md", "README.md");
        assert!(p.contains("<base href=\"file:///D:/x/\">") && p.contains("<title>ไผ่</title>"));
    }
}
