param(
    [switch]$DebugBuild
)

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$toolchain = "stable-x86_64-pc-windows-gnu"
$profileFlag = if ($DebugBuild) { @() } else { @("--release") }
$exePath = if ($DebugBuild) {
    Join-Path $PSScriptRoot "target\debug\two_cars.exe"
} else {
    Join-Path $PSScriptRoot "target\release\two_cars.exe"
}

# Reuse existing MSVC toolchain if link.exe is installed; otherwise use GNU + imm32 shim.
$hasMsvcLink = Get-Command link.exe -ErrorAction SilentlyContinue
if ($hasMsvcLink) {
    Write-Host "Running with default MSVC toolchain..." -ForegroundColor Cyan
    cargo run @profileFlag
    exit $LASTEXITCODE
}

$installedToolchains = rustup toolchain list
if ($installedToolchains -notmatch "x86_64-pc-windows-gnu") {
    Write-Host "GNU toolchain not found. Either install Visual Studio C++ Build Tools or run:" -ForegroundColor Yellow
    Write-Host "  rustup toolchain install stable-x86_64-pc-windows-gnu"
    exit 1
}

# Provide libimm32.a inside target\gnu-libs from the already-downloaded winapi crate
# (rustup's self-contained GNU sysroot lacks libimm32.a, while winapi ships libwinapi_imm32.a).
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME ".cargo" }
$winapiImm = Get-ChildItem -Path (Join-Path $cargoHome "registry\src") -Filter "libwinapi_imm32.a" -Recurse -ErrorAction SilentlyContinue |
    Select-Object -First 1

if (-not $winapiImm) {
    Write-Host "Fetching dependencies first..." -ForegroundColor Cyan
    cargo +$toolchain fetch | Out-Null
    $winapiImm = Get-ChildItem -Path (Join-Path $cargoHome "registry\src") -Filter "libwinapi_imm32.a" -Recurse -ErrorAction SilentlyContinue |
        Select-Object -First 1
}

if (-not $winapiImm) {
    Write-Host "Could not locate libwinapi_imm32.a in CARGO_HOME." -ForegroundColor Red
    exit 1
}

$shimDir = Join-Path $PSScriptRoot "target\gnu-libs"
New-Item -ItemType Directory -Path $shimDir -Force | Out-Null
Copy-Item -Path $winapiImm.FullName -Destination (Join-Path $shimDir "libimm32.a") -Force

# CARGO_ENCODED_RUSTFLAGS handles spaces in the workspace path ("Two cars").
$env:CARGO_ENCODED_RUSTFLAGS = "-L" + [char]0x1F + "native=$shimDir"

Write-Host "Building Two Cars ($toolchain)..." -ForegroundColor Cyan
cargo +$toolchain build @profileFlag
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

Write-Host "Launching Two Cars: $exePath" -ForegroundColor Green
& $exePath
