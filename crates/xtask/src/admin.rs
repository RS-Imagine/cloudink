use crate::bundle::{Bundler, Source, gzip_size};
use crate::vendor::{hex, sha256};
use anyhow::Result;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

const APP_EXTERNAL: &[&str] = &[
    "/blog_wasm.js",
    "/image-maintenance.js",
    "/home-illustration.js",
    "/post-address.js",
    "/publication.js",
    "/backup.js",
    "/shorts.js",
    "/images.js",
    "/editor-tools.js",
    "/markdown-import.js",
    "/preview.js",
    "/image-upload.js",
];

const JS_ENTRIES: &[(&str, &[&str])] = &[
    ("app", APP_EXTERNAL),
    (
        "preview.worker",
        &["/blog_wasm.js", "/preview-highlight.js"],
    ),
    ("image.worker", &[]),
    ("image-maintenance", &[]),
    ("home-illustration", &[]),
    ("post-address", &[]),
    ("publication", &[]),
    ("backup", &[]),
    ("shorts", &[]),
    ("images", &["/image-maintenance.js"]),
    ("editor-tools", &[]),
    ("markdown-import", &[]),
    ("preview", &[]),
    ("image-upload", &[]),
];

const STYLES: &[(&str, bool)] = &[
    ("assets/design-tokens.css", false),
    ("cloud-admin/ui/style.css", true),
    ("assets/design-foundation.css", false),
    ("assets/motion.css", true),
    ("cloud-admin/ui/studio.css", true),
    ("cloud-admin/ui/workflows.css", true),
    ("cloud-admin/ui/images.css", true),
    ("assets/mobile.css", true),
    ("assets/expressive.css", true),
    ("cloud-admin/ui/prism.css", true),
];

pub fn build(root: &Path, worker_assets: &Path, output: &Path, bundler: &Bundler) -> Result<()> {
    let mut routes = [
        "/preview-highlight.js",
        "/style.css",
        "/admin-theme.js",
        "/writing-illustration.svg",
        "/editorial-botanical.webp",
    ]
    .map(str::to_owned)
    .to_vec();
    for (name, external) in JS_ENTRIES {
        let entry = format!("ui/{name}.js");
        let file = format!("{name}.js");
        bundler.js(
            "cloud-admin",
            Source::File(&entry),
            &output.join(&file),
            "esm",
            external,
        )?;
        routes.push(format!("/{file}"));
    }
    bundler.js(
        "cloud-admin",
        Source::Inline {
            body: "export { default } from 'highlight.js/lib/common';",
            name: "preview-highlight.js",
        },
        &output.join("preview-highlight.js"),
        "esm",
        &[],
    )?;
    fs::copy(root.join("assets/theme.js"), output.join("admin-theme.js"))?;
    fs::copy(
        root.join("assets/writing-illustration.svg"),
        output.join("writing-illustration.svg"),
    )?;
    let style = stylesheet(root, bundler)?;
    let app = fs::read(output.join("app.js"))?;
    let shell = cache_busted_shell(
        &fs::read_to_string(root.join("cloud-admin/ui/index.html"))?,
        &style,
        &app,
    );
    fs::write(output.join("style.css"), style)?;
    let admin = output.join("__cloudink-admin");
    fs::create_dir_all(&admin)?;
    fs::write(admin.join("index.html"), shell)?;
    fs::write(
        worker_assets.join("editor-routes.rs"),
        format!("const EDITOR_ROUTES: &[&str] = &{routes:?};\n"),
    )?;
    println!("Bundled editor assets.");
    Ok(())
}

pub fn write_versions(root: &Path, path: &Path) -> Result<()> {
    let response = response_version(root)?;
    let generation = generation_version(root)?;
    let versions = format!(
        "pub const RESPONSE_VERSION: &str = {response:?};\n\
         pub const GENERATION_VERSION: &str = {generation:?};\n"
    );
    if !fs::read_to_string(path).is_ok_and(|current| current == versions) {
        fs::write(path, versions)?;
    }
    Ok(())
}

fn cache_busted_shell(html: &str, style: &str, app: &[u8]) -> String {
    let style_version = sha256(style.as_bytes());
    let app_version = sha256(app);
    html.replacen(
        "href=\"/style.css\"",
        &format!("href=\"/style.css?v={style_version}\""),
        1,
    )
    .replacen(
        "src=\"/app.js\"",
        &format!("src=\"/app.js?v={app_version}\""),
        1,
    )
}

fn stylesheet(root: &Path, bundler: &Bundler) -> Result<String> {
    let mut styles = Vec::new();
    for (file, minify) in STYLES {
        let source = fs::read_to_string(root.join(file))?;
        let style = if *minify {
            bundler.css(&source, "es2022")?
        } else {
            source
        };
        let relative = file
            .strip_prefix("cloud-admin/")
            .map_or_else(|| format!("../{file}"), str::to_owned);
        println!(
            "{}",
            json!({ "stylesheet": relative, "gzip": gzip_size(style.as_bytes())? })
        );
        styles.push(style);
    }
    let output = styles.join("\n");
    println!(
        "{}",
        json!({ "adminStylesheetGzip": gzip_size(output.as_bytes())? })
    );
    Ok(output)
}

fn response_version(root: &Path) -> Result<String> {
    let source = root.join("crates/worker/src");
    let mut files = fs::read_dir(&source)?.collect::<std::io::Result<Vec<_>>>()?;
    files.sort_by_key(|entry| entry.file_name());
    let mut digest = Sha256::new();
    for file in files {
        if file.path().extension().is_some_and(|ext| ext == "rs") {
            let name = file.file_name();
            let name = name.to_string_lossy();
            digest.update(format!("../crates/worker/src/{name}"));
            digest.update(fs::read(file.path())?);
        }
    }
    for file in ["crates/worker/Cargo.toml", "crates/worker/Cargo.lock"] {
        digest.update(format!("../{file}"));
        digest.update(fs::read(root.join(file))?);
    }
    Ok(hex(&digest.finalize()))
}

fn generation_version(root: &Path) -> Result<String> {
    let mut digest = Sha256::new();
    for name in [
        "page_rendering.rs",
        "html_rewriter.rs",
        "image.rs",
        "image_header.rs",
        "media.rs",
    ] {
        let path = format!("crates/worker/src/{name}");
        digest.update(format!("../{path}"));
        digest.update(fs::read(root.join(path))?);
    }
    Ok(hex(&digest.finalize()))
}
