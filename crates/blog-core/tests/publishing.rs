use blog_core::{
    build_site, content,
    models::{FrontMatter, PostDraft, SiteConfig},
    render_preview,
};
use std::{fs, path::PathBuf};

fn temp() -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "cloudink-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&p).unwrap();
    p
}
fn draft(slug: &str, unpublished: bool) -> PostDraft {
    PostDraft {
        front_matter: FrontMatter {
            author: None,
            authors: None,
            title: "中文与数学".into(),
            date: "2026-10-01".into(),
            updated: None,
            slug: slug.into(),
            aliases: Vec::new(),
            description: "测试".into(),
            draft: unpublished,
        },
        body_markdown: "# 小节\n\n公式 $x^2$\n\n```rust\nlet x = 1;\n```".into(),
    }
}

// KaTeX stores CSS declarations in a HashMap; their order has no visual effect.
fn normalized_styles(html: &str) -> String {
    let mut parts = html.split("style=\"");
    let mut result = parts.next().unwrap().to_owned();
    for part in parts {
        let (style, rest) = part.split_once('"').unwrap();
        let mut declarations: Vec<_> = style.split(';').filter(|v| !v.is_empty()).collect();
        declarations.sort_unstable();
        result.push_str("style=\"");
        result.push_str(&declarations.join(";"));
        result.push('"');
        result.push_str(rest);
    }
    result
}

#[test]
fn drafts_are_absent_from_direct_urls_and_stale_output() {
    let p = temp();
    let input = p.join("content");
    let output = p.join("public");
    content::save_post(&input, &draft("visible", false)).unwrap();
    content::save_post(&input, &draft("private", false)).unwrap();
    build_site(&input, &output).unwrap();
    assert!(output.join("posts/private/index.html").exists());
    content::save_post(&input, &draft("private", true)).unwrap();
    build_site(&input, &output).unwrap();
    assert!(!output.join("posts/private").exists());
    assert!(!fs::read_to_string(output.join("index.html"))
        .unwrap()
        .contains("/posts/private/"));
    assert!(!fs::read_to_string(output.join("search_index.json"))
        .unwrap()
        .contains("private"));
    fs::remove_dir_all(p).unwrap();
}
#[test]
fn preview_matches_the_native_published_page() {
    let p = temp();
    let input = p.join("content");
    let output = p.join("public");
    let post = draft("match", false);
    content::save_post(&input, &post).unwrap();
    build_site(&input, &output).unwrap();
    let preview = normalized_styles(&render_preview(&SiteConfig::default(), &post).unwrap());
    let native =
        normalized_styles(&fs::read_to_string(output.join("posts/match/index.html")).unwrap());
    let offset = preview
        .bytes()
        .zip(native.bytes())
        .position(|(a, b)| a != b)
        .unwrap_or(preview.len().min(native.len()));
    assert!(
        preview == native,
        "preview differs near byte {offset}: {:?} / {:?}",
        preview.get(offset.saturating_sub(40)..(offset + 120).min(preview.len())),
        native.get(offset.saturating_sub(40)..(offset + 120).min(native.len()))
    );
    assert!(preview.contains("katex"));
    fs::remove_dir_all(p).unwrap();
}
#[test]
fn paths_cannot_escape_the_content_directory() {
    let p = temp();
    assert!(content::save_post(&p, &draft("../escape", false)).is_err());
    assert!(content::load_post_by_slug(&p, "../escape").is_err());
    assert!(content::delete_post(&p, "../escape").is_err());
    fs::remove_dir_all(p).unwrap();
}
#[test]
fn a_fork_does_not_inherit_identity_or_analytics() {
    let mut config = SiteConfig::default();
    config.author = "Reader".into();
    let html = render_preview(&config, &draft("fork", false)).unwrap();
    assert!(html.contains("Reader built this website using Rust."));
    assert!(!html.contains("clarity.ms"));
    config.footer = Some("Reader & <friends>".into());
    config.clarity_id = Some("reader123".into());
    let html = render_preview(&config, &draft("fork", false)).unwrap();
    assert!(html.contains("Reader &amp; &lt;friends&gt;"));
    assert!(html.contains("reader123"));
    config.clarity_id = Some("invalid\"<script>".into());
    assert!(!render_preview(&config, &draft("fork", false))
        .unwrap()
        .contains("clarity.ms"));
}

