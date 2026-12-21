# Two Cars (Rust — Android & Desktop)

A fast-paced, sleek **Two Cars** arcade game built in Rust with [`macroquad`](https://macroquad.rs/), designed for portrait **Android** multi-touch play and instant desktop testing.

## Gameplay

Control **two sports cars at the same time** across a split 4-lane highway:
- **Red Car (Left road)**: Tap the **left half** of the screen (or press `A` / `←` / `F` / `Z`).
- **Blue Car (Right road)**: Tap the **right half** of the screen (or press `D` / `→` / `J` / `/`).
- **Circles (Collect)**: Grab every circle — letting even one pass ends the run!
- **Squares (Dodge)**: Avoid every rounded hazard square.

Simultaneous two-thumb multi-touch is supported natively on Android.

### Features
- Smooth lane-switch drifting physics with dynamic car tilt, headlight cones, and tire trails
- Colorblind-friendly distinct shapes (glowing rings with center gems vs. beveled diamond-marked squares)
- Fairness-guaranteed independent road spawners with progressive asymptotic speed ramping
- Procedural in-memory WAV sound synthesizer (pentatonic combo chimes, lane swooshes, crash thud, miss alert, new-best fanfare) — zero external audio assets
- Persistent high-score and mute preferences
- Particle bursts, hit ripples, floating score popups, speed milestones, and screen shake
- Complete UI flow: animated Title screen, minimalist HUD, Pause menu, and instant-replay Game Over card
- Pure-Rust decoupled game core (`src/game.rs`) covered by unit tests

## Desktop Controls

| Action | Key / Input |
|---|---|
| Switch Left (Red) car | `A`, `Left Arrow`, `F`, `Z`, or click left half |
| Switch Right (Blue) car | `D`, `Right Arrow`, `J`, `/`, or click right half |
| Start / Quick Restart | `Space`, `Enter`, `R`, or tap Play / outside card |
| Pause / Resume | `P` or `Esc` |
| Mute / Unmute | `M` or top-right speaker icon |

## Run & Test on Desktop

```powershell
# Run unit tests
cargo test

# Play in a portrait desktop window (works with MSVC or GNU toolchain)
.\play-desktop.ps1

# Or directly if MSVC link.exe is installed:
cargo run --release
```

## Build for Android (APK)

### Option A — GitHub Actions (Recommended — zero local Android setup!)

This repo includes [`.github/workflows/build-android-apk.yml`](.github/workflows/build-android-apk.yml), which automatically runs unit tests, compiles `libtwo_cars.so` for `arm64-v8a` and `armeabi-v7a` using `cargo-ndk`, packages the launcher icons and `miniquad` Java glue (`android/`), aligns, signs, and verifies `TwoCars-android.apk`.

1. Create an empty repository on GitHub (e.g. `two-cars`).
2. Push this project:
   ```powershell
   git remote add origin https://github.com/<YOUR_USERNAME>/<YOUR_REPO>.git
   git branch -M main
   git push -u origin main
   ```
3. Open your GitHub repo → **Actions** tab → latest **Build Android APK** run → download **`TwoCars-android-apk`** under **Artifacts**!
4. To publish a versioned **GitHub Release** with the APK attached directly:
   ```powershell
   git tag v0.1.0
   git push --tags
   ```

### Option B — Local Toolchain (`cargo-quad-apk`)

1. Install **Android Studio** (with Android SDK + NDK via SDK Manager).
2. Set environment variables:
   - `ANDROID_HOME` (e.g. `%LOCALAPPDATA%\Android\Sdk`)
   - `NDK_HOME` (pointing to your installed NDK folder inside the SDK)
3. Add Rust Android targets and install `cargo-quad-apk`:
   ```powershell
   rustup target add aarch64-linux-android armv7-linux-androideabi
   cargo install cargo-quad-apk
   ```
4. Build (and optionally install via USB `adb`):
   ```powershell
   .\build-android.ps1 -Release
   # Or install directly onto a connected Android device/emulator:
   .\build-android.ps1 -Release -Install
   ```

The APK will be generated in `target\android-artifacts\release\apk\`.

### Option C — Docker (no local Android SDK needed)

```powershell
docker run --rm -v "${PWD}:/root/src" -w /root/src notfl3/cargo-apk cargo quad-apk build --release
```

## Project Structure

- `src/main.rs` — Window config, multi-touch/mouse/keyboard input, main loop
- `src/game.rs` — Headless simulation, physics, fair spawner, collisions, effects & unit tests
- `src/render.rs` — Responsive portrait renderer, top-down cars, glow FX, HUD & menus
- `src/audio.rs` — Pure-Rust procedural WAV sound bank
- `src/storage.rs` — Cross-platform high-score & mute persistence
- `android_res/` — Launcher icons (`mdpi` through `xxxhdpi`)
- `build-android.ps1` — PowerShell Android APK build & install helper
