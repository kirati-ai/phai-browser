//! Markdown's spans (CommonMark 0.31 section 6, GFM's strikethrough and extended autolinks): code,
//! links and images, emphasis and strong, strikethrough, autolinks, backslash escapes. Anything
//! else is escaped, raw HTML too (shown as text, never run).

use crate::markdown::esc;

/// Whether an address is one to follow (not `javascript:` or `data:`).
fn safe_url(u: &str) -> bool {
    let l = u.trim().to_ascii_lowercase();
    match l.split_once(':') {
        Some((scheme, _)) if scheme.len() > 1 && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) => matches!(scheme, "http" | "https" | "mailto" | "file" | "ftp"),
        _ => true,
    }
}

/// A link's target and title from what is inside `(...)`.
fn target(inside: &str) -> (String, String) {
    let t = inside.trim();
    let (url, rest) = match t.strip_prefix('<') {
        Some(r) => match r.split_once('>') {
            Some((u, rest)) => (u.to_string(), rest.trim()),
            None => (r.to_string(), ""),
        },
        None => match t.split_once(char::is_whitespace) {
            Some((u, rest)) => (u.to_string(), rest.trim()),
            None => (t.to_string(), ""),
        },
    };
    (url, rest.trim_matches(|c| matches!(c, '"' | '\'' | '(' | ')')).to_string())
}

