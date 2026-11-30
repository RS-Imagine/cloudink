use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn content_authors<'a>(
    authors: Option<&'a [String]>,
    author: Option<&'a str>,
    site_author: &'a str,
) -> Vec<&'a str> {
    let mut names = Vec::new();
    let mut add = |value: &'a str| {
        let name = value.trim();
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    };
    if let Some(authors) = authors {
        for name in authors {
            add(name);
        }
    } else if let Some(author) = author {
        add(author);
    }
    if names.is_empty() {
        names.push(site_author.trim());
    }
    names
}

// ---------------------------------------------------------------------------
// Site configuration
// ---------------------------------------------------------------------------

/// Top-level site configuration loaded from `content/site.toml`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SiteConfig {
    pub title: String,
    /// Optional large display title for the hero section.
    #[serde(rename = "bigTitle", default)]
    pub big_title: Option<String>,
    pub subtitle: String,
    pub author: String,
    #[serde(
        rename = "authorAvatars",
        default,
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub author_avatars: BTreeMap<String, String>,
    pub description: String,
    #[serde(default)]
    pub footer: Option<String>,
    #[serde(rename = "clarityId", default)]
    pub clarity_id: Option<String>,
    /// About page Markdown; an empty value disables its navigation entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// Optional author palette; absent or unsupported values use the Ink default.
    #[serde(
        rename = "themePalette",
        alias = "theme_palette",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub theme_palette: Option<String>,
    /// Reading typography; legacy settings default to the original serif family.
    #[serde(
        rename = "readingFont",
        alias = "reading_font",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub reading_font: Option<String>,
    /// Content-addressed uploaded site icon; absent values use the project icon.
    #[serde(rename = "siteIcon", default, skip_serializing_if = "Option::is_none")]
    pub site_icon: Option<String>,
    /// Byte size of the original uploaded site icon, used to choose derived icon for large bitmaps.
    #[serde(
        rename = "siteIconSize",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub site_icon_size: Option<u64>,
    /// Optional home decoration: absent/empty hides it; "default" uses bundled art.
    #[serde(
        rename = "homeIllustration",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub home_illustration: Option<String>,
}

impl Default for SiteConfig {
    fn default() -> Self {
        Self {
            title: "CloudInk".to_string(),
            big_title: None,
            subtitle: "Rust, Markdown, and Cloudflare Workers".to_string(),
            author: "Your Name".to_string(),
            author_avatars: BTreeMap::new(),
            description: "A personal blog built from Markdown content.".to_string(),
            footer: None,
            clarity_id: None,
            about: None,
            theme_palette: None,
            reading_font: None,
            site_icon: None,
            site_icon_size: None,
            home_illustration: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Post data model
// ---------------------------------------------------------------------------

/// Structured metadata parsed from a post's TOML front matter block.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FrontMatter {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authors: Option<Vec<String>>,
    /// Original publication date in `YYYY-MM-DD` format.
    pub date: String,
    /// Last updated date, if different from `date`.
    #[serde(default)]
    pub updated: Option<String>,
    pub slug: String,
    /// Former article addresses, retained for redirects and Markdown backups.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub draft: bool,
}

/// A fully parsed and rendered blog post.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Post {
    pub front_matter: FrontMatter,
    /// Raw Markdown source, preserved for the admin editor.
    pub body_markdown: String,
    /// Rendered HTML body (KaTeX math + highlight.js ready).
    pub body_html: String,
    /// Plain-text version of the body used for search indexing.
    pub body_plain_text: String,
}

impl Post {
    pub fn authors<'a>(&'a self, config: &'a SiteConfig) -> Vec<&'a str> {
        content_authors(
            self.front_matter.authors.as_deref(),
            self.front_matter.author.as_deref(),
            &config.author,
        )
    }

    pub fn title(&self) -> &str {
        &self.front_matter.title
    }

    pub fn slug(&self) -> &str {
        &self.front_matter.slug
    }

    pub fn date(&self) -> &str {
        &self.front_matter.date
    }

    pub fn updated(&self) -> Option<&str> {
        self.front_matter.updated.as_deref()
    }

    pub fn description(&self) -> &str {
        &self.front_matter.description
    }

    pub fn draft(&self) -> bool {
        self.front_matter.draft
    }
}

/// Input type used when creating or updating a post via the admin UI.
///
/// Embeds [`FrontMatter`] directly to avoid duplicating its fields and
/// eliminates the clone-per-field pattern that was previously required in
/// `save_post`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PostDraft {
    /// All structured metadata for this post.
    #[serde(flatten)]
    pub front_matter: FrontMatter,
    /// Raw Markdown content of the post body.
    pub body_markdown: String,
}

// ---------------------------------------------------------------------------
// Short data model ("短记": lightweight timestamped notes)
// ---------------------------------------------------------------------------

/// Front matter for a short note. Lighter than [`FrontMatter`]: no title or
/// description. The `date` is precise to the minute (`YYYY-MM-DD HH:MM`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ShortFrontMatter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authors: Option<Vec<String>>,
    /// Publication time, `YYYY-MM-DD HH:MM` (24-hour). Minute precision is
    /// required: several shorts may share a day, and sorting relies on it.
    pub date: String,
    pub slug: String,
    /// Former short addresses, retained for redirects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub draft: bool,
}

/// A fully parsed and rendered short note.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Short {
    pub front_matter: ShortFrontMatter,
    /// Raw Markdown source, preserved for the admin editor.
    pub body_markdown: String,
    /// Rendered HTML body (same Markdown pipeline as posts).
    pub body_html: String,
    /// Plain-text version of the body used for search indexing.
    pub body_plain_text: String,
}

impl Short {
    pub fn authors<'a>(&'a self, config: &'a SiteConfig) -> Vec<&'a str> {
        content_authors(
            self.front_matter.authors.as_deref(),
            self.front_matter.author.as_deref(),
            &config.author,
        )
    }

    pub fn slug(&self) -> &str {
        &self.front_matter.slug
    }

    pub fn date(&self) -> &str {
        &self.front_matter.date
    }

    pub fn draft(&self) -> bool {
        self.front_matter.draft
    }
}

/// Input type used when creating or updating a short via the admin UI.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ShortDraft {
    /// All structured metadata for this short.
    #[serde(flatten)]
    pub front_matter: ShortFrontMatter,
    /// Raw Markdown content of the short body.
    pub body_markdown: String,
}

// ---------------------------------------------------------------------------
// Page data model (e.g. about.md)
// ---------------------------------------------------------------------------

/// Front matter for a standalone page (no date or draft status).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PageFrontMatter {
    pub title: String,
    #[serde(default)]
    pub description: String,
}

/// A standalone content page (e.g. `about.md`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Page {
    pub front_matter: PageFrontMatter,
    pub body_markdown: String,
    pub body_html: String,
}
