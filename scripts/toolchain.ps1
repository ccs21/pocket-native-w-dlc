# toolchain.ps1: the C compiler a build on this PC uses, zig 0.13.0,
# downloaded into the kit's toolchain folder once and checked; prints its
# path. The kit's window runs this before it builds games itself
# (kit/src/jobs.rs).
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
$zigName = "zig-windows-x86_64-0.13.0"
$toolchain = Join-Path $repo "toolchain"
$zig = Join-Path $toolchain "$zigName\zig.exe"
if (-not (Test-Path -LiteralPath $zig -PathType Leaf)) {
    Write-Host "== downloading the C compiler, zig 0.13.0, once"
    New-Item -ItemType Directory -Force -Path $toolchain | Out-Null
    $archive = Join-Path $toolchain "$zigName.zip"
    curl.exe -fSL "https://ziglang.org/download/0.13.0/$zigName.zip" -o $archive
    if ($LASTEXITCODE -ne 0 -or (Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash -ne "d859994725ef9402381e557c60bb57497215682e355204d754ee3df75ee3c158") {
        Remove-Item -LiteralPath $archive -ErrorAction SilentlyContinue
        Write-Host "the download isn't the compiler it should be"
        exit 1
    }
    $part = Join-Path $toolchain ".part"
    Remove-Item -Recurse -Force -LiteralPath $part -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path $part | Out-Null
    # windows' own tar: a gnu tar first on the path (devkitpro, git) takes C: for a host
    & (Join-Path $env:SystemRoot "System32\tar.exe") -xf $archive -C $part
    if (-not ($? -and $LASTEXITCODE -eq 0)) {
        Expand-Archive -LiteralPath $archive -DestinationPath $part -Force
    }
    if (-not (Test-Path -LiteralPath (Join-Path $part "$zigName\zig.exe") -PathType Leaf)) {
        Remove-Item -Recurse -Force -LiteralPath $part, $archive -ErrorAction SilentlyContinue
        Write-Host "could not unpack the compiler"
        exit 1
    }
    Move-Item -LiteralPath (Join-Path $part $zigName) -Destination $toolchain
    Remove-Item -Recurse -Force -LiteralPath $part, $archive -ErrorAction SilentlyContinue
}
Write-Host "zig=$zig"
