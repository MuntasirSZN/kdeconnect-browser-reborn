//! Fake-PATH smoke tests for `install.sh`.

#![cfg(unix)]

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sha2::{Digest, Sha256};
use tempfile::TempDir;

const ASSET: &str = "kdeconnect-browser-reborn-x86_64-unknown-linux-gnu";
const FAKE_UNAME: &str = "#!/bin/sh\ncase \"$1\" in\n  -s) echo Linux ;;\n  -m) echo x86_64 ;;\n  *) echo Linux ;;\nesac\n";

fn write_executable(path: &Path, content: &str) {
    fs::write(path, content).unwrap();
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

fn find_command(name: &str) -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH must be set");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| panic!("{name} not found on PATH"))
}

struct Fixture {
    temp: TempDir,
    bin: PathBuf,
    payload: PathBuf,
    log: PathBuf,
}

fn fixture() -> Fixture {
    let temp = TempDir::new().unwrap();
    let bin = temp.path().join("bin");
    fs::create_dir(&bin).unwrap();
    write_executable(&bin.join("uname"), FAKE_UNAME);
    write_executable(
        &bin.join("curl"),
        r#"#!/bin/sh
out=
url=
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out=$2; shift 2 ;;
    --proto) shift 2 ;;
    --tlsv1.2|-fsSL) shift ;;
    https://*) url=$1; shift ;;
    *) shift ;;
  esac
done
case "$url" in
  */SHA256SUMS) printf '%s  %s\n' "$FAKE_DIGEST" "$FAKE_ASSET" > "$out" ;;
  */"$FAKE_ASSET") cat "$FAKE_SOURCE" > "$out" ;;
  *) echo "unexpected URL: $url" >&2; exit 22 ;;
esac
"#,
    );
    let payload = temp.path().join("payload");
    write_executable(
        &payload,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" > \"$FAKE_INSTALL_LOG\"\n",
    );
    let log = temp.path().join("installed-args");
    Fixture {
        temp,
        bin,
        payload,
        log,
    }
}

fn run_installer(fixture: &Fixture, digest: &str) -> Output {
    let mut path = OsString::from(&fixture.bin);
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap_or_default());
    Command::new("/bin/sh")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("install.sh"))
        .arg("--dev")
        .env("PATH", path)
        .env("TMPDIR", fixture.temp.path())
        .env("FAKE_ASSET", ASSET)
        .env("FAKE_DIGEST", digest)
        .env("FAKE_SOURCE", &fixture.payload)
        .env("FAKE_INSTALL_LOG", &fixture.log)
        .output()
        .unwrap()
}

#[test]
fn install_sh_verifies_payload_and_forwards_arguments() {
    let fixture = fixture();
    let payload = fs::read(&fixture.payload).unwrap();
    let output = run_installer(&fixture, &sha256_hex(&payload));
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(output.status.success(), "installer failed: {stderr}");
    assert_eq!(
        fs::read_to_string(&fixture.log).unwrap(),
        "--install --dev\n"
    );
}

#[test]
fn install_sh_checksum_mismatch_blocks_payload_execution() {
    let fixture = fixture();
    let output = run_installer(&fixture, &"0".repeat(64));
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        !output.status.success(),
        "installer should fail on checksum mismatch"
    );
    assert!(
        stderr.contains("checksum mismatch"),
        "unexpected stderr: {stderr}"
    );
    assert!(
        !fixture.log.exists(),
        "payload must not run when checksum mismatches"
    );
}

#[test]
fn install_sh_requires_curl_instead_of_falling_back_to_wget() {
    let temp = TempDir::new().unwrap();
    let bin = temp.path().join("bin");
    fs::create_dir(&bin).unwrap();
    write_executable(&bin.join("uname"), FAKE_UNAME);
    let marker = temp.path().join("wget-called");
    write_executable(&bin.join("wget"), "#!/bin/sh\n: > \"$FAKE_WGET_MARKER\"\n");
    for name in ["mktemp", "rm"] {
        std::os::unix::fs::symlink(find_command(name), bin.join(name)).unwrap();
    }

    let output = Command::new("/bin/sh")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("install.sh"))
        .env("PATH", &bin)
        .env("FAKE_WGET_MARKER", &marker)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        !output.status.success(),
        "installer should fail without curl"
    );
    assert!(
        stderr.contains("curl is required"),
        "unexpected stderr: {stderr}"
    );
    assert!(!marker.exists(), "install.sh must not fall back to wget");
}
