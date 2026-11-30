use std::collections::BTreeMap;

use crate::authors::{author_counts, author_id, author_list_url, author_pages, list_page_url};
pub use crate::authors::{POSTS_PER_PAGE, SHORTS_PER_PAGE};
use crate::models::{Page, Post, Short, SiteConfig};
use crate::utils::escape_html;

// ---------------------------------------------------------------------------
// Static assets (compiled into the binary at build time)
// ---------------------------------------------------------------------------

/// Returns the site stylesheet.
///
/// The CSS source lives in `src/assets/styles.css` and is embedded at compile
/// time via [`include_str!`], so editing it does NOT require touching any Rust
/// code.  The returned `&'static str` is zero-copy.
pub fn stylesheet() -> &'static str {
    concat!(
        include_str!("../../../assets/design-tokens.css"),
        "\n",
        include_str!("assets/styles.css"),
        "\n",
        include_str!("../../../assets/design-foundation.css"),
        "\n",
        include_str!("../../../assets/motion.css"),
        "\n",
        include_str!("../../../assets/mobile.css"),
        "\n",
        include_str!("../../../assets/expressive.css"),
        "\n",
        include_str!("assets/home.css"),
        "\n",
        include_str!("assets/reader-tools.css"),
        "\n",
        include_str!("assets/reader.css")
    )
}

/// Returns the shared CloudInk SVG icon source.
pub fn favicon_svg() -> &'static str {
    include_str!("../../../assets/cloudink.svg")
}

const SITE_ICON_LARGE_BYTES: u64 = 128 * 1024;

fn parse_site_icon(config: &SiteConfig) -> Option<(&str, &str)> {
    let key = config.site_icon.as_deref()?;
    let name = key.strip_prefix("uploads/icons/")?;
    let (hash, ext) = name.rsplit_once('.')?;
    if hash.len() == 64
        && hash
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        && matches!(
            ext,
            "svg" | "ico" | "png" | "jpg" | "jpeg" | "webp" | "gif" | "avif"
        )
    {
        Some((hash, ext))
    } else {
        None
    }
}

fn site_icon_mime(ext: &str) -> &'static str {
    match ext {
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "avif" => "image/avif",
        _ => "application/octet-stream",
    }
}

fn is_raster_ext(ext: &str) -> bool {
    matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "gif" | "avif")
}

/// Generates the Web App Manifest dynamically from site settings.
/// Falls back to the bundled static manifest when no custom site icon is configured.
pub fn manifest_json(config: &SiteConfig) -> String {
    if let Some((hash, _)) = parse_site_icon(config) {
        let title = if config.title.trim().is_empty() {
            "CloudInk · 云砚"
        } else {
            config.title.trim()
        };
        let description = if config.description.trim().is_empty() {
            "A personal blog built with CloudInk."
        } else {
            config.description.trim()
        };
        let manifest = serde_json::json!({
            "name": title,
            "short_name": title,
            "description": description,
            "start_url": "/",
            "scope": "/",
            "display": "standalone",
            "background_color": "#f6f5f0",
            "theme_color": "#22312a",
            "icons": [
                {
                    "src": format!("/site-icon/{hash}-192.png"),
                    "sizes": "192x192",
                    "type": "image/png",
                    "purpose": "any"
                },
                {
                    "src": format!("/site-icon/{hash}-512.png"),
                    "sizes": "512x512",
                    "type": "image/png",
                    "purpose": "any"
                },
                {
                    "src": format!("/site-icon/{hash}-512-maskable.png"),
                    "sizes": "512x512",
                    "type": "image/png",
                    "purpose": "maskable"
                }
            ]
        });
        serde_json::to_string_pretty(&manifest)
            .unwrap_or_else(|_| include_str!("../../../assets/manifest.webmanifest").to_string())
    } else {
        include_str!("../../../assets/manifest.webmanifest").to_string()
    }
}

/// Returns the CloudInk Service Worker source.
pub fn sw_js() -> &'static str {
    include_str!("../../../assets/sw.js")
}

fn site_icon(config: &SiteConfig) -> (String, &'static str) {
    if let Some((hash, ext)) = parse_site_icon(config) {
        if is_raster_ext(ext)
            && config
                .site_icon_size
                .is_some_and(|size| size > SITE_ICON_LARGE_BYTES)
        {
            return (format!("/site-icon/{hash}-512.png"), "image/png");
        }
        return (format!("/site-icon/{hash}.{ext}"), site_icon_mime(ext));
    }
    ("/favicon.svg".into(), "image/svg+xml")
}

fn site_icon_apple(config: &SiteConfig) -> Option<String> {
    let (hash, _) = parse_site_icon(config)?;
    Some(format!("/site-icon/{hash}-180.png"))
}

fn site_icon_avatar(config: &SiteConfig) -> String {
    if let Some((hash, ext)) = parse_site_icon(config) {
        if is_raster_ext(ext) {
            return format!("/site-icon/{hash}-192.png");
        }
        return format!("/site-icon/{hash}.{ext}");
    }
    "/favicon.svg".into()
}

fn site_icon_og(config: &SiteConfig) -> String {
    if let Some((hash, _)) = parse_site_icon(config) {
        return format!("/site-icon/{hash}-512.png");
    }
    "/favicon.svg".into()
}

pub fn client_script() -> &'static str {
    concat!(
        include_str!("../../../assets/motion.js"),
        "\n",
        include_str!("../../../assets/mobile.js"),
        "\n",
        include_str!("../../../assets/reader-runtime.js"),
        "\n",
        include_str!("assets/client.js")
    )
}

// ---------------------------------------------------------------------------
// Public page renderers
// ---------------------------------------------------------------------------

/// Render only managed image keys; direct Rust callers receive the same safe fallback.
fn home_illustration(config: &SiteConfig) -> String {
    let Some(key) = config.home_illustration.as_deref() else {
        return String::new();
    };
    if key == "default" {
        return String::from(concat!(
            r#"<figure class="home-illustration" aria-hidden="true">"#,
            include_str!("../../../assets/writing-illustration.svg"),
            "</figure>"
        ));
    }

    if !valid_managed_image(key) {
        return String::new();
    }
    format!("<figure class=\"home-illustration\" aria-hidden=\"true\"><img src=\"/images/{}\" width=\"360\" height=\"420\" alt=\"\" decoding=\"async\"></figure>", escape_html(key))
}

fn valid_managed_image(key: &str) -> bool {
    let svg = key
        .strip_prefix("uploads/icons/")
        .and_then(|name| name.strip_suffix(".svg"))
        .is_some_and(|hash| {
            hash.len() == 64
                && hash
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        });
    let raster = key.starts_with("uploads/")
        && [".jpg", ".jpeg", ".png", ".webp", ".gif", ".avif"]
            .iter()
            .any(|ext| key.ends_with(ext));
    key.len() <= 1024
        && (svg || raster)
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_./-".contains(&c))
        && !key
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
}

