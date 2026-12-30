//! Explicit self-update for the installed native messaging host.

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, anyhow, bail};
use sha2::{Digest, Sha256};
use tracing::info;

use crate::cli::CLI_VERSION;
use crate::install;
use crate::install::manifest;

const REPO: &str = "MuntasirSZN/kdeconnect-browser-reborn";
const CHECKSUMS: &str = "SHA256SUMS";

/// Check the latest GitHub release and replace the stable installed host binary.
pub(crate) fn update() -> Result<()> {
    let dest = install::managed_host_path(install::is_root())?;
    update_at(&dest)
}

fn asset_name(os: &str, arch: &str) -> Option<String> {
    let target = match (os, arch) {
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        ("windows", "aarch64") => "aarch64-pc-windows-msvc",
        _ => return None,
    };
    Some(format!("kdeconnect-browser-reborn-{target}"))
}

fn parse_version(version: &str) -> Option<(u64, u64, u64)> {
    let version = version.strip_prefix('v').unwrap_or(version);
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn is_newer(current: &str, latest: &str) -> Option<bool> {
    let current = parse_version(current)?;
    let latest = parse_version(latest)?;
    Some(latest > current)
}

fn latest_tag_from_url(url: &str) -> Option<String> {
    let rest = url.trim().split_once("/releases/tag/")?.1;
    let tag = rest.split(['/', '?', '#']).next()?;
    (!tag.is_empty()).then(|| tag.to_owned())
}

fn is_sha256_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn checksum_for(sums: &str, asset: &str) -> Option<String> {
    for line in sums.lines() {
        let mut fields = line.split_whitespace();
        let Some(digest) = fields.next() else {
            continue;
        };
        let Some(name) = fields.next() else {
            continue;
        };
        let name = name.strip_prefix('*').unwrap_or(name);
        if name == asset {
            return is_sha256_digest(digest).then(|| digest.to_ascii_lowercase());
        }
    }
    None
}

fn verify_sha256(path: &Path, expected: &str) -> Result<()> {
    if !is_sha256_digest(expected) {
        bail!("invalid SHA-256 digest for {}", path.display());
    }
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let digest = Sha256::digest(&bytes);
    let mut actual = String::with_capacity(64);
    for byte in digest {
        write!(&mut actual, "{byte:02x}").expect("writing to String cannot fail");
    }
    let expected = expected.to_ascii_lowercase();
    if actual != expected {
        bail!(
            "checksum mismatch for {}: expected {expected}, got {actual}",
            path.display()
        );
    }
    Ok(())
}

fn latest_tag() -> Result<String> {
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let latest_url = format!("https://github.com/{REPO}/releases/latest");
    let output = Command::new("curl")
        .args([
            "-fsSLI",
            "--proto",
            "=https",
            "--tlsv1.2",
            "-o",
            null,
            "-w",
            "%{url_effective}",
            &latest_url,
        ])
        .output()
        .context("run curl (is curl installed?)")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("check latest release failed: {}", stderr.trim());
    }
    let url = String::from_utf8_lossy(&output.stdout);
    latest_tag_from_url(&url)
        .ok_or_else(|| anyhow!("could not determine latest release tag from {}", url.trim()))
}

fn download(url: &str, destination: &Path) -> Result<()> {
    let output = Command::new("curl")
        .args(["-fsSL", "--proto", "=https", "--tlsv1.2", "-o"])
        .arg(destination)
        .arg(url)
        .output()
        .context("run curl (is curl installed?)")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("download failed ({url}): {}", stderr.trim());
    }
    Ok(())
}