#[test]
fn a_new_blog_about_page_uses_the_shared_site_template() {
    let p = temp();
    let input = p.join("content");
    let output = p.join("public");
    fs::create_dir_all(&input).unwrap();
    fs::write(
        input.join("about.md"),
        "+++\ntitle = \"About\"\ndescription = \"\"\n+++\n\nReader",
    )
    .unwrap();
    build_site(&input, &output).unwrap();
    let html = fs::read_to_string(output.join("about/index.html")).unwrap();
    assert!(html.contains("<html"));
    assert!(html.contains("site-header"));
    assert!(html.contains("Reader"));
    fs::remove_dir_all(p).unwrap();
}

#[test]
fn browser_release_matches_native_pages_and_excludes_drafts() {
    let p = temp();
    let input = p.join("content");
    let output = p.join("public");
    content::save_post(&input, &draft("visible", false)).unwrap();
    content::save_post(&input, &draft("private", true)).unwrap();
    let about = "+++\ntitle = \"About\"\n+++\n\nShared $x^2$";
    fs::write(input.join("about.md"), about).unwrap();
    build_site(&input, &output).unwrap();
    let bundle = serde_json::json!({"schema_version":1,"id":"release","created_at":"2026-10-01T00:00:00Z","site":SiteConfig::default(),"markdown_posts":{
        "visible":fs::read_to_string(input.join("posts/visible.md")).unwrap(),
        "private":fs::read_to_string(input.join("posts/private.md")).unwrap()
    },"about_markdown":about});
    let files = blog_core::bundle::render_release(&bundle.to_string()).unwrap();
    for name in [
        "index.html",
        "404.html",
        "about/index.html",
        "archive/index.html",
        "post/index.html",
        "posts/visible/index.html",
        "search_index.json",
        "site.json",
        "client.js",
        "styles.css",
        "favicon.svg",
    ] {
        assert_eq!(
            normalized_styles(&files[name]),
            normalized_styles(&fs::read_to_string(output.join(name)).unwrap()),
            "{name}"
        );
    }
    assert!(!files.contains_key("posts/private/index.html"));
    assert!(!files["post/index.html"].contains("/posts/private/"));
    assert!(!files["search_index.json"].contains("private"));
    let mut invalid = bundle;
    invalid["markdown_posts"]["visible"] = invalid["markdown_posts"]["private"].clone();
    assert!(blog_core::bundle::render_release(&invalid.to_string()).is_err());
    fs::remove_dir_all(p).unwrap();
}

#[test]
fn former_addresses_survive_originals_and_are_not_inherited_by_new_imports() {
    let p = temp();
    let mut renamed = draft("new-address", false);
    renamed.front_matter.aliases = vec!["old-address".into(), "older-address".into()];
    let path = content::save_post(&p, &renamed).unwrap();
    let raw = fs::read_to_string(path).unwrap();
    let parsed = content::parse_post(&raw).unwrap();
    assert_eq!(parsed.front_matter.aliases, renamed.front_matter.aliases);
    let imported =
        blog_core::import::import_markdown(&raw, "article.md", "2026-10-01", "fresh-import")
            .unwrap();
    assert!(imported.front_matter.aliases.is_empty());
    let legacy = toml::to_string(&draft("legacy", true).front_matter).unwrap();
    assert!(!legacy.contains("aliases"));
    fs::remove_dir_all(p).unwrap();
}

#[test]
fn rss_discovery_escapes_the_site_title() {
    let config = SiteConfig {
        title: r#"Notes "from home" & <garden>"#.into(),
        ..SiteConfig::default()
    };
    let html = blog_core::render::render_index(&config, &[], "test");
    let title = "Notes &quot;from home&quot; &amp; &lt;garden&gt;";
    assert!(html.contains(&format!("title=\"{title}\" href=\"/feed.xml\"")));
}

