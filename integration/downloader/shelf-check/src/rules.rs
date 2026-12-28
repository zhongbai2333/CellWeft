//! Mirror the existing TUI's inclusive, one-based chapter range semantics.
//! The integration check additionally runs these cases against the original parser.
pub fn range(value: &str, total: usize) -> Result<Option<(usize, usize)>, &'static str> {
    let raw = value.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let (a, b) = raw.split_once('-').unwrap_or((raw, ""));
    if b.contains('-') {
        return Err("请输入起始章和结束章，例如 1-10");
    }
    let parse = |text: &str, default: usize| {
        if text.trim().is_empty() {
            Ok(default)
        } else {
            text.trim()
                .parse::<usize>()
                .map_err(|_| "章节编号需要是整数")
        }
    };
    let start = parse(a, 1)?;
    let end = parse(b, total)?;
    if start == 0 || end == 0 {
        return Err("章节编号从 1 开始");
    }
    if start > end {
        return Err("起始章不能大于结束章");
    }
    if start > total {
        return Err("起始章超过目录长度");
    }
    Ok(Some((start, end.min(total))))
}

/// Only the literal ID and the unambiguous /page/ and book_id forms.
/// No parsing or following redirects, requests or user cookies in this demo.
pub fn literal_id(input: &str) -> Option<&str> {
    let raw = input.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.bytes().all(|b| b.is_ascii_digit()) {
        return Some(raw);
    }
    // Shared text can contain other numbers or multiple URLs. As in the
    // original parser, scope extraction to the first literal HTTP(S) URL.
    let target = raw
        .split_whitespace()
        .find_map(|part| {
            part.match_indices("http").find_map(|(i, _)| {
                let url = &part[i..];
                let rest = url
                    .strip_prefix("http://")
                    .or_else(|| url.strip_prefix("https://"))?;
                (!rest.is_empty()).then_some(url)
            })
        })
        .unwrap_or(raw);
    let digits = |start: usize| {
        let rest = &target[start..];
        let len = rest.bytes().take_while(u8::is_ascii_digit).count();
        (len > 0).then_some(&rest[..len])
    };
    // Use the first valid parameter, independent of its spelling. The path
    // marker is case-sensitive. Only ASCII digits can match our local data.
    target
        .match_indices(['b', 'B'])
        .find_map(|(start, _)| {
            ["book_id=", "bookid="].into_iter().find_map(|key| {
                let end = start + key.len();
                if target.get(start..end)?.eq_ignore_ascii_case(key) {
                    digits(end)
                } else {
                    None
                }
            })
        })
        .or_else(|| {
            target
                .match_indices("/page/")
                .find_map(|(start, key)| digits(start + key.len()))
        })
}
