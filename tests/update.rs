//! Fake-curl failure-atomicity tests for `--update`.

#![cfg(unix)]

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sha2::{Digest, Sha256};
use tempfile::TempDir;

const OLD_BINARY: &[u8] = b"#!/bin/sh\necho old\n";
const NEW_BINARY: &[u8] = b"#!/bin/sh\necho new\n";
const LATEST_URL: &str =
    "https://github.com/MuntasirSZN/kdeconnect-browser-reborn/releases/tag/v999.0.0";
const FAKE_CURL: &str = r#"#!/bin/sh
if [ -n "${FAKE_CURL_LOG:-}" ]; then
  printf '%s\n' "$*" >> "$FAKE_CURL_LOG"
fi
out=
url=
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out=$2; shift 2 ;;
    -w) shift 2 ;;
    --proto) shift 2 ;;
    -fsSLI|-fsSL|--tlsv1.2) shift ;;
    https://*) url=$1; shift ;;
    *) shift ;;
  esac
done
case "$url" in
  */releases/latest)
    printf '%s\n' "$FAKE_LATEST_URL"
    ;;
  */SHA256SUMS)
    if [ "${FAKE_MODE:-success}" = "sums_download_fail" ]; then
      echo "sums download failed" >&2
      exit 22
    fi
    printf '%s' "$FAKE_SUMS" > "$out"
    ;;
  */"$FAKE_ASSET")
    if [ "${FAKE_MODE:-success}" = "asset_download_fail" ]; then
      echo "asset download failed" >&2
      exit 22
    fi
    cat "$FAKE_SOURCE" > "$out"
    ;;
  *)
    echo "unexpected URL: $url" >&2
    exit 22
    ;;
esac
"#;

fn write_executable(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(&mut hex, "{byte:02x}").expect("writing to String cannot fail");
    }
    hex
}

fn current_asset() -> String {
    let target = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        (os, arch) => panic!("unsupported test platform: {os} / {arch}"),
    };
    format!("kdeconnect-browser-reborn-{target}")
}

struct Fixture {
    _temp: TempDir,
    home: PathBuf,
    dest: PathBuf,
    manifest: PathBuf,
    manifest_contents: Vec<u8>,
    new_source: PathBuf,
    fake_bin: PathBuf,
    asset: String,
    curl_log: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");
        let install_dir = home.join(".local/bin");
        fs::create_dir_all(&install_dir).unwrap();
        let dest = install_dir.join("kdeconnect-browser-reborn");
        write_executable(&dest, OLD_BINARY);

        let manifest_dir = home.join(".config/google-chrome/NativeMessagingHosts");
        fs::create_dir_all(&manifest_dir).unwrap();
        let manifest = manifest_dir.join("io.github.muntasirszn.kdeconnect_browser_reborn.json");
        let manifest_contents =
            br#"{"allowed_origins":["chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/"]}"#
                .to_vec();
        fs::write(&manifest, &manifest_contents).unwrap();

        let new_source = temp.path().join("new-bin");
        fs::write(&new_source, NEW_BINARY).unwrap();
        let fake_bin = temp.path().join("bin");
        fs::create_dir(&fake_bin).unwrap();
        write_executable(&fake_bin.join("curl"), FAKE_CURL.as_bytes());
        let curl_log = temp.path().join("curl.log");

