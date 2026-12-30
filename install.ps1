$ErrorActionPreference = 'Stop'

$repo = 'MuntasirSZN/kdeconnect-browser-reborn'
$base = "https://github.com/$repo/releases/latest/download"

$rawArch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
$arch = switch ($rawArch.ToUpperInvariant()) {
    'AMD64' { 'x86_64' }
    'ARM64' { 'aarch64' }
    default { throw "Unsupported architecture: $rawArch" }
}
$asset = "kdeconnect-browser-reborn-$arch-pc-windows-msvc"

function Download-File {
    param(
        [Parameter(Mandatory = $true)][string]$Url,
        [Parameter(Mandatory = $true)][string]$Destination
    )
    $curl = Get-Command curl.exe -ErrorAction SilentlyContinue
    if ($curl) {
        & $curl.Source -fsSL --proto '=https' --tlsv1.2 $Url -o $Destination
        if ($LASTEXITCODE -ne 0) {
            throw "Failed to download $Url"
        }
    } else {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -Uri $Url -OutFile $Destination -UseBasicParsing
    }
}

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("kdeconnect-install-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    $sumsPath = Join-Path $tmp 'SHA256SUMS'
    try {
        Download-File -Url "$base/SHA256SUMS" -Destination $sumsPath
    } catch {
        throw "Failed to download SHA256SUMS for the latest release: $_"
    }

    $expected = $null
    foreach ($raw in Get-Content -LiteralPath $sumsPath) {
        $line = $raw.Trim()
        if (-not $line) { continue }
        $match = [regex]::Match($line, '^([0-9a-fA-F]{64})\s+\*?(.+)$')
        if ($match.Success -and $match.Groups[2].Value -ceq $asset) {
            $expected = $match.Groups[1].Value.ToLowerInvariant()
            break
        }
    }
    if (-not $expected) {
        throw "No valid checksum for $asset in SHA256SUMS"
    }

    $exePath = Join-Path $tmp "$asset.exe"
    try {
        Download-File -Url "$base/$asset" -Destination $exePath
    } catch {
        throw "Failed to download ${asset}: $_"
    }

    $actual = (Get-FileHash -LiteralPath $exePath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $expected) {
        throw "Checksum mismatch for $asset"
    }

    & $exePath --install @args
    if ($LASTEXITCODE -ne 0) {
        throw "Installer exited with code $LASTEXITCODE"
    }
} finally {
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
