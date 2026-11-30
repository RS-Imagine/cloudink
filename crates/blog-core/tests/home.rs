use blog_core::{
    models::{FrontMatter, Page, PageFrontMatter, Post, SiteConfig},
    render,
};

fn post(slug: &str, title: &str, draft: bool) -> Post {
    Post {
        front_matter: FrontMatter {
            author: None,
            authors: None,
            title: title.into(),
            slug: slug.into(),
            aliases: Vec::new(),
            date: "2026-10-01".into(),
            updated: None,
            description: "A description & a thought".into(),
            draft,
        },
        body_markdown: String::new(),
        body_html: "<p>Article</p>".into(),
        body_plain_text: "Article".into(),
    }
}

#[test]
fn home_shows_each_published_post_once_and_features_first_visible_post() {
    let html = render::render_index(
        &SiteConfig::default(),
        &[
            post("private", "PRIVATE", true),
            post("first", "First", false),
            post("next", "Next", false),
        ],
        "test",
    );
    assert!(!html.contains("/posts/private/"));
    assert_eq!(html.matches("href=\"/posts/first/\"").count(), 2);
    assert_eq!(html.matches("href=\"/posts/next/\"").count(), 1);
    assert_eq!(html.matches("post-card home-card home-feature").count(), 1);
    assert!(html.find("/posts/first/").unwrap() < html.find("/posts/next/").unwrap());
    assert!(!html.contains("篇文章"));
    assert_eq!(html.matches("<h1").count(), 1);
    assert!(html.contains("href=\"/post/\""));
}

#[test]
fn empty_home_and_disabled_about_are_complete_without_fake_content() {
    let mut site = SiteConfig::default();
    site.about = Some(String::new());
    let html = render::render_index(&site, &[], "test");
    assert!(html.contains("home-empty"));
    assert!(!html.contains("篇文章"));
    assert!(!html.contains("home-feature-art"));
    assert!(!html.contains("href=\"/about/\""));
    assert!(html.contains("class=\"reader-dock\""));
    assert!(html.contains("href=\"#swup\""));
}

#[test]
fn profile_avatar_uses_the_public_icon_route() {
    let site = SiteConfig {
        site_icon: Some(format!("uploads/icons/{}.svg", "a".repeat(64))),
        ..SiteConfig::default()
    };
    let html = render::render_index(&site, &[], "test");
    assert!(html.contains(&format!(
        "src=\"/site-icon/{}.svg\" width=\"42\"",
        "a".repeat(64)
    )));
    assert!(!html.contains("src=\"uploads/"));
}

#[test]
fn home_escapes_author_text_and_uses_configured_title_without_html_injection() {
    let mut site = SiteConfig::default();
    site.title = "Notes & ideas".into();
    site.big_title = Some("<img src=x onerror=BAD>\n第二行".into());
    site.author = "<Writer>".into();
    let html = render::render_index(
        &site,
        &[post("safe", "<script>BAD</script>", false)],
        "test",
    );
    assert!(html.contains("&lt;img src=x onerror=BAD&gt;"));
    assert!(html.contains("&lt;script&gt;BAD&lt;/script&gt;"));
    assert!(html.contains("&lt;Writer&gt;"));
    assert!(html.contains("<span class=\"site-title\">Notes &amp; ideas</span>"));
    assert!(!html.contains("<img src=x"));
    assert!(!html.contains("<script>BAD"));
}

