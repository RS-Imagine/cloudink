use std::collections::BTreeMap;

pub const POSTS_PER_PAGE: usize = 10;
pub const SHORTS_PER_PAGE: usize = 3;
const AUTHOR_ID_LENGTH: usize = 32;

pub fn normalize_author(value: &str) -> Result<Option<&str>, &'static str> {
    let value = value.trim();
    if value.encode_utf16().count() > 80 || value.chars().any(char::is_control) {
        return Err("作者最多 80 个字符，且须填写在一行内。");
    }
    Ok((!value.is_empty()).then_some(value))
}

pub fn normalize_authors<'a>(
    values: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<&'a str>, &'static str> {
    let mut names = Vec::new();
    let mut bytes = 1;
    for value in values {
        let Some(name) = normalize_author(value)? else {
            continue;
        };
        if !names.contains(&name) {
            // Leave room for the other fields in the R2 draft summary's custom metadata.
            bytes += name.len()
                + name
                    .bytes()
                    .filter(|byte| matches!(byte, b'\\' | b'"'))
                    .count()
                + 3;
            if bytes > 600 {
                return Err("署名名单过长，请缩短姓名或减少署名。");
            }
            names.push(name);
        }
    }
    Ok(names)
}

pub fn author_counts<'a>(
    names: impl IntoIterator<Item = &'a str>,
    site_author: &str,
) -> BTreeMap<&'a str, usize> {
    let mut counts = BTreeMap::new();
    for name in names {
        if !name.is_empty() {
            *counts.entry(name).or_default() += 1;
        }
    }
    // The unfiltered list already serves sites that only use the site byline.
    if counts.len() == 1 && counts.contains_key(site_author.trim()) {
        counts.clear();
    }
    counts
}

pub fn author_id(author: &str) -> String {
    blake3::hash(author.as_bytes()).to_hex()[..AUTHOR_ID_LENGTH].to_owned()
}

pub fn author_list_url(section: &str, author: &str) -> String {
    format!("/{section}/author/{}/", author_id(author))
}

pub fn list_page_url(list: &str, page: usize) -> String {
    if page == 1 {
        list.to_owned()
    } else {
        format!("{list}page/{page}/")
    }
}

pub fn author_pages<'a>(
    section: &str,
    counts: BTreeMap<&'a str, usize>,
    per_page: usize,
) -> Vec<(&'a str, usize, String)> {
    let mut pages = Vec::new();
    for (author, count) in counts {
        let base = author_list_url(section, author);
        for page in 1..=count.div_ceil(per_page) {
            pages.push((
                author,
                page,
                format!("{}index.html", &list_page_url(&base, page)[1..]),
            ));
        }
    }
    pages
}

pub fn is_author_id(id: &str) -> bool {
    id.len() == AUTHOR_ID_LENGTH
        && id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub fn author_page_file(path: &str) -> Option<String> {
    let path = path.strip_prefix('/')?;
    let path = path
        .strip_suffix("/index.html")
        .or_else(|| path.strip_suffix('/'))
        .unwrap_or(path);
    let (section, rest) = path.split_once("/author/")?;
    if !matches!(section, "post" | "shorts") {
        return None;
    }
    let (id, page) = if let Some((id, page)) = rest.split_once("/page/") {
        let number: usize = page.parse().ok()?;
        if number < 2 || page != number.to_string() {
            return None;
        }
        (id, number)
    } else {
        (rest, 1)
    };
    is_author_id(id).then(|| {
        let path = list_page_url(&format!("/{section}/author/{id}/"), page);
        format!("{}index.html", &path[1..])
    })
}
