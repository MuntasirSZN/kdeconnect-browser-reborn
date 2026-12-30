#!/bin/sh
set -eu

repo="MuntasirSZN/kdeconnect-browser-reborn"
base="https://github.com/${repo}/releases/latest/download"

case "$(uname -s)" in
Linux) os="unknown-linux-gnu" ;;
Darwin) os="apple-darwin" ;;
*)
	echo "error: unsupported operating system: $(uname -s)" >&2
	exit 1
	;;
esac

case "$(uname -m)" in
x86_64 | amd64) arch="x86_64" ;;
arm64 | aarch64) arch="aarch64" ;;
*)
	echo "error: unsupported architecture: $(uname -m)" >&2
	exit 1
	;;
esac

asset="kdeconnect-browser-reborn-${arch}-${os}"

download() {
	url="$1"
	dest="$2"
	if command -v curl >/dev/null 2>&1; then
		curl -fsSL --proto '=https' --tlsv1.2 "$url" -o "$dest"
	elif command -v wget >/dev/null 2>&1; then
		wget -q "$url" -O "$dest"
	else
		echo "error: curl or wget is required" >&2
		return 1
	fi
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT HUP INT TERM

if ! download "$base/SHA256SUMS" "$tmp/SHA256SUMS"; then
	echo "error: failed to download SHA256SUMS for the latest release" >&2
	exit 1
fi

expected="$(
	awk -v asset="$asset" '
        {
            name = $2
            sub(/^\*/, "", name)
            if (name == asset) {
                print $1
                found = 1
                exit
            }
        }
        END { if (!found) exit 1 }
    ' "$tmp/SHA256SUMS"
)" || {
	echo "error: no checksum for $asset in SHA256SUMS" >&2
	exit 1
}

case "$expected" in
*[!0-9a-f]* | "")
	echo "error: invalid checksum for $asset in SHA256SUMS" >&2
	exit 1
	;;
esac
if [ "${#expected}" -ne 64 ]; then
	echo "error: invalid checksum for $asset in SHA256SUMS" >&2
	exit 1
fi

if ! download "$base/$asset" "$tmp/$asset"; then
	echo "error: failed to download $asset" >&2
	exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
	actual="$(sha256sum "$tmp/$asset" | awk '{ print $1 }')"
elif command -v shasum >/dev/null 2>&1; then
	actual="$(shasum -a 256 "$tmp/$asset" | awk '{ print $1 }')"
else
	echo "error: sha256sum or shasum is required" >&2
	exit 1
fi

if [ "$actual" != "$expected" ]; then
	echo "error: checksum mismatch for $asset" >&2
	exit 1
fi

chmod +x "$tmp/$asset"
if { true </dev/tty; } 2>/dev/null; then
	"$tmp/$asset" --install "$@" </dev/tty
else
	"$tmp/$asset" --install "$@"
fi