#[test]
fn navigation_state_is_present_in_ssr_on_every_page_kind() {
    let site = SiteConfig::default();
    let home = render::render_index(&site, &[], "test");
    assert!(home.contains("data-reader-nav=\"home\" aria-current=\"page\""));
    let article = render::render_post(&site, &post("safe", "Post", false), "test");
    assert!(article.contains("data-page=\"post\""));
    assert_eq!(
        article
            .matches(r#"data-reader-nav="posts" aria-current="location""#)
            .count(),
        2
    );
    let archive = render::render_archive(&site, &[], "test");
    let (desktop, dock) = archive.split_once(r#"<nav class="reader-dock""#).unwrap();
    assert!(desktop.contains(r#"data-reader-nav="archive" aria-current="page""#));
    assert!(dock.contains(r#"data-reader-nav="posts" aria-current="location""#));
    assert!(!dock.contains(r#"data-reader-nav="archive""#));
    let about = render::render_page(
        &site,
        &Page {
            front_matter: PageFrontMatter {
                title: "About".into(),
                description: String::new(),
            },
            body_markdown: String::new(),
            body_html: "<p>About</p>".into(),
        },
        "test",
    );
    assert!(about.contains("data-reader-nav=\"about\" aria-current=\"page\""));
    let missing = render::render_404(&site, "test");
    assert!(missing.contains("data-page=\"not-found\""));
    for html in [&home, &article, &about, &missing] {
        assert!(!html.contains("class=\"reader-preferences\""));
        assert!(!html.contains("<select data-theme-mode"));
        assert!(!html.contains("<select data-effects-mode"));
        assert!(html.contains("data-reader-theme"));
    }
}

#[test]
fn home_illustrations_are_optional_and_only_use_managed_sources() {
    let mut site = SiteConfig::default();
    assert!(!render::render_index(&site, &[], "test").contains("class=\"home-illustration\""));
    site.home_illustration = Some("default".into());
    let default = render::render_index(&site, &[], "test");
    assert!(default.contains("class=\"story-art\""));
    assert!(default.contains("class=\"home-illustration\""));
    for key in [
        "https://example.com/image.svg",
        "uploads/../private.png",
        "uploads/x.svg",
        "uploads/icons/not-a-hash.svg",
    ] {
        site.home_illustration = Some(key.into());
        assert!(!render::render_index(&site, &[], "test").contains("class=\"home-illustration\""));
    }
    site.home_illustration = Some("uploads/photo.webp".into());
    let custom = render::render_index(&site, &[], "test");
    assert!(custom.contains("src=\"/images/uploads/photo.webp\""));
}

#[test]
fn home_thumbnail_uses_managed_images_and_a_non_tabbable_duplicate_link() {
    let mut article = post("illustrated", "An illustrated note", false);
    article.body_markdown =
        "![external](https://example.com/photo.jpg)\n![local](/images/uploads/photo.webp)".into();
    let html = render::render_index(&SiteConfig::default(), &[article.clone()], "test");
    assert!(html.contains("class=\"home-thumbnail\""));
    assert!(html.contains("src=\"/images/uploads/photo.webp\""));
    assert!(!html.contains("https://example.com/photo.jpg"));
    assert!(html.contains(concat!(
        "sizes=\"(max-width: 759px) calc(100vw - 48px), ",
        "(max-width: 1199px) 36vw, 400px\""
    )));
    assert_eq!(html.matches("href=\"/posts/illustrated/\"").count(), 3);
    assert!(html.contains(concat!(
        "<h2><a href=\"/posts/illustrated/\">",
        "An illustrated note</a></h2>"
    )));
    assert!(html.contains(concat!(
        "<a class=\"feature-cover\" href=\"/posts/illustrated/\" ",
        "aria-hidden=\"true\" tabindex=\"-1\">"
    )));
    for body in [
        "![bad](/images/uploads/../private.jpg)",
        "![bad](javascript:alert)",
        "```\n![code](/images/uploads/photo.webp)\n```",
        "![gif](/images/uploads/animation.gif)",
        "<img src=\"https://example.com/raw.jpg\">",
        "Plain text",
    ] {
        article.body_markdown = body.into();
        let plain = render::render_index(&SiteConfig::default(), &[article.clone()], "test");
        assert!(!plain.contains("class=\"home-thumbnail\""));
        assert!(!plain.contains("class=\"home-card-art-link\""));
        assert_eq!(plain.matches("href=\"/posts/illustrated/\"").count(), 2);
    }
}

#[test]
fn home_thumbnail_supports_dimensioned_editor_images_without_copying_html() {
    let mut article = post("editor-image", "Photo", false);
    article.body_markdown = r#"<img src="/images/uploads/editor.webp" alt="Photo" width="800" height="600" onerror="bad()">"#.into();
    let html = render::render_index(&SiteConfig::default(), &[article], "test");
    assert!(html.contains("class=\"home-thumbnail\""));
    assert!(html.contains("src=\"/images/uploads/editor.webp\""));
    assert!(!html.contains("onerror"));
}

fn dated_post(slug: &str, title: &str, date: &str) -> Post {
    let mut p = post(slug, title, false);
    p.front_matter.date = date.into();
    p
}

#[test]
fn archive_groups_posts_by_month_newest_first() {
    let html = render::render_archive(
        &SiteConfig::default(),
        &[
            dated_post("old", "Old", "2026-08-15"),
            dated_post("new", "New", "2026-10-02"),
            dated_post("mid", "Mid", "2026-10-01"),
            post("draft", "Draft", true),
        ],
        "test",
    );
    assert!(html.contains("文章归档"));
    assert!(!html.contains("/posts/draft/"));
    let oct = html.find("2026 年 10 月").unwrap();
    let aug = html.find("2026 年 8 月").unwrap();
    assert!(oct < aug, "newest month comes first");
    assert!(
        html.find("/posts/new/").unwrap() < html.find("/posts/mid/").unwrap(),
        "newest post comes first within a month"
    );
    assert!(html.contains("<time datetime=\"2026-10-02\">10-02</time>"));
}

#[test]
fn home_links_to_archive_when_posts_exist() {
    let html = render::render_index(
        &SiteConfig::default(),
        &[post("first", "First", false)],
        "test",
    );
    assert!(html.contains("href=\"/archive/\""));
    let empty = render::render_index(&SiteConfig::default(), &[], "test");
    assert!(empty.contains("href=\"/archive/\""));
}

#[test]
fn all_drafts_show_the_empty_home_without_an_archive_link() {
    let html = render::render_index(
        &SiteConfig::default(),
        &[
            post("one", "Private one", true),
            post("two", "Private two", true),
        ],
        "test",
    );
    assert!(html.contains("home-empty"));
    assert!(!html.contains("home-archive-link"));
    assert!(html.contains("/archive/"));
    assert!(!html.contains("/posts/one/"));
    assert!(!html.contains("Private two"));
}

#[test]
fn public_views_have_persistent_reading_columns_and_never_link_to_the_admin() {
    let site = SiteConfig::default();
    for html in [
        render::render_index(&site, &[], "test"),
        render::render_post(&site, &post("safe", "Post", false), "test"),
        render::render_posts(&site, &[], "test"),
        render::render_archive(&site, &[], "test"),
        render::render_shorts(&site, &[], "test"),
        render::render_404(&site, "test"),
    ] {
        for id in [
            "primary-nav",
            "reader-center",
            "reader-context",
            "reader-center-content",
            "reader-context-content",
        ] {
            assert!(html.contains(&format!("id=\"{id}\"")));
        }
        assert!(!html.contains("href=\"/admin"));
        assert!(!html.contains("写作后台"));
    }
}

#[test]
fn article_list_contains_all_published_titles_in_date_order_and_escapes_text() {
    let mut articles: Vec<_> = (0..68)
        .map(|i| post(&format!("article-{i:02}"), &format!("文章 {i}"), false))
        .collect();
    articles[0].front_matter.date = "2026-11-09".into();
    articles[0].front_matter.title = "<script>Title & text</script>".into();
    articles.push(post("private", "Private title", true));
    let home = render::render_index(&SiteConfig::default(), &articles, "test");
    assert_eq!(home.matches("post-card home-card").count(), 10);
    let html = render::render_posts(&SiteConfig::default(), &articles, "test");
    assert_eq!(html.matches("class=\"post-card blog-post\"").count(), 10);
    assert!(html.contains("href=\"/post/page/2/\""));
    assert!(html.contains("共 68 篇"));
    assert!(html.contains("href=\"/posts/article-67/\""));
    assert!(html.contains("&lt;script&gt;Title &amp; text&lt;/script&gt;"));
    assert!(!html.contains("Private title"));
    assert!(!html.contains("/posts/private/"));
    assert!(html.find("/posts/article-00/").unwrap() < html.find("/posts/article-67/").unwrap());
    assert!(html.contains("data-reader-nav=\"posts\" aria-current=\"page\""));
    assert!(!html.contains("/#posts"));
    assert_eq!(html.matches("<h1").count(), 1);
    let pages: Vec<_> = (1..=7)
        .map(|page| render::render_posts_page(&SiteConfig::default(), &articles, "test", page))
        .collect();
    assert_eq!(
        pages
            .iter()
            .map(|p| p.matches("class=\"post-card blog-post\"").count())
            .sum::<usize>(),
        68
    );
    for article in &articles[..68] {
        let target = format!("href=\"/posts/{}/\"", article.slug());
        assert_eq!(
            pages
                .iter()
                .map(|page| page.matches(&target).count())
                .sum::<usize>(),
            1
        );
    }
    assert_eq!(pages[6].matches("class=\"post-card blog-post\"").count(), 8);
    assert!(!pages[6].contains("id=\"post-list-next\""));
    let empty = render::render_posts(&SiteConfig::default(), &[], "test");
    assert!(empty.contains("还没有发布的文章"));
    assert!(!empty.contains("class=\"post-card blog-post\""));
}
