# PeriHub for Windows · Rust beta 1

A native Windows x64 tray application for the AULA SC900 Pro and Corsair K95 RGB Platinum. This port follows Saad176/perihub at commit 6e0596f, application version 0.6.16. The executable contains the device images, icon and Rust application. It requires no Python, Qt, WebView, local server or external asset folder.

[![Download Rust beta for Windows x64](images/download-rust.svg)](https://github.com/Saad176/perihub/releases/download/v0.7.0-beta.1/PeriHub-Rust-0.7.0-beta.1-Windows-x64.zip)

[Download Windows x64 ZIP](https://github.com/Saad176/perihub/releases/download/v0.7.0-beta.1/PeriHub-Rust-0.7.0-beta.1-Windows-x64.zip) · [Beta notes](https://github.com/Saad176/perihub/releases/tag/v0.7.0-beta.1) · [Stable installer](https://github.com/Saad176/perihub/releases/download/v0.6.6/Devices-0.6.6-Setup.exe)

## Try the beta

Extract the ZIP. Quit any existing Devices instance from its tray menu. Run **Devices.exe** for connected hardware. The app reads any existing lighting preference and can apply it to a connected keyboard. Leave your current installation intact until you have tested the beta.

To explore the interface with simulated hardware, launch **Preview.cmd** from the portable archive or run the following command in PowerShell.

```powershell
.\Devices.exe --demo
```

Demo runs without HID access or preference writes. A blue DEMO label distinguishes simulated readings. Quit from the tray before starting the normal app. The close button hides the window. The tray menu also offers Start with Windows in normal mode. An existing startup entry for a different installation is protected. Disable startup in that installation first if switching.

See [the user guide](docs/USER_GUIDE.md) and [verification status](RELEASE_STATUS.md). This beta is unsigned. Windows and physical hardware validation are still required.

## Build from source

Use Rust 1.90 or newer with the Windows x64 MSVC toolchain, Visual Studio C++ build tools and Windows SDK. In Developer PowerShell, make sure rc.exe is available and run the following commands from the project root.

```powershell
cargo test --all-targets --locked
cargo build --release --locked --bin Devices
.\target\release\Devices.exe --demo
```

Alternatively, build.ps1 runs the tests and copies the portable binary to Latest build/Devices. The optional build-release.ps1 uses Inno Setup and the original installation identity. Installing it may replace the prior app. The provided portable ZIP avoids installing over an existing copy.

The GNU build uses x86_64-pc-windows-gnu with the matching MinGW compiler and windres. Set WINDRES to override the resource compiler. The offline test suite and `cargo run --example preview` also run on Linux with Liberation Mono or DejaVu Sans Mono. Previews are written to target/previews.

## Code map

| File | Responsibility |
| --- | --- |
| src/mouse.rs | SC900 Pro packet validation, readback and retry policy |
| src/keyboard.rs | ANSI mapping, 168-position effects and K95 packets |
| src/devices.rs | Discovery, passive battery reads, mouse commands and lighting workers |
| src/model.rs and src/input.rs | Verified settings, UI actions, input and offline demo |
| src/ui.rs and src/paint.rs | Shared renderer, layout and tray artwork |
| src/window.rs and src/tray.rs | Win32 window, shell integration and battery surface |
| src/settings.rs | Preference import, persistence and optional Windows startup |
| tests/ | Protocol, interaction, rendering and Windows smoke checks |

The legacy directory contains the previous Python implementation for reference. Cargo builds the app from Rust sources.