/// The first managed Markdown image is a quiet, optional index thumbnail.
/// External URLs and raw HTML are not fetched just to decorate an index.
fn post_thumbnail(post: &Post, featured: bool) -> String {
    use pulldown_cmark::{Event, Options, Parser, Tag};

    for event in Parser::new_ext(&post.body_markdown, Options::all()) {
        let source = match event {
            Event::Start(Tag::Image { dest_url, .. }) => Some(dest_url.into_string()),
            // The editor writes this exact shape when image dimensions are known.
            // Do not copy author HTML or its attributes into the index.
            Event::Html(html) | Event::InlineHtml(html) => html
                .trim_start()
                .strip_prefix("<img src=\"")
                .and_then(|value| value.split_once('"'))
                .map(|(source, _)| source.to_owned()),
            _ => None,
        };
        let Some(dest_url) = source else {
            continue;
        };
        let Some(key) = dest_url.strip_prefix("/images/uploads/") else {
            continue;
        };
        if key.len() > 1000
            || !key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_./-".contains(&c))
            || key
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..")
            || ![".jpg", ".jpeg", ".png", ".webp", ".avif"]
                .iter()
                .any(|ext| key.ends_with(ext))
        {
            continue;
        }
        let sizes = if featured {
            "(max-width: 759px) calc(100vw - 48px), (max-width: 1199px) 36vw, 400px"
        } else {
            "(max-width: 759px) 88px, 180px"
        };
        return format!(
            r#"<figure class="home-thumbnail"><img src="{}" alt="" width="180" height="110" loading="lazy" decoding="async" sizes="{sizes}"></figure>"#,
            escape_html(&dest_url)
        );
    }
    String::new()
}

/// Prefer a title/subtitle divider, then punctuation. Each phrase can wrap on narrow screens.
fn display_title(title: &str) -> String {
    let mut breaks: Vec<_> = title.match_indices(['|', '｜']).map(|(i, _)| i).collect();
    if breaks.is_empty() {
        breaks.extend(
            title
                .match_indices(['，', '。', '；', '：', '！', '？', ',', ';', ':', '!', '?'])
                .map(|(i, mark)| i + mark.len()),
        );
    }
    breaks.retain(|end| *end > 0 && *end < title.len());
    if breaks.is_empty() {
        return escape_html(title);
    }

    let mut start = 0;
    let mut phrases = Vec::new();
    for end in breaks.into_iter().chain([title.len()]) {
        let part = &title[start..end];
        let text = part.trim();
        if text.is_empty() {
            phrases.push(part.to_owned());
        } else {
            // Spaces between inline blocks must stay outside their boxes to remain visible.
            let (leading, rest) = part.split_at(part.len() - part.trim_start().len());
            let trailing = &rest[text.len()..];
            phrases.push(format!(
                r#"{leading}<span class="title-phrase">{}</span>{trailing}"#,
                escape_html(text)
            ));
        }
        start = end;
    }
    phrases.join("<wbr>")
}

fn icon(name: &str) -> String {
    let path = match name {
        "home" => {
            r#"<rect x="3.5" y="3.5" width="7" height="7" rx="3"/><rect x="13.5" y="3.5" width="7" height="7" rx="3"/><rect x="3.5" y="13.5" width="7" height="7" rx="3"/><rect x="13.5" y="13.5" width="7" height="7" rx="3"/>"#
        }
        "article" => {
            r#"<path d="M7 3.5h6.8L19 8.7V19a1.8 1.8 0 0 1-1.8 1.8H7A1.8 1.8 0 0 1 5.2 19V5.3A1.8 1.8 0 0 1 7 3.5Z"/><path d="M13.5 3.8v4.2a1.6 1.6 0 0 0 1.6 1.6h4"/><path d="M8.8 13h6.4"/><path d="M8.8 16.8h4"/>"#
        }
        "shorts" => {
            r#"<path d="M7.3 3.5h9.4a3 3 0 0 1 3 3v6a3 3 0 0 1-3 3H12l-4.3 3.4c-.6.5-1.4 0-1.4-.7v-2.7a3 3 0 0 1-3-3v-6a3 3 0 0 1 3-3Z"/><path d="M7.8 8.4h6.4"/><path d="M7.8 11.8h3.8"/>"#
        }
        "archive" => {
            r#"<rect x="3" y="4" width="18" height="4.6" rx="2.3"/><path d="M4.8 8.6v8.6a2.8 2.8 0 0 0 2.8 2.8h8.8a2.8 2.8 0 0 0 2.8-2.8V8.6"/><path d="M10 12.6h4"/>"#
        }
        "about" => {
            r#"<circle cx="12" cy="8" r="3.8"/><path d="M5 20.2c.8-3.4 3.6-5.2 7-5.2s6.2 1.8 7 5.2"/>"#
        }
        "link" => {
            r#"<path d="M10.2 13.8a4.2 4.2 0 0 0 6 0l3-3a4.24 4.24 0 1 0-6-6l-1.5 1.5"/><path d="M13.8 10.2a4.2 4.2 0 0 0-6 0l-3 3a4.24 4.24 0 1 0 6 6l1.5-1.5"/>"#
        }
        "copy" => {
            r#"<rect x="9" y="9" width="11.5" height="11.5" rx="3.2"/><path d="M5.5 15h-.8a2.2 2.2 0 0 1-2.2-2.2V5A2.2 2.2 0 0 1 4.7 2.8h8A2.2 2.2 0 0 1 14.9 5v.8"/>"#
        }
        "share" => {
            r#"<circle cx="17.8" cy="5.6" r="2.9"/><circle cx="6.2" cy="12" r="2.9"/><circle cx="17.8" cy="18.4" r="2.9"/><path d="m8.8 10.8 6.2-3.8"/><path d="m8.8 13.2 6.2 3.8"/>"#
        }
        "arrow-left" => r#"<path d="M19.5 12h-14"/><path d="M11 6.5 5.5 12l5.5 5.5"/>"#,
        "close" => r#"<path d="M6.5 6.5l11 11"/><path d="M17.5 6.5l-11 11"/>"#,
        _ => r#"<path d="M4.5 12h14"/><path d="m13 6.5 5.5 5.5-5.5 5.5"/>"#,
    };
    format!(
        r#"<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{path}</svg>"#
    )
}

fn author_avatar(config: &SiteConfig, size: u32) -> String {
    if parse_site_icon(config).is_some() {
        format!(
            r#"<img src="{}" width="{size}" height="{size}" alt="">"#,
            escape_html(&site_icon_avatar(config))
        )
    } else {
        escape_html(&config.author.chars().next().unwrap_or(' ').to_string())
    }
}

fn byline_avatar(config: &SiteConfig, author: &str, size: u32) -> String {
    if let Some(key) = config
        .author_avatars
        .get(author)
        .filter(|key| valid_managed_image(key))
    {
        format!(
            r#"<img src="/images/{}" width="{size}" height="{size}" alt="" decoding="async">"#,
            escape_html(key)
        )
    } else if author == config.author.trim() {
        author_avatar(config, size)
    } else {
        escape_html(&author.chars().next().unwrap_or(' ').to_string())
    }
}

