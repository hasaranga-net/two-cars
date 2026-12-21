param(
    [switch]$Release,
    [switch]$Install
)

$ErrorActionPreference = "Stop"

Write-Host "=== Two Cars Android APK Builder ===" -ForegroundColor Cyan

# Check Docker option fallback hint if local Android SDK is missing.
$hasSdk = ($env:ANDROID_HOME -and (Test-Path $env:ANDROID_HOME)) -or ($env:ANDROID_SDK_ROOT -and (Test-Path $env:ANDROID_SDK_ROOT))
$hasCargoQuadApk = (cargo --list 2>&1) -match "quad-apk"

if (-not $hasCargoQuadApk -or -not $hasSdk) {
    Write-Host ""
    Write-Host "Local Android build prerequisites are not fully configured:" -ForegroundColor Yellow
    if (-not $hasSdk) {
        Write-Host "  [Missing] ANDROID_HOME / ANDROID_SDK_ROOT (Android SDK + NDK)" -ForegroundColor Red
    }
    if (-not $hasCargoQuadApk) {
        Write-Host "  [Missing] cargo-quad-apk (install with: cargo install cargo-quad-apk)" -ForegroundColor Red
    }

    if (Get-Command docker -ErrorAction SilentlyContinue) {
        Write-Host ""
        Write-Host "Docker was detected! You can build the APK with zero local SDK setup:" -ForegroundColor Green
        $profileFlag = if ($Release) { "--release" } else { "" }
        Write-Host "  docker run --rm -v `"${PWD}:/root/src`" -w /root/src notfl3/cargo-apk cargo quad-apk build $profileFlag"
    } else {
        Write-Host ""
        Write-Host "Setup steps:" -ForegroundColor Cyan
        Write-Host "  1. Install Android Studio (includes Android SDK & NDK via SDK Manager)."
        Write-Host "  2. Set ANDROID_HOME (e.g. `$env:LOCALAPPDATA\Android\Sdk) and NDK_HOME."
        Write-Host "  3. Add Rust Android targets:"
        Write-Host "       rustup target add aarch64-linux-android armv7-linux-androideabi"
        Write-Host "  4. Install cargo-quad-apk:"
        Write-Host "       cargo install cargo-quad-apk"
        Write-Host "  5. Re-run: .\build-android.ps1 -Release"
    }
    exit 1
}

# Ensure required Rust Android targets are installed.
$installedTargets = rustup target list --installed
foreach ($t in @("aarch64-linux-android", "armv7-linux-androideabi")) {
    if ($installedTargets -notcontains $t) {
        Write-Host "Adding Rust target: $t" -ForegroundColor Cyan
        rustup target add $t
    }
}

$argsList = @("quad-apk", "build")
if ($Release) {
    $argsList += "--release"
}

Write-Host "Running: cargo $($argsList -join ' ')" -ForegroundColor Green
cargo @argsList
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$apkDir = if ($Release) {
    "target\android-artifacts\release\apk"
} else {
    "target\android-artifacts\debug\apk"
}

Write-Host ""
Write-Host "APK build complete! Look in: $apkDir" -ForegroundColor Green
Get-ChildItem -Path $apkDir -Filter "*.apk" -ErrorAction SilentlyContinue | ForEach-Object {
    Write-Host "  -> $($_.FullName)" -ForegroundColor Cyan
    if ($Install) {
        Write-Host "Installing via adb..." -ForegroundColor Yellow
        adb install -r $_.FullName
    }
}