/// The `]` matching the `[` at `open`, brackets nesting.
fn close_bracket(c: &[char], open: usize) -> Option<usize> {
    let mut depth = 0;
    let mut k = open;
    while k < c.len() {
        match c[k] {
            '\\' => k += 1,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
        k += 1;
    }
    None
}

/// The `)` closing the `(` at `open`, parentheses nesting.
fn close_paren(c: &[char], open: usize) -> Option<usize> {
    let mut depth = 0;
    for (k, ch) in c.iter().enumerate().skip(open) {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
    }
    None
}

/// Where a run of exactly `n` backticks is in `c` from `from`.
fn tick_run(c: &[char], from: usize, n: usize) -> Option<usize> {
    let mut k = from;
    while k < c.len() {
        if c[k] == '`' {
            let m = c[k..].iter().take_while(|x| **x == '`').count();
            if m == n {
                return Some(k);
            }
            k += m;
        } else {
            k += 1;
        }
    }
    None
}

/// Where a run of `n` `ch` closes an emphasis opened before `from`: after a non-space, not
/// followed by more of `ch` (and, for `_`, not inside a word).
fn closing(c: &[char], from: usize, ch: char, n: usize) -> Option<usize> {
    let mut k = from;
    while k + n <= c.len() {
        if c[k] == '`' {
            // a code span inside is skipped whole
            let m = c[k..].iter().take_while(|x| **x == '`').count();
            k = tick_run(c, k + m, m).map(|e| e + m).unwrap_or(k + m);
            continue;
        }
        if c[k..k + n].iter().all(|x| *x == ch) && k > from && !c[k - 1].is_whitespace() && c.get(k + n) != Some(&ch) && (k == 0 || c[k - 1] != ch) {
            let after = c.get(k + n);
            if !(ch == '_' && after.is_some_and(|a| a.is_alphanumeric())) {
                return Some(k);
            }
        }
        k += 1;
    }
    None
}

/// A span's text as HTML.
pub fn inline(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut k = 0;
    let text = |a: usize, b: usize| -> String { c[a..b].iter().collect() };
    while k < c.len() {
        let ch = c[k];
        // a backslash escape
        if ch == '\\' && c.get(k + 1).is_some_and(|x| x.is_ascii_punctuation()) {
            out.push_str(&esc(&c[k + 1].to_string()));
            k += 2;
            continue;
        }
        // a code span: the same number of backticks closes it
        if ch == '`' {
            let n = c[k..].iter().take_while(|x| **x == '`').count();
            if let Some(end) = tick_run(&c, k + n, n) {
                let code = text(k + n, end);
                let code = if code.len() > 2 && code.starts_with(' ') && code.ends_with(' ') { code[1..code.len() - 1].to_string() } else { code };
                out.push_str(&format!("<code>{}</code>", esc(&code)));
                k = end + n;
            } else {
                out.push_str(&"`".repeat(n));
                k += n;
            }
            continue;
        }
        // an image or a link: [text](target)
        let img = ch == '!' && c.get(k + 1) == Some(&'[');
        if ch == '[' || img {
            let open = if img { k + 1 } else { k };
            if let Some(close) = close_bracket(&c, open) {
                if c.get(close + 1) == Some(&'(') {
                    if let Some(end) = close_paren(&c, close + 1) {
                        let label = text(open + 1, close);
                        let (url, title) = target(&text(close + 2, end));
                        let title_attr = if title.is_empty() { String::new() } else { format!(" title=\"{}\"", esc(&title)) };
                        if !safe_url(&url) {
                            out.push_str(&inline(&label));
                        } else if img {
                            out.push_str(&format!("<img src=\"{}\" alt=\"{}\"{title_attr}>", esc(&url), esc(&label)));
                        } else {
                            out.push_str(&format!("<a href=\"{}\"{title_attr}>{}</a>", esc(&url), inline(&label)));
                        }
                        k = end + 1;
                        continue;
                    }
                }
            }
        }
        // an autolink: <https://...> or <someone@example.com>
        if ch == '<' {
            if let Some(end) = c[k + 1..].iter().position(|x| *x == '>') {
                let inside = text(k + 1, k + 1 + end);
                let web = inside.starts_with("http://") || inside.starts_with("https://");
                let mail = inside.contains('@') && !inside.contains(':');
                if !inside.contains(' ') && (web || mail) {
                    let href = if web { inside.clone() } else { format!("mailto:{inside}") };
                    out.push_str(&format!("<a href=\"{}\">{}</a>", esc(&href), esc(&inside)));
                    k += end + 2;
                    continue;
                }
            }
        }
        // a bare web address (GFM's extended autolink), its last stop or comma not its own
        if ch == 'h' && (k == 0 || !c[k - 1].is_alphanumeric()) {
            let rest = text(k, c.len());
            if rest.starts_with("https://") || rest.starts_with("http://") {
                let mut url: String = rest.chars().take_while(|x| !x.is_whitespace() && *x != '<').collect();
                while url.ends_with(['.', ',', ':', ';', '!', '?', ')', '\'', '"']) {
                    url.pop();
                }
                out.push_str(&format!("<a href=\"{0}\">{0}</a>", esc(&url)));
                k += url.chars().count();
                continue;
            }
        }
        // strong, emphasis, strikethrough: a run closed by the same run
        if matches!(ch, '*' | '_' | '~') {
            let run = c[k..].iter().take_while(|x| **x == ch).count();
            let n = run.min(3);
            let opens = c.get(k + run).is_some_and(|x| !x.is_whitespace());
            let in_word = ch == '_' && k > 0 && c[k - 1].is_alphanumeric();
            if opens && !in_word && (ch != '~' || n == 2) {
                if let Some(end) = closing(&c, k + n, ch, n) {
                    let inner = inline(&text(k + n, end));
                    out.push_str(&match (ch, n) {
                        ('~', _) => format!("<del>{inner}</del>"),
                        (_, 1) => format!("<em>{inner}</em>"),
                        (_, 2) => format!("<strong>{inner}</strong>"),
                        _ => format!("<strong><em>{inner}</em></strong>"),
                    });
                    k = end + n;
                    continue;
                }
            }
            out.push_str(&text(k, k + run));
            k += run;
            continue;
        }
        out.push_str(&esc(&ch.to_string()));
        k += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_and_what_is_never_run() {
        let h = inline("**หนา** *เอียง* `a*b*c` ~~ลบ~~ [README](docs/a.md \"ดู\") ![โลโก้](logo.png) <https://monrak.net> https://phai.dev. [x](javascript:alert(1)) <script>bad()</script> snake_case_name \\*not\\*");
        assert!(h.contains("<strong>หนา</strong>") && h.contains("<em>เอียง</em>") && h.contains("<del>ลบ</del>"), "{h}");
        assert!(h.contains("<code>a*b*c</code>"), "stars inside code stay: {h}");
        assert!(h.contains("<a href=\"docs/a.md\" title=\"ดู\">README</a>"), "{h}");
        assert!(h.contains("<img src=\"logo.png\" alt=\"โลโก้\">"), "{h}");
        assert!(h.contains("<a href=\"https://monrak.net\">https://monrak.net</a>"), "{h}");
        assert!(h.contains("<a href=\"https://phai.dev\">https://phai.dev</a>."), "the stop is not the address's: {h}");
        assert!(!h.contains("javascript:"), "a script address is not a link: {h}");
        assert!(h.contains("&lt;script&gt;bad()&lt;/script&gt;"), "raw HTML shown, not run");
        assert!(h.contains("snake_case_name") && h.contains("*not*"), "{h}");
        assert_eq!(inline("**ไผ่ *เขียว* ไทย**"), "<strong>ไผ่ <em>เขียว</em> ไทย</strong>");
    }
}