fn update_at(dest: &Path) -> Result<()> {
    if !dest.is_file() {
        bail!("no installed host at {}", dest.display());
    }
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    let asset =
        asset_name(os, arch).ok_or_else(|| anyhow!("unsupported platform: {os} / {arch}"))?;
    let tag = latest_tag()?;
    match is_newer(CLI_VERSION, &tag) {
        Some(true) => {}
        Some(false) => {
            info!("already up to date: v{CLI_VERSION} (latest {tag})");
            return Ok(());
        }
        None => bail!("invalid release version: {tag}"),
    }

    let parent = dest
        .parent()
        .ok_or_else(|| anyhow!("invalid host path: {}", dest.display()))?;
    let staging = tempfile::Builder::new()
        .prefix(".kdeconnect-update-")
        .tempdir_in(parent)
        .with_context(|| format!("create staging directory in {}", parent.display()))?;
    let base = format!("https://github.com/{REPO}/releases/download/{tag}");

    let sums_path = staging.path().join(CHECKSUMS);
    download(&format!("{base}/{CHECKSUMS}"), &sums_path)
        .with_context(|| format!("download {CHECKSUMS} for {tag}"))?;
    let sums = std::fs::read_to_string(&sums_path)
        .with_context(|| format!("read {}", sums_path.display()))?;
    let expected = checksum_for(&sums, &asset)
        .ok_or_else(|| anyhow!("{CHECKSUMS} for {tag} has no entry for {asset}"))?;

    let downloaded = staging.path().join(&asset);
    download(&format!("{base}/{asset}"), &downloaded)?;
    verify_sha256(&downloaded, &expected).with_context(|| format!("verify {asset} from {tag}"))?;

    manifest::replace_executable(&downloaded, dest)
        .with_context(|| format!("replace {}", dest.display()))?;
    info!("updated {} to {tag}", dest.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_names_match_release_targets() {
        assert_eq!(
            asset_name("linux", "x86_64").as_deref(),
            Some("kdeconnect-browser-reborn-x86_64-unknown-linux-gnu")
        );
        assert_eq!(
            asset_name("linux", "aarch64").as_deref(),
            Some("kdeconnect-browser-reborn-aarch64-unknown-linux-gnu")
        );
        assert_eq!(
            asset_name("macos", "x86_64").as_deref(),
            Some("kdeconnect-browser-reborn-x86_64-apple-darwin")
        );
        assert_eq!(
            asset_name("macos", "aarch64").as_deref(),
            Some("kdeconnect-browser-reborn-aarch64-apple-darwin")
        );
        assert_eq!(
            asset_name("windows", "x86_64").as_deref(),
            Some("kdeconnect-browser-reborn-x86_64-pc-windows-msvc")
        );
        assert_eq!(
            asset_name("windows", "aarch64").as_deref(),
            Some("kdeconnect-browser-reborn-aarch64-pc-windows-msvc")
        );
        assert_eq!(asset_name("freebsd", "x86_64"), None);
        assert_eq!(asset_name("linux", "riscv64"), None);
    }

    #[test]
    fn versions_parse_with_or_without_a_v_prefix() {
        assert_eq!(parse_version("v1.0.5"), Some((1, 0, 5)));
        assert_eq!(parse_version("1.0.5"), Some((1, 0, 5)));
        assert_eq!(parse_version("2.15.0"), Some((2, 15, 0)));
        assert_eq!(parse_version("1.2"), None);
        assert_eq!(parse_version("1.2.x"), None);
        assert_eq!(parse_version("v1.2.3.4"), None);
        assert_eq!(parse_version("1.2.3-rc1"), None);
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn version_comparison_is_numeric() {
        assert_eq!(is_newer("1.0.5", "v1.0.6"), Some(true));
        assert_eq!(is_newer("1.9.0", "1.10.0"), Some(true));
        assert_eq!(is_newer("1.0.5", "1.0.5"), Some(false));
        assert_eq!(is_newer("1.0.6", "1.0.5"), Some(false));
        assert_eq!(is_newer("1.0.5", "invalid"), None);
    }

    #[test]
    fn latest_tag_is_extracted_from_effective_url() {
        assert_eq!(
            latest_tag_from_url(
                "https://github.com/MuntasirSZN/kdeconnect-browser-reborn/releases/tag/v1.0.6"
            )
            .as_deref(),
            Some("v1.0.6")
        );
        assert_eq!(
            latest_tag_from_url(
                "https://github.com/MuntasirSZN/kdeconnect-browser-reborn/releases/tag/v1.0.6\n"
            )
            .as_deref(),
            Some("v1.0.6")
        );
        assert_eq!(
            latest_tag_from_url(
                "https://github.com/MuntasirSZN/kdeconnect-browser-reborn/releases/latest"
            ),
            None
        );
    }

    #[test]
    fn checksum_lookup_handles_sha256sum_format() {
        let digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let sums = format!(
            "0000000000000000000000000000000000000000000000000000000000000000  other\n\
             {digest}  target\n"
        );
        assert_eq!(checksum_for(&sums, "target").as_deref(), Some(digest));
        assert_eq!(
            checksum_for(&format!("{digest} *target\n"), "target").as_deref(),
            Some(digest)
        );
        assert_eq!(checksum_for(&sums, "missing"), None);
        assert_eq!(checksum_for("not-a-digest  target\n", "target"), None);
        assert_eq!(
            checksum_for(&format!("{digest}  target\n"), "missing"),
            None
        );
    }

    #[test]
    fn sha256_verification_accepts_matching_digest() {
        let temp = tempfile::TempDir::new().unwrap();
        let path = temp.path().join("payload");
        std::fs::write(&path, b"abc").unwrap();

        verify_sha256(
            &path,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        )
        .unwrap();

        let wrong = "0".repeat(64);
        let error = verify_sha256(&path, &wrong).unwrap_err();
        assert!(format!("{error:#}").contains("checksum mismatch"));
    }

    #[test]
    fn update_at_missing_install_fails_before_network() {
        let temp = tempfile::TempDir::new().unwrap();
        let missing = temp.path().join("kdeconnect-browser-reborn");
        let error = update_at(&missing).unwrap_err();
        assert!(error.to_string().contains("no installed host"));
    }
}