#[test]
fn template_version_tracks_renderer_not_private_content() {
    let p = temp();
    let input = p.join("content");
    let output = p.join("public");
    content::save_post(&input, &draft("first", false)).unwrap();
    build_site(&input, &output).unwrap();
    let native: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(output.join("site.json")).unwrap()).unwrap();
    let version = blog_core::template_version();
    assert_eq!(version.len(), 64);
    assert!(version.bytes().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(native["template_version"], version);
    let mut release = serde_json::json!({
        "schema_version": 1, "id": "release-one", "created_at": "2026-10-01T00:00:00Z",
        "site": SiteConfig::default(), "markdown_posts": {}
    });
    for id in ["release-one", "release-two"] {
        release["id"] = id.into();
        release["site"]["title"] = format!("Site {id}").into();
        let files = blog_core::bundle::render_release(&release.to_string()).unwrap();
        for name in ["site.json", "_release.json"] {
            let metadata: serde_json::Value = serde_json::from_str(&files[name]).unwrap();
            assert_eq!(metadata["template_version"], version);
        }
    }
    content::save_post(&input, &draft("private", true)).unwrap();
    build_site(&input, &output).unwrap();
    let after: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(output.join("site.json")).unwrap()).unwrap();
    assert_eq!(after["template_version"], native["template_version"]);
    fs::remove_dir_all(p).unwrap();
}

#[test]
fn selective_release_pages_match_full_render_and_omit_unaffected_pages() {
    let source =
        "+++\ntitle = \"Selected\"\nslug = \"selected\"\ndate = \"2026-11-06\"\n+++\n\nA **post**.";
    let mut release = serde_json::json!({
        "schema_version": 1, "id": "render-selection", "created_at": "2026-11-06",
        "site": {"title": "Blog", "subtitle": "", "author": "Author", "description": ""},
        "markdown_posts": {"selected": source}
    });
    let full = blog_core::bundle::render_release(&release.to_string()).unwrap();
    release["render_paths"] = serde_json::json!(["post/index.html", "_release.json"]);
    let listing = blog_core::bundle::render_release(&release.to_string()).unwrap();
    assert_eq!(listing.len(), 2);
    assert_eq!(listing["post/index.html"], full["post/index.html"]);
    assert!(listing["post/index.html"].contains("/posts/selected/"));
    release["render_paths"] = serde_json::json!(["post/page/2/index.html"]);
    assert!(blog_core::bundle::render_release(&release.to_string()).is_err());
    release["render_paths"] = serde_json::json!(["posts/selected/index.html", "_release.json"]);
    let selected = blog_core::bundle::render_release(&release.to_string()).unwrap();
    assert_eq!(selected.len(), 2);
    for (path, html) in &selected {
        assert_eq!(Some(html), full.get(path));
    }
    release["render_paths"] = serde_json::json!(["_release.json"]);
    release["markdown_posts"]["selected"] =
        serde_json::json!("intentionally not parsed for marker-only render");
    let marker = blog_core::bundle::render_release(&release.to_string()).unwrap();
    assert_eq!(marker.len(), 1);
    release["render_paths"] = serde_json::json!(["../private"]);
    assert!(blog_core::bundle::render_release(&release.to_string()).is_err());
}

#[test]
fn article_batch_pages_match_native_output_and_remove_obsolete_batches() {
    let p = temp();
    let input = p.join("content");
    let output = p.join("public");
    let mut sources = serde_json::Map::new();
    for i in 0..21 {
        let slug = format!("batch-{i:02}");
        let path = content::save_post(&input, &draft(&slug, false)).unwrap();
        sources.insert(slug, fs::read_to_string(path).unwrap().into());
    }
    build_site(&input, &output).unwrap();
    let release = serde_json::json!({"schema_version":1,"id":"batches","created_at":"2026-11-09","site":SiteConfig::default(),"markdown_posts":sources});
    let files = blog_core::bundle::render_release(&release.to_string()).unwrap();
    for path in [
        "post/index.html",
        "post/page/2/index.html",
        "post/page/3/index.html",
    ] {
        assert_eq!(files[path], fs::read_to_string(output.join(path)).unwrap());
    }
    content::save_post(&input, &draft("batch-20", true)).unwrap();
    build_site(&input, &output).unwrap();
    assert!(!output.join("post/page/3").exists());
    fs::remove_dir_all(p).unwrap();
}