fn author_context(config: &SiteConfig, show_about_link: bool) -> String {
    let about = if show_about_link && config.about.as_deref().is_none_or(|s| !s.trim().is_empty()) {
        format!(
            r#"<a class="plain-button" href="/about/">{}更多关于我</a>"#,
            icon("about")
        )
    } else {
        String::new()
    };
    let avatar = byline_avatar(config, config.author.trim(), 42);
    format!(
        r#"<section class="panel author-card"><div class="author-head"><span class="author-avatar" aria-hidden="true">{initial}</span><div><h2>你好，我是{author}。</h2><p class="author-sub">{subtitle}</p></div></div><p class="author-intro">{description}</p>{about}</section>"#,
        initial = avatar,
        author = escape_html(&config.author),
        subtitle = escape_html(&config.subtitle),
        description = escape_html(&config.description)
    )
}

fn short_anchor_id(short: &Short) -> String {
    format!("note:{}", escape_html(short.slug()))
}

fn home_context(config: &SiteConfig, shorts: &[Short]) -> String {
    let visible = shorts.iter().filter(|short| !short.draft());
    let counts = author_counts(
        visible.clone().flat_map(|short| short.authors(config)),
        &config.author,
    );
    let entries = visible.take(2).map(|short| {
        let text = short.body_plain_text.trim();
        let excerpt: String = text.chars().take(100).collect();
        format!(r#"<article class="blog-note"><div class="short-meta"><time datetime="{date}">{date}</time>{tag}</div><p><a href="/shorts/#{anchor}">{text}{more}</a></p></article>"#,
            date = escape_html(short.date()), anchor = short_anchor_id(short), text = escape_html(&excerpt), more = if text.chars().count() > 100 { "…" } else { "" },
            tag = author_tags("shorts", short.authors(config), &counts))
    }).collect::<String>();
    format!(
        r#"{}<section class="panel blog-notes"><div class="blog-section-heading"><h2>短记</h2><a class="blog-text-link plain-button" href="/shorts/" aria-label="查看全部短记">全部短记 →</a></div>{}</section><a class="panel archive-shortcut" href="/archive/">{}<span>按月份浏览归档</span><span aria-hidden="true">→</span></a>"#,
        author_context(config, true),
        if entries.is_empty() {
            "<p class=\"muted\">还没有发布短记。</p>"
        } else {
            &entries
        },
        icon("archive")
    )
}

fn word_count(post: &Post) -> usize {
    let cjk = |c: char| matches!(c as u32, 0x3400..=0x9fff | 0x3040..=0x30ff | 0xac00..=0xd7af);
    let characters = post.body_plain_text.chars().filter(|c| cjk(*c)).count();
    let words = post
        .body_plain_text
        .split_whitespace()
        .filter(|word| word.chars().any(|c| c.is_alphanumeric() && !cjk(c)))
        .count();
    characters + words
}

