[CmdletBinding()]
param(
    [string]$Version = "v0.6.1",
    [string]$LocalDir = "",
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "LibreGHub"),
    [switch]$CreateShortcut,
    [switch]$Uninstall
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$Binaries = @("libreghub.exe", "libreghub-cli.exe", "libreghub-probe.exe")
$ShortcutPath = Join-Path ([Environment]::GetFolderPath("Programs")) "LibreGHub.lnk"

function Update-UserPath {
    param(
        [Parameter(Mandatory = $true)][string]$Directory,
        [switch]$Remove
    )

    $normalized = $Directory.TrimEnd('\')
    $current = [Environment]::GetEnvironmentVariable("Path", "User")
    if ($null -eq $current) {
        $current = ""
    }
    $entries = @()
    if (-not [string]::IsNullOrWhiteSpace($current)) {
        $entries = $current -split ';' | Where-Object { -not [string]::IsNullOrWhiteSpace($_) }
    }

    $filtered = @($entries | Where-Object { $_.TrimEnd('\') -ine $normalized })
    if (-not $Remove) {
        $filtered += $normalized
    }

    $updated = ($filtered -join ';')
    if ($updated -ne $current) {
        [Environment]::SetEnvironmentVariable("Path", $updated, "User")
        if ($Remove) {
            Write-Host "Removed $normalized from user PATH."
        } else {
            Write-Host "Added $normalized to user PATH."
        }
    }
}

function Get-ExpectedHashes {
    param([Parameter(Mandatory = $true)][string]$ChecksumFile)

    $map = @{}
    foreach ($line in Get-Content -LiteralPath $ChecksumFile) {
        $trimmed = $line.Trim()
        if ([string]::IsNullOrWhiteSpace($trimmed) -or $trimmed.StartsWith("#")) {
            continue
        }
        if ($trimmed -match '^([0-9a-fA-F]{64})\s+\*?(.+)$') {
            $hash = $Matches[1].ToLowerInvariant()
            $name = [System.IO.Path]::GetFileName($Matches[2].Trim())
            $map[$name] = $hash
        }
    }
    return $map
}

function Assert-FileChecksum {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$ExpectedHash
    )

    $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant()
    if ($actual -ne $ExpectedHash.ToLowerInvariant()) {
        $name = [System.IO.Path]::GetFileName($Path)
        throw "SHA-256 mismatch for ${name}: expected $ExpectedHash, got $actual"
    }
}

if ($Uninstall) {
    Update-UserPath -Directory $InstallDir -Remove
    if (Test-Path -LiteralPath $ShortcutPath) {
        Remove-Item -LiteralPath $ShortcutPath -Force
        Write-Host "Removed Start Menu shortcut: $ShortcutPath"
    }
    if (Test-Path -LiteralPath $InstallDir) {
        foreach ($bin in $Binaries) {
            $target = Join-Path $InstallDir $bin
            if (Test-Path -LiteralPath $target) {
                Remove-Item -LiteralPath $target -Force
            }
        }
        if (@(Get-ChildItem -LiteralPath $InstallDir -Force).Count -eq 0) {
            Remove-Item -LiteralPath $InstallDir -Force
        }
        Write-Host "Uninstalled LibreGHub from $InstallDir"
    } else {
        Write-Host "LibreGHub directory not found at $InstallDir"
    }
    exit 0
}

if (-not $Version.StartsWith("v")) {
    $Version = "v$Version"
}
if ($Version -notmatch '^v[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z.-]+)?$') {
    throw "Invalid version tag: $Version"
}

$stagingDir = Join-Path ([System.IO.Path]::GetTempPath()) ("libreghub-install-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $stagingDir -Force | Out-Null

try {
    $hashes = @{}
    $verifyChecksums = $false

    if (-not [string]::IsNullOrWhiteSpace($LocalDir)) {
        if (-not (Test-Path -LiteralPath $LocalDir -PathType Container)) {
            throw "Local directory not found: $LocalDir"
        }
        foreach ($bin in $Binaries) {
            $src = Join-Path $LocalDir $bin
            if (-not (Test-Path -LiteralPath $src -PathType Leaf)) {
                throw "Missing required binary in LocalDir: $src"
            }
            Copy-Item -LiteralPath $src -Destination (Join-Path $stagingDir $bin) -Force
        }
        $localSums = Join-Path $LocalDir "SHA256SUMS.txt"
        if (Test-Path -LiteralPath $localSums -PathType Leaf) {
            $verifyChecksums = $true
            $hashes = Get-ExpectedHashes -ChecksumFile $localSums
        } else {
            Write-Warning "No SHA256SUMS.txt found in $LocalDir; skipping checksum verification for local install."
        }
    } else {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $baseUrl = "https://github.com/mosmb/LibreGHub/releases/download/$Version"
        $sumsPath = Join-Path $stagingDir "SHA256SUMS.txt"
        Invoke-WebRequest -Uri "$baseUrl/SHA256SUMS.txt" -OutFile $sumsPath -UseBasicParsing
        $verifyChecksums = $true
        $hashes = Get-ExpectedHashes -ChecksumFile $sumsPath

        foreach ($bin in $Binaries) {
            if (-not $hashes.ContainsKey($bin)) {
                throw "Checksum entry for $bin missing from SHA256SUMS.txt"
            }
            $dst = Join-Path $stagingDir $bin
            Invoke-WebRequest -Uri "$baseUrl/$bin" -OutFile $dst -UseBasicParsing
        }
    }

    if ($verifyChecksums) {
        foreach ($bin in $Binaries) {
            if (-not $hashes.ContainsKey($bin)) {
                throw "Checksum entry for $bin missing from SHA256SUMS.txt"
            }
            Assert-FileChecksum -Path (Join-Path $stagingDir $bin) -ExpectedHash $hashes[$bin]
        }
        Write-Host "Verified SHA-256 checksums for all binaries."
    }

    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    foreach ($bin in $Binaries) {
        Copy-Item -LiteralPath (Join-Path $stagingDir $bin) -Destination (Join-Path $InstallDir $bin) -Force
    }

    Update-UserPath -Directory $InstallDir

    if ($CreateShortcut) {
        $shell = New-Object -ComObject WScript.Shell
        $shortcut = $shell.CreateShortcut($ShortcutPath)
        $shortcut.TargetPath = Join-Path $InstallDir "libreghub.exe"
        $shortcut.WorkingDirectory = $InstallDir
        $shortcut.Description = "LibreGHub - Logitech G Peripheral Configurator"
        $shortcut.Save()
        Write-Host "Created Start Menu shortcut: $ShortcutPath"
    }

    Write-Host "Installed LibreGHub ($Version) to $InstallDir"
} finally {
    if (Test-Path -LiteralPath $stagingDir) {
        Remove-Item -LiteralPath $stagingDir -Recurse -Force
    }
}