#[test]
fn author_pages_use_published_bylines_and_keep_filtered_pagination() {
    let p = temp();
    let input = p.join("content");
    let output = p.join("public");
    let author = "合作者 & <友人>";
    let id = blake3::hash(author.as_bytes()).to_hex();
    let id = &id[..32];
    let mut posts = serde_json::Map::new();
    for i in 0..=11 {
        let slug = format!("article-{i:02}");
        let mut post = draft(&slug, false);
        post.front_matter.author = (i > 0).then(|| format!(" {author} "));
        post.body_markdown = "文章正文".into();
        let path = content::save_post(&input, &post).unwrap();
        posts.insert(slug, fs::read_to_string(path).unwrap().into());
    }
    fs::create_dir_all(input.join("shorts")).unwrap();
    let mut shorts = serde_json::Map::new();
    for i in 0..=5 {
        let slug = format!("note-{i}");
        let byline = match i {
            0 => String::new(),
            5 => "author = '未发布作者'\ndraft = true\n".to_owned(),
            _ => format!("author = ' {author} '\n"),
        };
        let source = format!(
            "+++\nslug = '{slug}'\ndate = '2026-11-0{} 14:30'\n{byline}+++\n\n短记 {i} 正文。",
            i + 1,
        );
        fs::write(input.join("shorts").join(format!("{slug}.md")), &source).unwrap();
        shorts.insert(slug, source.into());
    }
    let mut release = serde_json::json!({
        "schema_version": 1, "id": "bylines", "created_at": "2026-11-30",
        "site": SiteConfig::default(), "markdown_posts": posts, "markdown_shorts": shorts
    });
    build_site(&input, &output).unwrap();
    let files = blog_core::bundle::render_release(&release.to_string()).unwrap();
    let filtered = format!("shorts/author/{id}/");
    let shorts_first = format!("{filtered}index.html");
    let shorts_second = format!("{filtered}page/2/index.html");
    let post_second = format!("post/author/{id}/page/2/index.html");
    for path in [
        "post/catalog.json",
        "shorts/index.html",
        &shorts_first,
        &shorts_second,
        &post_second,
    ] {
        assert_eq!(files[path], fs::read_to_string(output.join(path)).unwrap());
    }
    let all = &files["shorts/index.html"];
    assert!(all.contains(r#"class="author-filters" aria-label="来自于"><span>来自于</span>"#));
    assert!(all.contains("合作者 &amp; &lt;友人&gt;"));
    assert!(all.contains("Your Name"));
    assert!(all.contains(&format!(r#"class="short-byline" href="/{filtered}""#)));
    let first = &files[&shorts_first];
    assert!(first.contains("data-shorts-total=\"4\""));
    assert!(first.contains(&format!("href=\"/{filtered}page/2/\"")));
    assert!(!first.contains("短记 0 正文"));
    assert!(files[&shorts_second].contains("短记 1 正文"));
    assert!(!files[&shorts_second].contains("2026-11-01"));
    assert!(files[&post_second].contains("/posts/article-01/"));
    assert!(!files[&post_second].contains("/posts/article-00/"));
    assert!(!files.values().any(|page| page.contains("未发布作者")));
    let article = &files["posts/article-01/index.html"];
    assert!(article.contains(r#"<meta name="author" content="合作者 &amp; &lt;友人&gt;">"#));
    assert!(article.contains(&format!("href=\"/post/author/{id}/\"")));

    release["render_paths"] = serde_json::json!([shorts_second, post_second, "post/catalog.json"]);
    let selected = blog_core::bundle::render_release(&release.to_string()).unwrap();
    assert_eq!(selected.len(), 3);
    for (path, html) in selected {
        assert_eq!(html, files[&path]);
    }
    fs::remove_file(input.join("shorts/note-4.md")).unwrap();
    build_site(&input, &output).unwrap();
    assert!(!output.join(&shorts_second).exists());
    for number in 1..=3 {
        fs::remove_file(input.join(format!("shorts/note-{number}.md"))).unwrap();
    }
    build_site(&input, &output).unwrap();
    assert!(!output.join(&shorts_first).exists());
    fs::remove_dir_all(p).unwrap();
}

#[test]
fn shared_bylines_and_public_author_catalogs_only_describe_published_content() {
    let release = serde_json::json!({
        "schema_version": 1,
        "id": "coauthors",
        "created_at": "2026-11-30",
        "site": {
            "title": "Blog", "subtitle": "", "description": "", "author": "站点作者",
            "authorAvatars": {"林舟": "uploads/lin.webp", "许禾": "uploads/xu.png"}
        },
        "markdown_posts": {
            "article": "+++\ntitle = '合写文章'\nslug = 'article'\ndate = '2026-11-30'\nauthors = ['林舟', '许禾']\n+++\n\n共同写作",
            "private-post": "+++\ntitle = '未发布文章'\nslug = 'private-post'\ndate = '2026-12-01'\nauthor = '未发布'\ndraft = true\n+++\n\n私有文章"
        },
        "markdown_shorts": {
            "shared": "+++\nslug = 'shared'\ndate = '2026-11-30 12:00'\nauthors = [' 林舟 ', '许禾', '林舟']\n+++\n\n共同撰写的短记正文",
            "legacy": "+++\nslug = 'legacy'\ndate = '2026-11-29 12:00'\nauthor = '旧署名'\n+++\n\n旧短记",
            "draft": "+++\nslug = 'draft'\ndate = '2026-12-01 12:00'\nauthors = ['未发布']\ndraft = true\n+++\n\n私有短记"
        }
    });
    let files = blog_core::bundle::render_release(&release.to_string()).unwrap();
    let catalog: serde_json::Value = serde_json::from_str(&files["shorts/catalog.json"]).unwrap();
    let ids = ["林舟", "许禾", "旧署名"]
        .map(|author| blake3::hash(author.as_bytes()).to_hex()[..32].to_owned());
    assert_eq!(
        catalog["notes"],
        serde_json::json!([
            ["shared", "2026-11-30 12:00", [&ids[0], &ids[1]]],
            ["legacy", "2026-11-29 12:00", [&ids[2]]]
        ])
    );
    assert!(!files["shorts/catalog.json"].contains("短记正文"));
    let shorts = &files["shorts/index.html"];
    assert!(shorts.contains(&format!(
        "data-shorts-revision=\"{}\"",
        catalog["revision"].as_str().unwrap()
    )));
    assert!(shorts.contains("data-shorts-filter"));
    assert!(!shorts.contains(">全部</a>"));
    assert!(shorts.contains("/images/uploads/lin.webp"));
    assert!(shorts.contains("/images/uploads/xu.png"));
    let posts_catalog: serde_json::Value =
        serde_json::from_str(&files["post/catalog.json"]).unwrap();
    assert_eq!(
        posts_catalog["posts"],
        serde_json::json!([["article", "2026-11-30", [&ids[0], &ids[1]]]])
    );
    assert!(!files["post/catalog.json"].contains("共同写作"));
    let posts = &files["post/index.html"];
    assert!(posts.contains(&format!(
        "data-post-revision=\"{}\"",
        posts_catalog["revision"].as_str().unwrap()
    )));
    assert!(posts.contains("data-post-filter"));
    assert!(!posts.contains(">全部</a>"));
    for id in &ids[..2] {
        let short_path = format!("shorts/author/{id}/index.html");
        assert_eq!(files[&short_path].matches(r#"id="note:shared""#).count(), 1);
        let post_path = format!("post/author/{id}/index.html");
        assert!(files[&post_path].contains("/posts/article/"));
    }
    assert!(files["posts/article/index.html"].contains(r#"name="author" content="林舟、许禾""#));
}