fn format_word_count(count: usize) -> String {
    let digits = count.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len.saturating_sub(1) / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (len - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Published content only; the first post is featured once and never repeated.
pub fn render_index_with_shorts(
    config: &SiteConfig,
    posts: &[Post],
    shorts: &[Short],
    css_hash: &str,
) -> String {
    let mut visible: Vec<_> = posts.iter().filter(|p| !p.draft()).collect();
    let counts = author_counts(
        visible.iter().flat_map(|post| post.authors(config)),
        &config.author,
    );
    visible.sort_by(|a, b| b.date().cmp(a.date()));
    let mut cards = String::new();
    for (index, post) in visible.iter().take(POSTS_PER_PAGE).enumerate() {
        let featured = index == 0;
        let mut art = post_thumbnail(post, featured);
        if featured && art.is_empty() {
            art = home_illustration(config);
        }
        let cover = if art.is_empty() {
            String::new()
        } else {
            format!(
                r#"<a class="{class}" href="/posts/{slug}/" aria-hidden="true" tabindex="-1">{art}</a>"#,
                class = if featured {
                    "feature-cover"
                } else {
                    "blog-post-cover"
                },
                slug = escape_html(post.slug())
            )
        };
        let meta = format!(
            r#"<div class="story-meta">{tag}<time datetime="{date}">{date}</time><span>全文 {words} 字</span>{updated}</div>"#,
            tag = author_tags("post", post.authors(config), &counts),
            date = escape_html(post.date()),
            words = format_word_count(word_count(post)),
            updated = post
                .updated()
                .filter(|date| *date != post.date())
                .map(|date| format!("<span>更新 {}</span>", escape_html(date)))
                .unwrap_or_default()
        );
        if featured {
            cards.push_str(&format!(r#"<article class="post-card home-card home-feature panel featured-article{without_cover}"><div class="feature-copy"><div class="story-eyebrow">{document}<span>最近发布</span></div><h2><a href="/posts/{slug}/">{title}</a></h2><p class="feature-summary">{description}</p>{meta}<a class="plain-button primary feature-read" href="/posts/{slug}/">阅读全文 <span aria-hidden="true">→</span></a></div>{cover}</article>"#,
                without_cover = if cover.is_empty() { " without-cover" } else { "" }, document = icon("article"), slug = escape_html(post.slug()), title = display_title(post.title()), description = escape_html(post.description())));
            if visible.len() > 1 {
                cards.push_str(r#"<section id="posts" class="panel blog-feed" aria-labelledby="posts-heading"><div class="blog-section-heading"><h2 id="posts-heading">更多文章</h2><a class="blog-text-link plain-button" href="/post/">全部文章 →</a></div>"#);
            }
        } else {
            cards.push_str(&format!(r#"<article class="post-card home-card blog-post"><div class="post-copy"><h3><a href="/posts/{slug}/">{title}</a></h3><p>{description}</p>{meta}</div>{cover}</article>"#,
                slug = escape_html(post.slug()), title = display_title(post.title()), description = escape_html(post.description())));
        }
    }
    if visible.is_empty() {
        cards.push_str(&format!(r#"<section id="posts" class="panel home-empty"><h2>文字，即将生长。</h2><p>这里还没有发布的文章，欢迎稍后再来。</p>{}</section>"#, home_illustration(config)));
    } else if visible.len() > 1 {
        cards.push_str("</section>");
    }
    let title = config
        .big_title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(if config.subtitle.trim().is_empty() {
            &config.title
        } else {
            &config.subtitle
        });
    let subtitle = config.subtitle.trim();
    let subtitle = if subtitle.is_empty() || subtitle == title.trim() {
        String::new()
    } else {
        format!("<span>{}</span>", escape_html(subtitle))
    };
    let hidden = if title.trim() == config.title.trim() && subtitle.is_empty() {
        " reader-sr-only"
    } else {
        ""
    };
    let body = format!(
        r#"<div class="reader-welcome{hidden}"><h1>{title}</h1>{subtitle}</div><div class="home-layout">{cards}</div>"#,
        title = escape_html(title)
    );
    page(
        &config.title,
        &config.description,
        &config.title,
        &config.author,
        &body,
        "",
        css_hash,
        config,
        "home",
        &home_context(config, shorts),
    )
}

/// Renders the blog index page listing all published posts.
pub fn render_index(config: &SiteConfig, posts: &[Post], css_hash: &str) -> String {
    render_index_with_shorts(config, posts, &[], css_hash)
}

fn author_filters(section: &str, counts: &BTreeMap<&str, usize>, selected: Option<&str>) -> String {
    if counts.is_empty() {
        return String::new();
    }
    let (label, author_attr) = if section == "post" {
        ("作者", "data-post-author")
    } else {
        ("来自于", "data-shorts-source")
    };
    let links = counts
        .keys()
        .map(|&author| {
            let id = author_id(author);
            let (href, current) = if selected == Some(author) {
                (format!("/{section}/"), r#" aria-current="page""#)
            } else {
                (author_list_url(section, author), "")
            };
            format!(
                r#"<a class="author-tag" href="{href}" {author_attr}="{id}"{current}>{}</a>"#,
                escape_html(author)
            )
        })
        .collect::<String>();
    format!(
        r#"<nav data-{section}-filter class="author-filters" aria-label="{label}"><span>{label}</span>{links}</nav><p class="{section}-filter-status reader-sr-only" role="status"></p>"#
    )
}

fn author_tag(section: &str, author: &str, linked: bool, extra_class: &str) -> String {
    let label = escape_html(author);
    if linked {
        let href = author_list_url(section, author);
        format!(r#"<a class="author-tag{extra_class}" href="{href}">{label}</a>"#)
    } else {
        format!(r#"<span class="author-tag{extra_class}">{label}</span>"#)
    }
}

fn author_tags(section: &str, authors: Vec<&str>, counts: &BTreeMap<&str, usize>) -> String {
    authors
        .into_iter()
        .map(|author| author_tag(section, author, counts.contains_key(author), ""))
        .collect()
}

fn sorted_posts(posts: &[Post]) -> Vec<&Post> {
    let mut visible: Vec<_> = posts.iter().filter(|post| !post.draft()).collect();
    visible.sort_by(|a, b| b.date().cmp(a.date()).then_with(|| b.slug().cmp(a.slug())));
    visible
}

fn posts_revision(config: &SiteConfig, visible: &[&Post]) -> String {
    crate::content_hash(
        &serde_json::to_string(
            &visible
                .iter()
                .map(|p| {
                    (
                        p.slug(),
                        p.title(),
                        p.date(),
                        word_count(p),
                        p.authors(config),
                    )
                })
                .collect::<Vec<_>>(),
        )
        .expect("article metadata is serializable"),
    )
}

pub(crate) fn posts_catalog(config: &SiteConfig, posts: &[Post]) -> String {
    let visible = sorted_posts(posts);
    let entries: Vec<_> = visible
        .iter()
        .map(|post| {
            let authors: Vec<_> = post.authors(config).into_iter().map(author_id).collect();
            (post.slug(), post.date(), authors)
        })
        .collect();
    serde_json::json!({
        "revision": posts_revision(config, &visible),
        "batch": POSTS_PER_PAGE,
        "posts": entries,
    })
    .to_string()
}

/// The first article batch; subsequent batches also work as ordinary HTML pages.
pub fn render_posts(config: &SiteConfig, posts: &[Post], css_hash: &str) -> String {
    render_posts_page(config, posts, css_hash, 1)
}

pub fn render_posts_page(
    config: &SiteConfig,
    posts: &[Post],
    css_hash: &str,
    page_number: usize,
) -> String {
    render_posts_by_author(config, posts, css_hash, page_number, None)
}

pub(crate) fn render_posts_by_author(
    config: &SiteConfig,
    posts: &[Post],
    css_hash: &str,
    page_number: usize,
    selected: Option<&str>,
) -> String {
    let mut visible = sorted_posts(posts);
    let counts = author_counts(
        visible.iter().flat_map(|post| post.authors(config)),
        &config.author,
    );
    let list_root =
        selected.map_or_else(|| "/post/".to_owned(), |name| author_list_url("post", name));
    if let Some(author) = selected {
        visible.retain(|post| post.authors(config).contains(&author));
    }
    let revision = posts_revision(config, &visible);
    let page_number = page_number.max(1);
    let start = (page_number - 1)
        .saturating_mul(POSTS_PER_PAGE)
        .min(visible.len());
    let end = start.saturating_add(POSTS_PER_PAGE).min(visible.len());
    let mut items = String::new();
    for post in &visible[start..end] {
        items.push_str(&format!(
            r#"<li data-post-slug="{slug}"><article class="post-card blog-post"><div class="post-copy"><h2><a href="/posts/{slug}/">{title}</a></h2><div class="story-meta"><time datetime="{date}">{date}</time><span>全文 {words} 字</span>{tag}</div></div></article></li>"#,
            slug = escape_html(post.slug()),
            title = display_title(post.title()),
            date = escape_html(post.date()),
            words = format_word_count(word_count(post)),
            tag = author_tags("post", post.authors(config), &counts),
        ));
    }
    let contents = if visible.is_empty() {
        String::from("<p class=\"post-index-empty\">这里还没有发布的文章，欢迎稍后再来。</p>")
    } else {
        let previous = if page_number > 1 {
            format!(
                r#"<a class="plain-button" href="{href}" rel="prev">{back}上一页</a>"#,
                href = list_page_url(&list_root, page_number - 1),
                back = icon("arrow-left")
            )
        } else {
            String::new()
        };
        let next = if end < visible.len() {
            format!(
                r#"<a class="plain-button" id="post-list-next" href="{}" data-no-swup>继续浏览</a>"#,
                list_page_url(&list_root, page_number + 1)
            )
        } else {
            String::new()
        };
        format!(
            r#"<ol class="post-index-list" id="post-index-list" start="{first}">{items}</ol><nav class="post-index-pagination" aria-label="文章分页"><p id="post-list-status" role="status" aria-live="polite">已显示第 {first}–{end} 篇，共 {total} 篇。</p><div>{previous}{next}<a class="plain-button" href="/archive/">按时间归档 →</a></div></nav>"#,
            first = start + 1,
            total = visible.len(),
        )
    };
    let body = format!(
        r#"<section class="panel blog-feed post-index" aria-labelledby="post-index-heading" data-list-root="{list_root}" data-post-revision="{revision}" data-post-start="{start}" data-post-end="{end}" data-post-total="{count}" data-post-batch="{batch}"><header class="blog-section-heading"><h1 id="post-index-heading">文章</h1><p class="post-index-count">共 {count} 篇</p></header>{filters}<div class="post-index-results">{contents}</div></section>"#,
        count = visible.len(),
        start = start + 1,
        batch = POSTS_PER_PAGE,
        filters = author_filters("post", &counts, selected),
    );
    let title = selected.map_or_else(|| "文章".into(), |author| format!("文章 · {author}"));
    page(
        &format!("{title} · {}", config.title),
        &config.description,
        &config.title,
        &config.author,
        &body,
        "",
        css_hash,
        config,
        "posts",
        &author_context(config, true),
    )
}

/// Renders the archive page: every published post grouped by month, newest first.
pub fn render_archive(config: &SiteConfig, posts: &[Post], css_hash: &str) -> String {
    let mut visible: Vec<&Post> = posts.iter().filter(|post| !post.draft()).collect();
    visible.sort_by(|a, b| b.date().cmp(a.date()));
    let mut groups: Vec<(String, Vec<&Post>)> = Vec::new();
    for post in visible {
        let key = post.date().get(..7).unwrap_or(post.date()).to_owned();
        match groups.last_mut() {
            Some((last_key, list)) if *last_key == key => list.push(post),
            _ => groups.push((key, vec![post])),
        }
    }
    let mut sections = String::new();
    for (ym, list) in &groups {
        let year = ym.get(..4).unwrap_or(ym);
        let month = ym.get(5..7).unwrap_or("").trim_start_matches('0');
        let mut items = String::new();
        for post in list {
            items.push_str(&format!(
                r#"<li><a class="archive-entry" href="/posts/{slug}/"><time datetime="{date}">{day}</time><span>{title}</span></a></li>"#,
                date = escape_html(post.date()),
                day = escape_html(post.date().get(5..).unwrap_or(post.date())),
                slug = escape_html(post.slug()),
                title = display_title(post.title()),
            ));
        }
        sections.push_str(&format!(
            "<section class=\"archive-group\" aria-label=\"{year} 年 {month} 月\"><h2>{year} 年 {month} 月</h2><ul>{items}</ul></section>",
            year = escape_html(year),
            month = escape_html(month),
            items = items,
        ));
    }
    if sections.is_empty() {
        sections.push_str("<p class=\"archive-empty\">这里还没有发布的文章，欢迎稍后再来。</p>");
    }
    let body = format!(
        "<div class=\"archive-layout\"><h1 id=\"archive-title\">文章归档</h1>{sections}</div>",
        sections = sections,
    );
    page(
        "文章归档",
        &config.description,
        &config.title,
        &config.author,
        &body,
        "",
        css_hash,
        config,
        "archive",
        &author_context(config, true),
    )
}

/// The first shorts batch (3 full + 1 peek when more exist); subsequent batches
/// also work as ordinary HTML pages for search engines and JS-disabled browsers.
pub fn render_shorts(config: &SiteConfig, shorts: &[Short], css_hash: &str) -> String {
    render_shorts_page(config, shorts, css_hash, 1)
}

fn shorts_calendar_data(visible: &[&Short]) -> String {
    let mut days: std::collections::BTreeMap<&str, (usize, String)> =
        std::collections::BTreeMap::new();
    // `visible` is sorted newest-first; iterating in reverse visits the earliest
    // published short on each date first so `firstId` always points to it.
    for short in visible.iter().rev() {
        let Some(day) = short.date().get(..10) else {
            continue;
        };
        let entry = days
            .entry(day)
            .or_insert_with(|| (0, format!("note:{}", short.slug())));
        entry.0 += 1;
    }
    let payload: std::collections::BTreeMap<&str, serde_json::Value> = days
        .into_iter()
        .map(|(day, (count, first_id))| {
            (
                day,
                serde_json::json!({
                    "count": count,
                    "firstId": first_id,
                }),
            )
        })
        .collect();
    serde_json::to_string(&payload).expect("shorts calendar data is serializable")
}

fn shorts_calendar_panel(visible: &[&Short]) -> String {
    let json = escape_html(&shorts_calendar_data(visible));
    let calendar_svg = r#"<svg class="shorts-cal-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3.5" y="5" width="17" height="15.5" rx="3.2"/><path d="M8 2.8v3.6"/><path d="M16 2.8v3.6"/><path d="M3.5 10h17"/><circle cx="8" cy="15" r="1.4" fill="currentColor" stroke="none"/><circle cx="12" cy="15" r="1.4" fill="currentColor" stroke="none"/><circle cx="16" cy="15" r="1.4" fill="currentColor" stroke="none"/></svg>"#;
    let prev_svg = r#"<svg class="shorts-cal-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14.5 6.5 9 12l5.5 5.5"/></svg>"#;
    let next_svg = r#"<svg class="shorts-cal-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9.5 6.5 15 12l-5.5 5.5"/></svg>"#;
    format!(
        r#"<section class="panel shorts-cal-panel" id="shorts-cal-panel" aria-label="短记日历"><div class="shorts-cal-widget" data-shorts-cal-root data-shorts-cal="{json}"><div class="shorts-cal-head"><h2 class="shorts-cal-title">{calendar_svg}<span>短记日历</span></h2><div class="shorts-cal-nav"><span class="shorts-cal-month" data-shorts-cal-month></span><button type="button" class="shorts-cal-nav-btn" data-shorts-cal-prev aria-label="上一个月">{prev_svg}</button><button type="button" class="shorts-cal-nav-btn" data-shorts-cal-next aria-label="下一个月">{next_svg}</button></div></div><div class="shorts-cal-weekdays" aria-hidden="true"><span class="shorts-cal-weekday">一</span><span class="shorts-cal-weekday">二</span><span class="shorts-cal-weekday">三</span><span class="shorts-cal-weekday">四</span><span class="shorts-cal-weekday">五</span><span class="shorts-cal-weekday">六</span><span class="shorts-cal-weekday">日</span></div><div class="shorts-cal-grid" data-shorts-cal-grid role="grid" aria-label="按日期查找短记"></div></div></section>"#
    )
}

pub fn render_shorts_page(
    config: &SiteConfig,
    shorts: &[Short],
    css_hash: &str,
    page_number: usize,
) -> String {
    render_shorts_by_author(config, shorts, css_hash, page_number, None)
}

fn short_byline(config: &SiteConfig, author: &str, linked: bool) -> String {
    if author.is_empty() {
        return String::new();
    }
    let avatar = byline_avatar(config, author, 28);
    let name = escape_html(author);
    let byline = format!(
        r#"<span class="author-avatar short-byline-avatar" aria-hidden="true">{avatar}</span><span class="short-byline-name">{name}</span>"#,
    );
    if linked {
        let href = author_list_url("shorts", author);
        let id = author_id(author);
        format!(r#"<a class="short-byline" href="{href}" data-shorts-source="{id}">{byline}</a>"#)
    } else {
        format!(r#"<span class="short-byline">{byline}</span>"#)
    }
}

fn short_card(
    config: &SiteConfig,
    short: &Short,
    counts: &BTreeMap<&str, usize>,
    peek: bool,
) -> String {
    let class = if peek { " shorts-peek" } else { "" };
    let attributes = if peek {
        r#" data-shorts-peek="true" aria-hidden="true""#
    } else {
        ""
    };
    let inert = if peek { " inert" } else { "" };
    let byline = short
        .authors(config)
        .into_iter()
        .map(|author| short_byline(config, author, counts.contains_key(author)))
        .collect::<String>();
    format!(
        r#"<article class="short-card{class}" id="{anchor}" tabindex="-1"{attributes}><header class="short-meta"{inert}><div class="short-bylines">{byline}</div><time class="short-time" datetime="{date}">{date}</time></header><div class="short-body"{inert}>{body}</div></article>"#,
        anchor = short_anchor_id(short),
        date = escape_html(short.date()),
        body = short.body_html,
    )
}

fn sorted_shorts(shorts: &[Short]) -> Vec<&Short> {
    let mut visible: Vec<_> = shorts.iter().filter(|short| !short.draft()).collect();
    visible.sort_by(|a, b| b.date().cmp(a.date()).then_with(|| b.slug().cmp(a.slug())));
    visible
}

fn shorts_revision(config: &SiteConfig, visible: &[&Short]) -> String {
    crate::content_hash(
        &serde_json::to_string(
            &visible
                .iter()
                .map(|short| (short.slug(), short.date(), short.authors(config)))
                .collect::<Vec<_>>(),
        )
        .expect("short metadata is serializable"),
    )
}

pub(crate) fn shorts_catalog(config: &SiteConfig, shorts: &[Short]) -> String {
    let visible = sorted_shorts(shorts);
    let notes: Vec<_> = visible
        .iter()
        .map(|short| {
            let authors: Vec<_> = short.authors(config).into_iter().map(author_id).collect();
            (short.slug(), short.date(), authors)
        })
        .collect();
    serde_json::json!({
        "revision": shorts_revision(config, &visible),
        "batch": SHORTS_PER_PAGE,
        "notes": notes,
    })
    .to_string()
}

pub(crate) fn render_shorts_by_author(
    config: &SiteConfig,
    shorts: &[Short],
    css_hash: &str,
    page_number: usize,
    selected: Option<&str>,
) -> String {
    let mut visible = sorted_shorts(shorts);
    let counts = author_counts(
        visible.iter().flat_map(|short| short.authors(config)),
        &config.author,
    );
    let list_root = selected.map_or_else(
        || "/shorts/".to_owned(),
        |name| author_list_url("shorts", name),
    );
    if let Some(author) = selected {
        visible.retain(|short| short.authors(config).contains(&author));
    }
    let revision = shorts_revision(config, &visible);
    let page_number = page_number.max(1);
    let total = visible.len();
    let start = (page_number - 1).saturating_mul(SHORTS_PER_PAGE).min(total);
    let full_end = start.saturating_add(SHORTS_PER_PAGE).min(total);
    let has_peek = full_end < total;
    let mut items = String::new();
    for (offset, short) in visible[start..full_end + usize::from(has_peek)]
        .iter()
        .enumerate()
    {
        items.push_str(&short_card(
            config,
            short,
            &counts,
            start + offset == full_end,
        ));
    }
    let contents = if visible.is_empty() {
        String::from("<div class=\"shorts-feed\" id=\"shorts-feed\"><p class=\"shorts-empty\">还没有短记，去写第一条吧。</p></div>")
    } else {
        let previous = if page_number > 1 {
            format!(
                r#"<a class="plain-button shorts-page-link" href="{href}" rel="prev">{back}上一页</a>"#,
                href = list_page_url(&list_root, page_number - 1),
                back = icon("arrow-left")
            )
        } else {
            String::new()
        };
        let next = if has_peek {
            format!(
                r#"<a class="plain-button shorts-page-link" id="shorts-list-next" href="{}" rel="next" data-shorts-next-link="true" data-no-swup>下一页 →</a>"#,
                list_page_url(&list_root, page_number + 1)
            )
        } else {
            String::new()
        };
        let expand_wrap = if has_peek {
            r#"<div class="shorts-expand-wrap" hidden><button type="button" class="plain-button shorts-expand-btn" id="shorts-expand-btn" aria-expanded="false" aria-controls="shorts-feed">展开更多</button></div>"#
        } else {
            ""
        };
        let pagination = if page_number > 1 || has_peek {
            format!(
                r#"<nav class="shorts-pagination" aria-label="短记分页"><p id="shorts-list-status" class="shorts-status" role="status" aria-live="polite">已显示第 {first}–{full_end} 条，共 {total} 条。</p><div class="shorts-pagination-links">{previous}{next}</div></nav>"#,
                first = start + 1,
            )
        } else {
            String::new()
        };
        format!(
            r#"<div class="shorts-feed" id="shorts-feed">{items}</div>{expand_wrap}{pagination}"#,
        )
    };
    let mut extra_head = String::new();
    if page_number > 1 {
        let prev_href = list_page_url(&list_root, page_number - 1);
        extra_head.push_str(&format!(r#"<link rel="prev" href="{prev_href}">"#));
    }
    if has_peek {
        extra_head.push_str(&format!(
            r#"<link rel="next" href="{}">"#,
            list_page_url(&list_root, page_number + 1)
        ));
    }
    let count_markup = if total > 0 {
        format!(r#"<p class="shorts-count">共 {total} 条</p>"#)
    } else {
        String::new()
    };
    let body = format!(
        r#"<div class="shorts-layout" data-list-root="{list_root}" data-shorts-revision="{revision}" data-shorts-start="{first}" data-shorts-end="{full_end}" data-shorts-total="{total}" data-shorts-batch="{batch}"><header class="blog-section-heading shorts-heading"><h1 id="shorts-title">短记</h1>{count_markup}</header>{filters}<div class="shorts-results">{contents}</div></div>"#,
        first = if total > 0 { start + 1 } else { 0 },
        batch = SHORTS_PER_PAGE,
        filters = author_filters("shorts", &counts, selected),
    );
    let context = format!(
        "{}{}",
        author_context(config, true),
        shorts_calendar_panel(&visible)
    );
    let title = selected.map_or_else(|| "短记".into(), |author| format!("短记 · {author}"));
    page(
        &title,
        &config.description,
        &config.title,
        &config.author,
        &body,
        &extra_head,
        css_hash,
        config,
        "shorts",
        &context,
    )
}

pub(crate) fn render_author_lists(
    config: &SiteConfig,
    posts: &[Post],
    shorts: &[Short],
    css_hash: &str,
    wants: impl Fn(&str) -> bool,
) -> BTreeMap<String, String> {
    let post_authors = author_counts(
        posts
            .iter()
            .filter(|post| !post.draft())
            .flat_map(|post| post.authors(config)),
        &config.author,
    );
    let short_authors = author_counts(
        shorts
            .iter()
            .filter(|short| !short.draft())
            .flat_map(|short| short.authors(config)),
        &config.author,
    );
    let mut files = BTreeMap::new();
    for (author, page, path) in author_pages("post", post_authors, POSTS_PER_PAGE) {
        if wants(&path) {
            let html = render_posts_by_author(config, posts, css_hash, page, Some(author));
            files.insert(path, html);
        }
    }
    for (author, page, path) in author_pages("shorts", short_authors, SHORTS_PER_PAGE) {
        if wants(&path) {
            let html = render_shorts_by_author(config, shorts, css_hash, page, Some(author));
            files.insert(path, html);
        }
    }
    files
}

/// Renders a single article with its reading table of contents and metadata rail.
pub fn render_post(config: &SiteConfig, post: &Post, css_hash: &str) -> String {
    let authors = post.authors(config);
    let author = authors.join("、");
    let byline = authors.into_iter().map(|name| {
        let avatar = byline_avatar(config, name, 26);
        let tag = author_tag("post", name, name != config.author.trim(), " article-author-name");
        format!(r#"<span class="article-byline"><span class="author-avatar" aria-hidden="true">{avatar}</span>{tag}</span>"#)
    }).collect::<String>();
    let words = format_word_count(word_count(post));
    let updated = post
        .updated()
        .filter(|date| *date != post.date())
        .map(|date| {
            format!(
                "<span>更新于 <time datetime=\"{date}\">{date}</time></span>",
                date = escape_html(date)
            )
        })
        .unwrap_or_default();
    let body = format!(
        r#"<section class="article-shell reader-article"><article class="panel article-reading"><div class="article-inner"><div class="article-back-row"><a class="plain-button article-back" href="/post/">{back}返回列表</a></div><header class="article-heading article-headline"><h1 id="article-title">{title}</h1><p class="article-description article-deck">{description}</p><div class="article-author article-metadata">{byline}<div class="article-details"><time datetime="{date}">{date}</time><span>全文 {words} 字</span>{updated}</div></div><div class="mobile-reader-tools"><button type="button" class="copy-article-link plain-button">{copy}复制链接</button></div></header><div class="article-body article-body-text">{body}</div><footer class="article-end share-container"><a class="plain-button" href="/post/">{back}返回文章列表</a><button id="share-btn" class="plain-button share-button">{share}分享文章</button><span id="share-status" role="status"></span></footer></div></article></section>"#,
        back = icon("arrow-left"),
        title = display_title(post.title()),
        description = escape_html(post.description()),
        date = escape_html(post.date()),
        copy = icon("copy"),
        share = icon("share"),
        body = post.body_html
    );
    let context = format!(
        r#"<section class="panel article-toc-panel"><h2>文章目录</h2><div class="reader-toc-slot"></div><div class="reading-progress-widget"><div><span>阅读进度</span><strong id="reading-percent">0%</strong></div><div class="reading-progress-track"><div id="reading-progress" class="reading-progress" aria-hidden="true"></div></div></div></section><section class="panel article-info-panel"><h2>关于这篇文章</h2><dl><div><dt>作者</dt><dd>{author}</dd></div><div><dt>发布日期</dt><dd>{date}</dd></div><div><dt>字数</dt><dd>{words} 字</dd></div></dl><button class="plain-button copy-article-link" type="button">{copy}复制文章链接</button></section>"#,
        author = escape_html(&author),
        date = escape_html(post.date()),
        copy = icon("copy")
    );
    let og_icon_url = site_icon_og(config);
    let extra_head = format!(
        r#"<meta property="og:title" content="{title}"><meta property="og:description" content="{description}"><meta property="og:type" content="article"><meta property="og:image" content="{og_icon_url}"><meta name="twitter:card" content="summary"><meta name="twitter:title" content="{title}"><meta name="twitter:description" content="{description}"><meta name="twitter:image" content="{og_icon_url}">"#,
        title = escape_html(post.title()),
        description = escape_html(post.description()),
        og_icon_url = escape_html(&og_icon_url)
    );
    page(
        post.title(),
        post.description(),
        &config.title,
        &author,
        &body,
        &extra_head,
        css_hash,
        config,
        "post",
        &context,
    )
}

/// Renders a standalone content page (e.g. the About page).
pub fn render_page(config: &SiteConfig, page_content: &Page, css_hash: &str) -> String {
    let body = format!(
        r#"<section class="article-shell reader-article reader-page">
  <article class="panel">
  <h1>{title}</h1>
  <div class="article-body">{body}</div>
</article><div class="reader-toc-slot"></div></section>"#,
        title = escape_html(&page_content.front_matter.title),
        body = page_content.body_html,
    );

    let extra_head = format!(
        r#"<meta property="og:title" content="{title}">
<meta property="og:description" content="{description}">
<meta property="og:type" content="website">"#,
        title = escape_html(&page_content.front_matter.title),
        description = escape_html(&page_content.front_matter.description),
    );

    page(
        &page_content.front_matter.title,
        &page_content.front_matter.description,
        &config.title,
        &config.author,
        &body,
        &extra_head,
        css_hash,
        config,
        "about",
        &author_context(config, false),
    )
}

/// Renders the 404 error page.
pub fn render_404(config: &SiteConfig, css_hash: &str) -> String {
    page(
        "Not Found",
        &config.description,
        &config.title,
        &config.author,
        r#"<section class="article-shell reader-article reader-page"><article class="panel">
  <h1>404</h1>
  <p>The page you are looking for does not exist.</p>
  <a href="/">Go back home</a>
</article></section>"#,
        "",
        css_hash,
        config,
        "not-found",
        &author_context(config, true),
    )
}

// ---------------------------------------------------------------------------
// Private: full-page HTML shell
// ---------------------------------------------------------------------------

/// Assembles a complete HTML document from its parts.
///
/// The CSS is inlined via `styles.css?v={css_hash}` for cache busting.
/// The main client JavaScript lives in `src/assets/client.js` and is embedded
/// at compile time via `include_str!`, avoiding the `{{`/`}}` escape noise
/// that previously made the Rust source hard to read.
fn page(
    title: &str,
    description: &str,
    site_title: &str,
    author: &str,
    body: &str,
    extra_head: &str,
    css_hash: &str,
    config: &SiteConfig,
    page_kind: &str,
    context: &str,
) -> String {
    // Build the document in segments to avoid a 500-line format! string with
    // escaped braces.  Each segment is a distinct format! call or a raw push.
    let mut html = String::with_capacity(16_384);
    let palette = match config.theme_palette.as_deref() {
        Some(value @ ("ink" | "neutral" | "brown" | "blue" | "violet" | "rose")) => value,
        _ => "ink",
    };

    let reading_font = if config.reading_font.as_deref() == Some("sans") {
        "sans"
    } else {
        "serif"
    };
    let reading_font_style = if reading_font == "serif" {
        r#"<link id="reader-font-styles" rel="stylesheet" media="print" data-reader-async="style" href="/reader-assets/editorial-font.css">"#
    } else {
        ""
    };
    let (icon_url, icon_type) = site_icon(config);
    let icon_avatar_url = site_icon_avatar(config);
    let apple_icon_url = site_icon_apple(config);
    let apple_icon_link = apple_icon_url
        .as_deref()
        .map(|href| {
            format!(
                "\n  <link rel=\"apple-touch-icon\" sizes=\"180x180\" href=\"{}\">",
                escape_html(href)
            )
        })
        .unwrap_or_default();
    let has_math = body.contains("class=\"katex\"");
    let has_code = body.contains("<pre><code");
    let mut optional_head = String::new();
    if has_math || has_code {
        optional_head.push_str(r#"  <link rel="preconnect" href="https://cdn.jsdelivr.net">"#);
        optional_head.push('\n');
    }
    if has_math {
        optional_head.push_str(
            r#"  <link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/katex@0.16.11/dist/katex.min.css">"#,
        );
        optional_head.push('\n');
    }
    if has_code {
        optional_head.push_str(
            r#"  <link rel="stylesheet" href="https://cdn.jsdelivr.net/gh/highlightjs/cdn-release@11.9.0/build/styles/github.min.css" media="none" id="hljs-light">"#,
        );
        optional_head.push('\n');
        optional_head.push_str(
            r#"  <link rel="stylesheet" href="https://cdn.jsdelivr.net/gh/highlightjs/cdn-release@11.9.0/build/styles/github-dark.min.css" media="none" id="hljs-dark">"#,
        );
        optional_head.push('\n');
    }

    // ---- <head> -------------------------------------------------------------
    html.push_str(&format!(
        r##"<!doctype html>
<html lang="zh-CN" data-palette="{palette}" data-reading-font="{reading_font}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="description" content="{description}">
  <meta name="author" content="{author}">
  <title>{title}</title>
  <link rel="stylesheet" href="/styles.css?v={css_hash}">
  {reading_font_style}
  <link rel="icon" type="{icon_type}" href="{icon_url}">{apple_icon_link}
  <link rel="manifest" href="/manifest.webmanifest">
  <meta name="theme-color" content="#6d4327">
  <link rel="alternate" type="application/rss+xml" title="{site_title}" href="/feed.xml">
{optional_head}  {extra_head}
  <script>{theme_bootstrap}</script>
"##,
        palette = palette,
        reading_font = reading_font,
        reading_font_style = reading_font_style,
        optional_head = optional_head,
        theme_bootstrap = include_str!("../../../assets/theme.js"),
        description = escape_html(description),
        author = escape_html(author),
        title = escape_html(title),
        site_title = escape_html(site_title),
        css_hash = css_hash,
        extra_head = extra_head,
    ));

    // Analytics is opt-in per deployment; never inherit another author's account.
    if let Some(id) = config.clarity_id.as_deref().filter(|id| {
        !id.is_empty() && id.len() <= 64 && id.bytes().all(|c| c.is_ascii_alphanumeric())
    }) {
        html.push_str(&format!(
            r#"  <script type="text/javascript">
    (function(c,l,a,r,i,t,y){{
        c[a]=c[a]||function(){{(c[a].q=c[a].q||[]).push(arguments)}};
        t=l.createElement(r);t.async=1;t.src="https://www.clarity.ms/tag/"+i;
        y=l.getElementsByTagName(r)[0];y.parentNode.insertBefore(t,y);
    }})(window, document, "clarity", "script", "{id}");
  </script>
"#
        ));
    }
    html.push_str("</head>\n");
    let footer = config
        .footer
        .as_deref()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{} built this website using Rust.", config.author));

    let about_available = config.about.as_deref().is_none_or(|s| !s.trim().is_empty());
    let destinations = [
        ("home", "/", "首页"),
        ("posts", "/post/", "文章"),
        ("shorts", "/shorts/", "短记"),
        ("archive", "/archive/", "归档"),
        ("about", "/about/", "关于"),
    ];
    let navigation = |dock: bool| {
        destinations.iter().copied()
            .filter(|(key, _, _)| (*key != "about" || about_available) && (*key != "archive" || !dock))
            .map(|(key, href, label)| {
                let current = if key == page_kind {
                    r#" aria-current="page""#
                } else if key == "posts" && (page_kind == "post" || (dock && page_kind == "archive")) {
                    r#" aria-current="location""#
                } else {
                    ""
                };
                format!(r#"<a href="{href}" title="{label}" data-reader-nav="{key}"{current}>{icon}<span>{label}</span></a>"#,
                    icon = icon(if key == "posts" { "article" } else { key }))
            }).collect::<String>()
    };

    // ---- <body> -------------------------------------------------------------
    let apple_icon_attr = apple_icon_url.as_deref().unwrap_or("");
    html.push_str(&format!(
        r##"<body class="reader-shell">
  <a class="reader-skip" href="#swup" data-no-swup>跳到正文</a>
  <aside class="reader-sidebar" id="primary-nav" aria-label="站点导航">
    <a class="site-brand" href="/" title="{site_title}"><span class="site-mark"><img src="{icon_avatar_url}" width="24" height="24" alt=""></span><span class="site-title">{site_title}</span></a>
    <nav class="reader-side-nav" aria-label="博客导航">{side_navigation}</nav>
    <p class="reader-sidebar-note">{subtitle}</p>
  </aside>
  <div class="wrapper reader-layout">
    <header class="site-header reader-header"><p class="reader-site-heading" title="{site_title}">{site_title}</p><div class="reader-tools"><button type="button" id="site-search-btn" class="reader-icon search-btn" aria-label="搜索文章 / Search" aria-haspopup="dialog" aria-controls="search-modal"><svg width="21" height="21" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="10.8" cy="10.8" r="6.8"/><path d="m16 16 4.2 4.2"/></svg></button><button type="button" id="theme-toggle-btn" class="reader-icon" data-reader-theme data-theme-toggle data-icon-only aria-label="切换明暗主题"><svg class="theme-moon" width="21" height="21" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M19.8 14.2A8.2 8.2 0 0 1 9.8 4.2a8.5 8.5 0 1 0 10 10Z"/></svg><svg class="theme-sun" width="21" height="21" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="4.2"/><path d="M12 3v1.4"/><path d="M12 19.6V21"/><path d="M3 12h1.4"/><path d="M19.6 12H21"/><path d="m5.6 5.6 1 1"/><path d="m17.4 17.4 1 1"/><path d="m5.6 18.4 1-1"/><path d="m17.4 6.6 1-1"/></svg></button></div></header>
    <main id="swup" class="blog-layout" data-palette="{palette}" data-site-icon="{icon_url}" data-site-icon-avatar="{icon_avatar_url}" data-site-icon-apple="{apple_icon_attr}" data-page="{page_kind}" tabindex="-1">
      <div id="reader-center" class="blog-main"><div id="reader-center-content" class="transition-fade" data-page="{page_kind}" data-palette="{palette}" data-site-icon="{icon_url}" data-site-icon-avatar="{icon_avatar_url}" data-site-icon-apple="{apple_icon_attr}" data-reading-font="{reading_font}" data-site-title="{site_title}">{body}</div></div>
      <aside id="reader-context" class="blog-aside" aria-label="相关内容"><div id="reader-context-content" class="transition-fade">{context}</div></aside>
    </main>
    <footer class="site-footer"><p>{footer}</p><a class="plain-button" href="https://github.com/RS-Imagine/cloudink" target="_blank" rel="noopener">CloudInk · 云砚</a></footer>
  </div>
  <nav class="reader-dock" aria-label="手机博客导航">{dock_navigation}</nav>
  <dialog id="search-modal" class="search-modal" role="dialog" aria-modal="true" aria-labelledby="search-heading" aria-describedby="search-status" aria-hidden="true" inert>
    <div class="search-content">
      <div class="search-heading"><h2 id="search-heading">搜索文章</h2><button id="search-close" class="search-close" aria-label="关闭搜索">{search_close}</button></div>
      <label class="search-input-wrapper" for="search-input"><span>标题、摘要或正文</span><input type="search" id="search-input" class="search-input" placeholder="寻找一段文字…" autocomplete="off" enterkeyhint="search" aria-controls="search-results"></label>
      <p id="search-status" class="search-status" role="status" aria-live="polite">输入关键词搜索文章…</p>
      <ul id="search-results" class="search-results"></ul>
      <p class="search-hint"><span>↑ ↓ 选择 · Enter 打开</span><span>Esc 关闭</span></p>
    </div>
  </dialog>
  <script src="https://unpkg.com/swup@4" defer></script>
  <script src="/client.js?v={client_hash}" defer></script>
"##,
        palette = palette,
        site_title = escape_html(site_title),
        body = body,
        subtitle = escape_html(&config.subtitle),
        context = context,
        page_kind = page_kind,
        footer = escape_html(&footer),
        side_navigation = navigation(false),
        dock_navigation = navigation(true),
        search_close = icon("close"),
        client_hash = crate::content_hash(client_script()),
    ));

    html.push_str(
        r#"</body>
</html>"#,
    );

    html
}