        Self {
            _temp: temp,
            home,
            dest,
            manifest,
            manifest_contents,
            new_source,
            fake_bin,
            asset: current_asset(),
            curl_log,
        }
    }

    fn command(&self) -> Command {
        let mut path = OsString::from(&self.fake_bin);
        path.push(":");
        path.push(std::env::var_os("PATH").unwrap_or_default());
        let mut command = Command::new(env!("CARGO_BIN_EXE_kdeconnect-browser-reborn"));
        command
            .arg("--update")
            .env("PATH", path)
            .env("HOME", &self.home)
            .env("USER", "testuser")
            .env("FAKE_LATEST_URL", LATEST_URL)
            .env("FAKE_ASSET", &self.asset)
            .env("FAKE_SOURCE", &self.new_source)
            .env("FAKE_CURL_LOG", &self.curl_log);
        command
    }

    fn sums(&self, digest: &str) -> String {
        format!("{digest}  {}\n", self.asset)
    }

    fn assert_untouched(&self, output: &Output, expected_error: &str) {
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success(),
            "update should fail; stderr: {stderr}"
        );
        assert!(
            stderr.contains(expected_error),
            "unexpected stderr: {stderr}"
        );
        assert_eq!(
            fs::read(&self.dest).unwrap().as_slice(),
            OLD_BINARY,
            "installed binary must remain untouched"
        );
        let mode = fs::metadata(&self.dest).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755, "installed binary mode must remain unchanged");
        assert_eq!(
            fs::read(&self.manifest).unwrap(),
            self.manifest_contents,
            "manifest must remain untouched"
        );
    }
}

#[test]
fn latest_release_probe_restricts_curl_to_https() {
    let fixture = Fixture::new();
    let digest = sha256_hex(NEW_BINARY);
    let output = fixture
        .command()
        .env("FAKE_SUMS", fixture.sums(&digest))
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "update failed: {stderr}");

    let log = fs::read_to_string(&fixture.curl_log).unwrap();
    let latest = log.lines().next().expect("curl should be called");
    assert!(
        latest.contains("-fsSLI"),
        "unexpected release probe args: {latest}"
    );
    assert!(
        latest.contains("--proto =https"),
        "release probe must require HTTPS: {latest}"
    );
    assert!(
        latest.contains("--tlsv1.2"),
        "release probe must require TLS 1.2: {latest}"
    );
}

#[test]
fn update_replaces_binary_and_preserves_manifests() {
    let fixture = Fixture::new();
    let digest = sha256_hex(NEW_BINARY);
    let output = fixture
        .command()
        .env("FAKE_SUMS", fixture.sums(&digest))
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "update failed: {stderr}");

    assert_eq!(
        fs::read(&fixture.dest).unwrap().as_slice(),
        NEW_BINARY,
        "installed binary should be replaced"
    );
    let mode = fs::metadata(&fixture.dest).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o755, "updated binary must have mode 0o755");
    assert_eq!(
        fs::read(&fixture.manifest).unwrap(),
        fixture.manifest_contents,
        "manifests must not be rewritten by --update"
    );
}

#[test]
fn update_checksum_mismatch_leaves_installed_binary_untouched() {
    let fixture = Fixture::new();
    let wrong = "0".repeat(64);
    let output = fixture
        .command()
        .env("FAKE_SUMS", fixture.sums(&wrong))
        .output()
        .unwrap();

    fixture.assert_untouched(&output, "checksum mismatch");
}

#[test]
fn update_missing_checksum_entry_leaves_installed_binary_untouched() {
    let fixture = Fixture::new();
    let sums = format!("{}  other\n", "0".repeat(64));
    let output = fixture.command().env("FAKE_SUMS", sums).output().unwrap();

    fixture.assert_untouched(&output, "has no entry for");
}

#[test]
fn update_asset_download_failure_leaves_installed_binary_untouched() {
    let fixture = Fixture::new();
    let digest = sha256_hex(NEW_BINARY);
    let output = fixture
        .command()
        .env("FAKE_SUMS", fixture.sums(&digest))
        .env("FAKE_MODE", "asset_download_fail")
        .output()
        .unwrap();

    fixture.assert_untouched(&output, "asset download failed");
}

#[test]
fn update_checksum_download_failure_leaves_installed_binary_untouched() {
    let fixture = Fixture::new();
    let output = fixture
        .command()
        .env("FAKE_MODE", "sums_download_fail")
        .output()
        .unwrap();

    fixture.assert_untouched(&output, "sums download failed");
}
