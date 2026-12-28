//! Label HTML jadi teks biasa.

/// Buang tag HTML, sisakan teks dan baris barunya.
pub fn strip_html(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let tag = &rest[i + 1..];
        let Some(end) = tag
            .find('>')
            .filter(|_| tag.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!'))
        else {
            out.push('<');
            rest = tag;
            continue;
        };
        let name = tag[..end].split([' ', '/', '\n']).find(|p| !p.is_empty()).unwrap_or("").to_lowercase();
        let close = tag.starts_with('/');
        let block = matches!(
            name.as_str(),
            "div" | "p" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "ul" | "ol" | "table"
        );
        if name == "br" || name == "hr" || block && !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        } else if close && matches!(name.as_str(), "td" | "th") {
            out.push(' ');
        }
        rest = &tag[end + 1..];
    }
    out.push_str(rest);
    entities(&out).lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim().to_owned()
}

fn entities(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.char_indices().take(10).find(|c| c.1 == ';').map(|c| c.0);
        let c = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            n => {
                let n = n.strip_prefix('#')?;
                let code = match n.strip_prefix(['x', 'X']) {
                    Some(h) => u32::from_str_radix(h, 16),
                    None => n.parse(),
                };
                char::from_u32(code.ok()?)
            }
        });
        match (c, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}
