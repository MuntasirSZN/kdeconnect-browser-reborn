# KDE Connect Browser Reborn ![License](https://img.shields.io/github/license/MuntasirSZN/kdeconnect-browser-reborn)

A Firefox and Chromium-based browser extension to send pages and content from
your browser to connected KDE Connect devices, via browser action or context menu.

Originally created by [@pdf](https://github.com/pdf). It was unmaintained, so it was forked
and maintained by [@MuntasirSZN](https://github.com/MuntasirSZN). It was rewritten in Rust, made it
very close to KDE Connect part of plasma-browser-integration, added UX improvements, and fixed some long standing
issues as found in the original repo.

## Installation

This extension relies on a Native Messaging Host to communicate with KDE Connect
devices.

### Linux and macOS

Run the installer:

```bash
curl -fsSL https://raw.githubusercontent.com/MuntasirSZN/kdeconnect-browser-reborn/main/install.sh | sh
```

It downloads the latest release for your OS and architecture, verifies it against
the release `SHA256SUMS`, and runs the interactive installer. Use `Space` to select
your browser(s) and `Enter` to confirm.

For a custom extension ID, such as a manually loaded Chrome/Chromium build (`--dev`):

```bash
curl -fsSL https://raw.githubusercontent.com/MuntasirSZN/kdeconnect-browser-reborn/main/install.sh | sh -s -- --dev
```

The host is installed to `~/.local/bin/kdeconnect-browser-reborn`, or
`/usr/local/bin/kdeconnect-browser-reborn` when run as root. Every selected
browser's manifest points to that single binary.

### Windows

Run the PowerShell installer:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/MuntasirSZN/kdeconnect-browser-reborn/main/install.ps1 | iex"
```

For a custom extension ID, such as a manually loaded Chrome/Chromium build (`--dev`):

```powershell
powershell -ExecutionPolicy Bypass -c "& ([scriptblock]::Create((irm https://raw.githubusercontent.com/MuntasirSZN/kdeconnect-browser-reborn/main/install.ps1))) --dev"
```

The host is installed to
`%LOCALAPPDATA%\kdeconnect-browser-reborn\kdeconnect-browser-reborn.exe`.

### Manual install

If you prefer to download the binary yourself, close your browser, download the
[latest release](https://github.com/MuntasirSZN/kdeconnect-browser-reborn/releases/latest)
asset for your OS and architecture, and run `--install`:

```bash
./kdeconnect-browser-reborn --install
```

On Windows, rename the `kdeconnect-browser-reborn-*-pc-windows-msvc` asset to
`kdeconnect-browser-reborn.exe` and run:

```powershell
.\kdeconnect-browser-reborn.exe --install
```

For a developer install with a custom Chromium extension ID, add `--dev`. For a
system-wide Unix install, run as root:

```bash
sudo ./kdeconnect-browser-reborn --install
```

### Finish

Start your browser and install the extension from
[Mozilla Add-ons](https://addons.mozilla.org/en-US/firefox/addon/kde-connect-browser-reborn)
or [Microsoft Edge Add-ons](https://microsoftedge.microsoft.com/addons/detail/eekefgflifknlfbfjhpplahoiigdlmei).
For Chrome and other Chromium browsers without a store listing, see the manual
steps below.

## Microsoft Edge

Install the extension from
[Microsoft Edge Add-ons](https://microsoftedge.microsoft.com/addons/detail/eekefgflifknlfbfjhpplahoiigdlmei).
The installer registers its extension ID (`eekefgflifknlfbfjhpplahoiigdlmei`)
by default, so no custom ID is needed.

## Chrome

Chrome Web Store requires a one-time $5 fee to publish extensions, which I
cannot afford, so the extension is not available on Chrome Web Store. Install
it manually:

1. Download the Chrome extension zip from releases and extract it to a
   permanent folder.
2. Open `chrome://extensions/`, enable `Developer mode`, click `Load unpacked`,
   and select the extracted extension folder.
3. Note the extension ID shown on `chrome://extensions/`, then run the installer
   once with `--dev` and enter that ID so the host manifest allows it.

## Upgrading

The native host and browser extension are released separately. The browser
updates the extension itself (Firefox and Edge); manually loaded Chromium builds
must be updated by hand.

Update the native host with:

```bash
kdeconnect-browser-reborn --update
```

If `~/.local/bin` is not on your `PATH`, run
`~/.local/bin/kdeconnect-browser-reborn --update`; for a system-wide install, run
`sudo /usr/local/bin/kdeconnect-browser-reborn --update`.

`--update` checks the latest GitHub release, verifies `SHA256SUMS`, and replaces
the installed host binary without changing your browser manifests or extension
IDs. Restart your browser after updating. If you are upgrading from an older
per-browser install, rerun the installer once to move to the single host path.

To change browser selection or extension ID, rerun `install.sh`/`install.ps1`
(or the downloaded binary with `--install`). Rerunning the installer also updates
the host.

For a source build, run `cargo build --release`, then install the resulting
`target/release/kdeconnect-browser-reborn` binary with
`./target/release/kdeconnect-browser-reborn --install`. Afterward, update it
with `--update`.

## Building from source

1. Install the [Rust toolchain](https://rustup.rs) (v1.95+).
2. Clone the repository:

   ```bash
   git clone https://github.com/MuntasirSZN/kdeconnect-browser-reborn.git
   cd kdeconnect-browser-reborn
   ```

3. Build:

   ```bash
   cargo build --release
   ```

You will find the binary at `target/release/kdeconnect-browser-reborn`.

### Building for other architectures (e.g. aarch64, Pinephone)

```bash
rustup target add aarch64-unknown-linux-gnu
cargo build --release --target aarch64-unknown-linux-gnu
```

When several binaries are shipped side by side in one directory (e.g.
`kdeconnect-browser-reborn-x86_64` and `kdeconnect-browser-reborn-aarch64`),
`--install` detects the current architecture and installs the matching one.

## Usage

```
Usage: kdeconnect-browser-reborn [OPTIONS]

Options:
      --install  Perform interactive install into browser native messaging hosts dirs
      --dev      Install as developer — prompts for custom extension ID
      --version  Display version and exit
      --update   Update the installed host binary to the latest release
      --devices  List visible KDE Connect devices and exit
  -h, --help     Print help
```

Without any flags the program runs as a native messaging host daemon, reading
JSON messages from stdin and writing responses to stdout.

## Privacy Policy

This project only transmits data to your configured devices in KDE Connect. Nothing else.
