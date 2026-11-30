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

pub fn content_author<'a>(author: Option<&'a str>, site_author: &'a str) -> &'a str {
    author
        .map(str::trim)
        .filter(|author| !author.is_empty())
        .unwrap_or_else(|| site_author.trim())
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

pub fn author_list_url(section: &str, author: &str) -> String {
    let id = blake3::hash(author.as_bytes()).to_hex();
    format!("/{section}/author/{}/", &id[..AUTHOR_ID_LENGTH])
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
