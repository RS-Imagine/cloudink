use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::read::GzDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256, Sha512};
use std::collections::BTreeMap;
use std::env;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

#[derive(Deserialize)]
struct Archive {
    url: String,
    integrity: String,
}

#[derive(Deserialize)]
struct Catalog {
    packages: BTreeMap<String, Archive>,
    esbuild: BTreeMap<String, Archive>,
    wasm_pack: BTreeMap<String, Archive>,
}

pub struct Tools {
    pub esbuild: PathBuf,
    pub vendor: PathBuf,
}

pub fn prepare(work: &Path) -> Result<Tools> {
    let lock: Catalog = serde_json::from_str(include_str!("../vendor-lock.json"))?;
    let vendor = work.join("vendor");
    let modules = vendor.join("node_modules");
    let target = platform()?;
    let esbuild = lock
        .esbuild
        .get(&target)
        .context("missing esbuild archive")?;
    let esbuild_dir = vendor.join("esbuild").join(&target);
    thread::scope(|scope| {
        let binary = scope.spawn(|| populate(esbuild, &esbuild_dir, "package"));
        let packages: Vec<_> = lock
            .packages
            .into_iter()
            .map(|(name, archive)| {
                let target = modules.join(name);
                scope.spawn(move || populate(&archive, &target, "package"))
            })
            .collect();
        for download in packages.into_iter().chain([binary]) {
            download
                .join()
                .map_err(|_| anyhow::anyhow!("vendor download panicked"))??;
        }
        Ok::<_, anyhow::Error>(())
    })?;
    let esbuild = esbuild_dir.join(if cfg!(windows) {
        "esbuild.exe"
    } else {
        "bin/esbuild"
    });

    Ok(Tools { esbuild, vendor })
}

pub fn wasm_pack(work: &Path) -> Result<PathBuf> {
    let lock: Catalog = serde_json::from_str(include_str!("../vendor-lock.json"))?;
    let target = platform()?;
    let wasm = lock
        .wasm_pack
        .get(&target)
        .context("missing wasm-pack archive")?;
    let wasm_dir = work.join("vendor/wasm-pack").join(&target);
    let root = wasm
        .url
        .rsplit('/')
        .next()
        .and_then(|name| name.strip_suffix(".tar.gz"))
        .context("invalid wasm-pack archive name")?;
    populate(wasm, &wasm_dir, root)?;
    Ok(wasm_dir.join(format!("wasm-pack{}", env::consts::EXE_SUFFIX)))
}

fn platform() -> Result<String> {
    let platform = match env::consts::OS {
        "linux" => "linux",
        "macos" => "darwin",
        "windows" => "win32",
        other => bail!("Unsupported CloudInk build platform {other}"),
    };
    let arch = match env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => bail!("Unsupported CloudInk build CPU {other}"),
    };
    Ok(format!("{platform}-{arch}"))
}

fn populate(archive: &Archive, target: &Path, root: &str) -> Result<()> {
    let marker = ".integrity";
    if fs::read_to_string(target.join(marker)).is_ok_and(|value| value == archive.integrity) {
        return Ok(());
    }
    let parent = target.parent().context("missing build cache directory")?;
    fs::create_dir_all(parent)?;
    let temporary = tempfile::tempdir_in(parent)?;
    eprintln!("Fetching {}", archive.url);
    let download = temporary.path().join("package.tar.gz");
    crate::run(
        Command::new("curl")
            .args([
                "--disable",
                "--fail",
                "--silent",
                "--show-error",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--max-time",
                "120",
                "--output",
            ])
            .arg(&download)
            .arg(&archive.url),
    )?;
    let bytes = fs::read(download)?;
    ensure!(
        matches_integrity(&bytes, &archive.integrity),
        "Checksum mismatch for {}",
        archive.url
    );
    tar::Archive::new(GzDecoder::new(bytes.as_slice())).unpack(temporary.path())?;
    let unpacked = temporary.path().join(root);
    fs::write(unpacked.join(marker), &archive.integrity)?;
    if target.exists() {
        fs::remove_dir_all(target)?;
    }
    fs::rename(unpacked, target).with_context(|| format!("install {}", target.display()))
}

fn matches_integrity(bytes: &[u8], expected: &str) -> bool {
    if let Some(expected) = expected.strip_prefix("sha512-") {
        return STANDARD.encode(Sha512::digest(bytes)) == expected;
    }
    if let Some(expected) = expected.strip_prefix("sha256:") {
        return sha256(bytes) == expected;
    }
    false
}

pub fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(out, "{byte:02x}").expect("writing to String cannot fail");
    }
    out
}
